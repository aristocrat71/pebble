use chrono::Utc;
use pebble_core::State;
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_model::{Message, ModelClient};
use tauri::{AppHandle, Manager};

use crate::shell::Shell;

const SYSTEM_PROMPT: &str =
    "You are Pebble, an assistant on the user's Mac. Answer in one or two short sentences.";

/// Step 3: send the request to the local model and trace the exchange. No actions yet.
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
                text: reply.text,
                prompt_tokens: reply.prompt_tokens,
                reply_tokens: reply.reply_tokens,
                ms: reply.ms,
            })?;
            run.finish("answered")?;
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
