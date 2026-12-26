use chrono::Utc;
use pebble_core::State;
use pebble_core::command::{Command, Parsed, describe};
use pebble_core::intent::{Known, pick, understand};
use pebble_core::runner::{Outcome, run_batch};
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_platform::macos::{MacElements, MacFrontApp, MacInput};
use pebble_platform::{AppRef, Elements, FrontApp, Input as _, Tab};
use tauri::{AppHandle, Manager};

use crate::control::AppControl;
use crate::live::LiveHands;
use crate::shell::{Choice, Shell};

/// A request, typed or spoken. A spoken one also carries the length of its audio.
pub struct Input {
    pub kind: InputKind,
    pub text: String,
    pub audio_ms: Option<u64>,
}

/// Matches the request to known phrases and runs the commands.
pub async fn run(app: AppHandle, input: Input) {
    let shell = app.state::<Shell>();
    shell.set_state(&app, State::Working);
    let task_app = app.clone();
    match tauri::async_runtime::spawn_blocking(move || traced(&task_app, input)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => shell.error(&format!("trace failed: {e}")),
        Err(e) => shell.error(&format!("run task failed: {e}")),
    }
    shell.set_state(&app, State::after_run(crate::voice::is_listening(&app)));
    if let Err(e) = prune(&shell.runs, &shell.limits, Utc::now()) {
        shell.error(&format!("prune failed: {e}"));
    }
}

/// On a blocking thread: reading menus and live input block.
fn traced(app: &AppHandle, input: Input) -> std::io::Result<()> {
    let shell = app.state::<Shell>();
    let mut run = Run::start(&shell.runs, &shell.limits, Utc::now())?;
    run.watch(crate::trail::watcher(app));
    run.log(Event::InputReceived {
        kind: input.kind,
        text: input.text.clone(),
    })?;
    if let Some(ms) = input.audio_ms {
        run.log(Event::AudioLength { ms })?;
        run.log(Event::Transcript {
            text: input.text.clone(),
        })?;
    }
    if let Some(choice) = shell.take_choice(app)
        && let Some(n) = pick(&input.text, &shown(&choice.tabs))
    {
        return picked(run, &choice, n);
    }
    let started = std::time::Instant::now();
    let front = MacFrontApp.front();
    // Pebble is already running: opening "Pebble" would start a second copy.
    let mut apps = MacInput.installed_apps();
    apps.retain(|a| !a.eq_ignore_ascii_case("pebble"));
    let menu = front.as_ref().map(|a| MacElements.menu_items(a.pid));
    let known = Known {
        aliases: &shell.settings.aliases,
        apps: &apps,
        menu: &menu.unwrap_or_default(),
    };
    match understand(&input.text, &known) {
        Ok(commands) => {
            let ms = started.elapsed().as_millis() as u64;
            let commands_said = commands.iter().map(describe).collect();
            run.log(Event::Matched {
                commands: commands_said,
                ms,
            })?;
            matched(app, &shell, run, front, commands)
        }
        // While listening, Pebble hears talk not meant for it: that goes to the trail only.
        Err(part) => {
            match input.kind {
                InputKind::Voice => shell.info(&format!("not understood: {part:?}")),
                _ => shell.note(app, &format!("Not understood: {part:?}")),
            }
            run.log(Event::NotUnderstood { part })?;
            run.finish("not_understood")?;
            Ok(())
        }
    }
}

/// Runs a request that matched known phrases, behind the stop key and the safety gate.
fn matched(
    app: &AppHandle,
    shell: &Shell,
    mut run: Run,
    front: Option<AppRef>,
    commands: Vec<Command>,
) -> std::io::Result<()> {
    let parsed = Parsed {
        commands: commands.into_iter().map(|c| (describe(&c), c)).collect(),
        ..Parsed::default()
    };
    log_parsed(&mut run, &parsed)?;
    let end = if !shell.keys_ok.load(std::sync::atomic::Ordering::SeqCst) {
        shell.error("refused: the stop key is not available");
        shell.note(app, "Cannot act: the stop key (Esc twice) is not available");
        run.log(Event::NoStopKey)?;
        "no_stop_key".to_string()
    } else {
        let (mut hands, control) = (LiveHands::new(front), AppControl(app.clone()));
        shell.run.begin();
        // One at a time: the runner skips the rest of a batch after an open, because a
        // model's numbers and positions go stale. Matched commands look things up as they run.
        let mut outcome = Outcome::Continue;
        for one in parsed.commands.chunks(1) {
            outcome = run_batch(one, &mut hands, &control, &mut |e| {
                let _ = run.log(e);
            });
            if outcome != Outcome::Continue || hands.choices.is_some() {
                break;
            }
        }
        shell.run.end();
        if let Some((read, matched)) = hands.tabs_seen {
            shell.info(&format!("{read} open tabs read, {matched} matched"));
        }
        if let Some((browser, tabs)) = hands.choices.take() {
            run.log(Event::TabChoices {
                titles: shown(&tabs),
            })?;
            shell.offer(app, browser, tabs);
            run.finish("asked which tab")?;
            return Ok(());
        }
        match outcome {
            Outcome::Continue => "done".into(),
            Outcome::Failed(e) => {
                shell.note(app, &e);
                format!("failed: {e}")
            }
            end => outcome_name(&end),
        }
    };
    shell.info(&format!("run ended: {end}"));
    run.finish(&end)?;
    Ok(())
}

/// Each tab as the list shows it, so a pick can name words of its address too.
fn shown(tabs: &[Tab]) -> Vec<String> {
    tabs.iter().map(Tab::shown).collect()
}

/// The user picked a tab from the shown list: switch to it.
fn picked(mut run: Run, choice: &Choice, n: usize) -> std::io::Result<()> {
    let title = &choice.tabs[n].title;
    let command = format!("switch to the tab {title:?}");
    run.log(Event::Matched {
        commands: vec![command.clone()],
        ms: 0,
    })?;
    MacFrontApp.activate(&choice.browser);
    let result = MacElements.select_tab(choice.browser.pid, title);
    run.log(Event::ExecutionResult {
        command,
        ok: result.is_ok(),
        error: result.as_ref().err().cloned(),
    })?;
    run.finish(if result.is_ok() { "done" } else { "failed" })?;
    Ok(())
}

fn outcome_name(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Continue => "batch_done".into(),
        Outcome::Done => "done".into(),
        Outcome::Stopped => "stopped".into(),
        Outcome::Refused(r) => format!("refused: {r}"),
        Outcome::Failed(e) => format!("failed: {e}"),
    }
}

fn log_parsed(run: &mut Run, parsed: &Parsed) -> std::io::Result<()> {
    for (line, reason) in &parsed.errors {
        run.log(Event::ParseError {
            line: line.clone(),
            reason: reason.clone(),
        })?;
    }
    if parsed.dropped > 0 {
        run.log(Event::BatchCut {
            dropped: parsed.dropped,
        })?;
    }
    for (line, cmd) in &parsed.commands {
        let command = serde_json::to_value(cmd).expect("commands serialize");
        run.log(Event::ParsedCommand {
            line: line.clone(),
            command,
        })?;
    }
    Ok(())
}
