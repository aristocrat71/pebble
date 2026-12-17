use chrono::Utc;
use pebble_core::State;
use pebble_core::agent::{History, MAX_EMPTY_TURNS, MAX_TURNS, Turns, done_question, says_yes};
use pebble_core::command::{Command, Parsed, describe};
use pebble_core::runner::{Control, Outcome, run_batch};
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_model::{Message, ModelClient, without_images};
use pebble_platform::macos::{MacFrontApp, MacMemory};
use pebble_platform::{Element, FrontApp, Memory};
use tauri::{AppHandle, Manager};

use crate::control::AppControl;
use crate::live::LiveHands;
use crate::screen;
use crate::shell::Shell;

/// The model takes about 3 GB. Far more means a cache is growing again.
const MODEL_SERVER_WARN_MB: u64 = 6000;

/// A request, typed or spoken. A spoken one also carries the length of its audio.
pub struct Input {
    pub kind: InputKind,
    pub text: String,
    pub audio_ms: Option<u64>,
}

/// Runs the agent loop: look, ask the model, act, then look again until done.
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

/// On a blocking thread: screenshots, the element walk and live input all block.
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
    let client = match ModelClient::new(&shell.settings.model) {
        Ok(c) => c,
        Err(e) => return finish_with_error(run, &shell, e.to_string()),
    };
    shell.run.begin();
    let end = turns(app, &shell, &client, &mut run, &input.text);
    shell.run.end();
    let end = end?;
    shell.info(&format!("run ended: {end}"));
    run.finish(&end)?;
    Ok(())
}

/// The loop itself. Returns the outcome written to `run_finished`.
fn turns(
    app: &AppHandle,
    shell: &Shell,
    client: &ModelClient,
    run: &mut Run,
    request: &str,
) -> std::io::Result<String> {
    let mut hands = LiveHands::new(MacFrontApp.front());
    let control = AppControl(app.clone());
    let dialect = shell.settings.model.dialect;
    let mut history = History::default();
    let mut turns = Turns::default();
    let mut acted = false;
    loop {
        let Some(n) = turns.next() else {
            run.log(Event::LimitReached {
                limit: format!("{MAX_TURNS} turns"),
            })?;
            return Ok("turn_limit".into());
        };
        if control.stopped() {
            return Ok("stopped".into());
        }
        run.next_step();
        let (user, frame, elements) = match screen::look(run, hands.target()) {
            Ok(s) => {
                run.log(Event::Observation {
                    app: s.app.clone(),
                    screen_w: s.screen.0,
                    screen_h: s.screen.1,
                    elements: s.elements.clone(),
                })?;
                if acted && complete(shell, client, run, request, &history, &s.jpeg)? {
                    return Ok("done".into());
                }
                let prompt = dialect.turn(request, &history.text(), &s.listing);
                (
                    Message::image_message("user", &prompt, &s.jpeg, dialect.image_first()),
                    s.frame,
                    s.elements,
                )
            }
            Err(e) => {
                shell.error(&format!("no screenshot: {e}"));
                run.log(Event::FrameSkipped { reason: e })?;
                let prompt = dialect.turn(request, &history.text(), "No screenshot this turn.\n");
                (Message::new("user", &prompt), String::new(), Vec::new())
            }
        };
        let body = client.body(&[Message::new("system", dialect.system_prompt()), user]);
        run.log(Event::ModelRequest {
            model: client.model().into(),
            body: without_images(&body, &frame),
        })?;
        let reply = match tauri::async_runtime::block_on(client.chat(&body)) {
            Ok(r) => r,
            Err(e) => {
                shell.error(&e.to_string());
                run.log(Event::ModelError {
                    error: e.to_string(),
                })?;
                return Ok("model_error".into());
            }
        };
        shell.info(&format!("turn {n}: model answered in {} ms", reply.ms));
        run.log(Event::ModelReply {
            text: reply.text.clone(),
            prompt_tokens: reply.prompt_tokens,
            reply_tokens: reply.reply_tokens,
            ms: reply.ms,
        })?;
        let model_server_mb = MacMemory.model_server_mb();
        run.log(Event::Memory {
            pebble_mb: MacMemory.pebble_mb(),
            model_server_mb,
        })?;
        if model_server_mb > MODEL_SERVER_WARN_MB {
            shell.error(&format!(
                "the model server uses {model_server_mb} MB. If it keeps growing, run \
                 launchctl setenv LLAMA_ARG_CACHE_RAM 0 and restart Ollama (NOTES.md)"
            ));
        }
        if control.stopped() {
            return Ok("stopped".into());
        }
        let parsed = dialect.parse(&reply.text);
        log_parsed(run, &parsed)?;
        for (line, reason) in &parsed.errors {
            let (line, reason) = (line.clone(), reason.clone());
            history.record(n, &Event::ParseError { line, reason });
        }
        if !shell.settings.live {
            dry_run(run, shell, &parsed.commands, &elements)?;
            return Ok("dry_run".into());
        }
        if !shell.keys_ok.load(std::sync::atomic::Ordering::SeqCst) {
            shell.error("live mode refused: the stop key is not available");
            run.log(Event::LiveRefused {
                reason: "the stop key (Esc twice) is not available".into(),
            })?;
            dry_run(run, shell, &parsed.commands, &elements)?;
            return Ok("live_refused".into());
        }
        if !turns.had_commands(!parsed.commands.is_empty()) {
            run.log(Event::LimitReached {
                limit: format!("{MAX_EMPTY_TURNS} turns without a usable command"),
            })?;
            return Ok("no_commands".into());
        }
        history.set_elements(elements.clone());
        hands.set_elements(elements);
        // A turn where every command failed cannot have finished the request: skip the check.
        acted = false;
        let outcome = run_batch(&parsed.commands, &mut hands, &control, &mut |e| {
            acted |= matches!(e, Event::ExecutionResult { ok: true, .. });
            history.record(n, &e);
            let _ = run.log(e);
        });
        match outcome {
            // A failed step goes into the history, and the model tries another way.
            Outcome::Continue | Outcome::Failed(_) => {}
            end => return Ok(outcome_name(&end)),
        }
    }
}

/// Asks whether the request is complete. A model error counts as no: the turn goes on.
fn complete(
    shell: &Shell,
    client: &ModelClient,
    run: &mut Run,
    request: &str,
    history: &History,
    jpeg: &[u8],
) -> std::io::Result<bool> {
    let question = done_question(request, &history.text());
    let mut body = client.question_body(&[Message::with_image("user", &question, jpeg)]);
    body["max_tokens"] = 3.into();
    match tauri::async_runtime::block_on(client.chat(&body)) {
        Ok(reply) => {
            let yes = says_yes(&reply.text);
            run.log(Event::DoneCheck {
                question,
                answer: reply.text,
                ms: reply.ms,
            })?;
            Ok(yes)
        }
        Err(e) => {
            shell.error(&format!("done check failed: {e}"));
            Ok(false)
        }
    }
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

fn finish_with_error(mut run: Run, shell: &Shell, error: String) -> std::io::Result<()> {
    shell.error(&error);
    run.log(Event::ModelError { error })?;
    run.finish("model_error")?;
    Ok(())
}
