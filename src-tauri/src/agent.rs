use chrono::Utc;
use pebble_core::State;
use pebble_core::command::{Command, Parsed, SYSTEM_PROMPT, describe, parse};
use pebble_core::runner::{Outcome, run_batch};
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_model::{Message, ModelClient};
use pebble_platform::FrontApp;
use pebble_platform::macos::MacFrontApp;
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

/// Ask the model for one batch of commands, then run it live or in dry run.
pub async fn run(app: AppHandle, input: Input) {
    let shell = app.state::<Shell>();
    shell.set_state(&app, State::Working);
    if let Err(e) = traced(&app, &shell, input).await {
        shell.error(&format!("trace failed: {e}"));
    }
    shell.set_state(&app, State::Done);
    if let Err(e) = prune(&shell.runs, &shell.limits, Utc::now()) {
        shell.error(&format!("prune failed: {e}"));
    }
}

async fn traced(app: &AppHandle, shell: &Shell, input: Input) -> std::io::Result<()> {
    let target = MacFrontApp.front();
    let text = input.text;
    let mut run = Run::start(&shell.runs, &shell.limits, Utc::now())?;
    run.log(Event::InputReceived {
        kind: input.kind,
        text: text.clone(),
    })?;
    if let Some(ms) = input.audio_ms {
        run.log(Event::AudioLength { ms })?;
        run.log(Event::Transcript { text: text.clone() })?;
    }
    let client = match ModelClient::new(&shell.settings.model) {
        Ok(c) => c,
        Err(e) => return finish_with_error(run, shell, e.to_string()),
    };
    run.next_step();
    let body = client.body(&[
        Message::new("system", SYSTEM_PROMPT),
        Message::new("user", &text),
    ]);
    run.log(Event::ModelRequest {
        model: client.model().into(),
        body: body.clone(),
    })?;
    let reply = match client.chat(&body).await {
        Ok(r) => r,
        Err(e) => return finish_with_error(run, shell, e.to_string()),
    };
    shell.info(&format!("model answered in {} ms", reply.ms));
    run.log(Event::ModelReply {
        text: reply.text.clone(),
        prompt_tokens: reply.prompt_tokens,
        reply_tokens: reply.reply_tokens,
        ms: reply.ms,
    })?;
    let parsed = parse(&reply.text);
    log_parsed(&mut run, &parsed)?;
    if !shell.settings.live {
        dry_run(&mut run, shell, &parsed.commands)?;
        run.finish("dry_run")?;
        return Ok(());
    }
    if !shell.keys_ok.load(std::sync::atomic::Ordering::SeqCst) {
        shell.error("live mode refused: the stop key is not available");
        run.log(Event::LiveRefused {
            reason: "the stop key (Esc twice) is not available".into(),
        })?;
        dry_run(&mut run, shell, &parsed.commands)?;
        run.finish("live_refused")?;
        return Ok(());
    }
    let (run, outcome) = live(app.clone(), run, parsed.commands, target).await;
    shell.info(&format!("live run ended: {outcome:?}"));
    run.finish(&outcome_name(&outcome))?;
    Ok(())
}

async fn live(
    app: AppHandle,
    mut run: Run,
    cmds: Vec<(String, Command)>,
    target: Option<pebble_platform::AppRef>,
) -> (Run, Outcome) {
    let shell = app.state::<Shell>();
    shell.run.begin();
    let task_app = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut hands = LiveHands::new(target);
        let control = AppControl(task_app);
        let outcome = run_batch(&cmds, &mut hands, &control, &mut |e| {
            let _ = run.log(e);
        });
        (run, outcome)
    })
    .await;
    shell.run.end();
    result.expect("live run task")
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

fn dry_run(run: &mut Run, shell: &Shell, cmds: &[(String, Command)]) -> std::io::Result<()> {
    for (line, cmd) in cmds {
        let would = describe(cmd);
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
