use chrono::Utc;
use pebble_core::State;
use pebble_core::command::{SYSTEM_PROMPT, describe, parse};
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_model::{Message, ModelClient};
use tauri::{AppHandle, Manager};

use crate::shell::Shell;

/// Step 4: ask the model for commands and run them in dry run. Nothing is sent to the OS.
pub async fn run(app: AppHandle, kind: InputKind, text: String) {
    let shell = app.state::<Shell>();
    shell.set_state(&app, State::Working);
    if let Err(e) = traced(&shell, kind, text).await {
        shell.error(&format!("trace failed: {e}"));
    }
    shell.set_state(&app, State::Done);
    if let Err(e) = prune(&shell.runs, &shell.limits, Utc::now()) {
        shell.error(&format!("prune failed: {e}"));
    }
}

async fn traced(shell: &Shell, kind: InputKind, text: String) -> std::io::Result<()> {
    let mut run = Run::start(&shell.runs, &shell.limits, Utc::now())?;
    run.log(Event::InputReceived {
        kind,
        text: text.clone(),
    })?;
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
    match client.chat(&body).await {
        Ok(reply) => {
            shell.info(&format!("model answered in {} ms", reply.ms));
            run.log(Event::ModelReply {
                text: reply.text.clone(),
                prompt_tokens: reply.prompt_tokens,
                reply_tokens: reply.reply_tokens,
                ms: reply.ms,
            })?;
            dry_run(&mut run, shell, &reply.text)?;
            run.finish("dry_run")?;
            Ok(())
        }
        Err(e) => finish_with_error(run, shell, e.to_string()),
    }
}

fn finish_with_error(mut run: Run, shell: &Shell, error: String) -> std::io::Result<()> {
    shell.error(&error);
    run.log(Event::ModelError { error })?;
    run.finish("model_error")?;
    Ok(())
}

fn dry_run(run: &mut Run, shell: &Shell, reply: &str) -> std::io::Result<()> {
    let parsed = parse(reply);
    for (line, reason) in parsed.errors {
        run.log(Event::ParseError { line, reason })?;
    }
    if parsed.dropped > 0 {
        run.log(Event::BatchCut {
            dropped: parsed.dropped,
        })?;
    }
    for (line, cmd) in parsed.commands {
        let command = serde_json::to_value(&cmd).expect("commands serialize");
        run.log(Event::ParsedCommand {
            line: line.clone(),
            command,
        })?;
        let would = describe(&cmd);
        println!("dry run: {would}");
        shell.info(&format!("dry run: {would}"));
        run.log(Event::DryRun {
            command: line,
            would,
        })?;
    }
    Ok(())
}
