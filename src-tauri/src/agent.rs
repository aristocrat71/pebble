use chrono::Utc;
use pebble_core::State;
use pebble_core::command::{Command, Parsed, describe};
use pebble_core::intent::{Known, understand};
use pebble_core::runner::{Outcome, run_batch};
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_platform::macos::{MacElements, MacFrontApp, MacInput};
use pebble_platform::{AppRef, Element, Elements, FrontApp, Input as _};
use tauri::{AppHandle, Manager};

use crate::control::AppControl;
use crate::live::LiveHands;
use crate::shell::Shell;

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
    shell.set_state(&app, State::Done);
    if let Err(e) = prune(&shell.runs, &shell.limits, Utc::now()) {
        shell.error(&format!("prune failed: {e}"));
    }
}

/// On a blocking thread: reading menus and live input block.
fn traced(app: &AppHandle, input: Input) -> std::io::Result<()> {
    let shell = app.state::<Shell>();
    let mut run = Run::start(&shell.runs, &shell.limits, Utc::now())?;
    if crate::trail::wanted() {
        run.watch(crate::trail::watcher(app));
    }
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
    let started = std::time::Instant::now();
    let front = MacFrontApp.front();
    let apps = MacInput.installed_apps();
    let menu = front.as_ref().map(|a| MacElements.menu_items(a.pid));
    let known = Known {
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
        Err(part) => {
            shell.note(app, &format!("Not understood: {part:?}"));
            run.log(Event::NotUnderstood { part })?;
            run.finish("not_understood")?;
            Ok(())
        }
    }
}

/// Runs a request that matched known phrases: no screenshot and no model, but the same
/// dry run, stop key and safety gate as a model's commands.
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
    let end = if !shell.settings.live {
        dry_run(&mut run, shell, &parsed.commands, &[])?;
        "dry_run".to_string()
    } else if !shell.keys_ok.load(std::sync::atomic::Ordering::SeqCst) {
        shell.error("live mode refused: the stop key is not available");
        run.log(Event::LiveRefused {
            reason: "the stop key (Esc twice) is not available".into(),
        })?;
        dry_run(&mut run, shell, &parsed.commands, &[])?;
        "live_refused".to_string()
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
            if outcome != Outcome::Continue {
                break;
            }
        }
        shell.run.end();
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

fn dry_run(
    run: &mut Run,
    shell: &Shell,
    cmds: &[(String, Command)],
    elements: &[Element],
) -> std::io::Result<()> {
    for (line, cmd) in cmds {
        let mut would = describe(cmd);
        if let Command::PressElement { n } | Command::TypeElement { n, .. } = cmd {
            match elements.get(*n as usize - 1) {
                Some(e) => would.push_str(&format!(" ({} {:?})", e.role, e.label)),
                None => would.push_str(" (not in the list)"),
            }
        }
        println!("dry run: {would}");
        shell.info(&format!("dry run: {would}"));
        run.log(Event::DryRun {
            command: line.clone(),
            would,
        })?;
    }
    Ok(())
}
