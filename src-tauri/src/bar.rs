use chrono::Utc;
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_platform::FrontApp;
use pebble_platform::macos::MacFrontApp;
use tauri::{AppHandle, Emitter, Manager};
use tauri_nspanel::ManagerExt;

use crate::shell::Shell;

pub fn open(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let front = MacFrontApp.front();
    shell.info(&format!(
        "text bar opened over {:?}",
        front.as_ref().map(|a| &a.name)
    ));
    *shell.bar_owner.lock().unwrap() = front;
    if let Ok(bar) = app.get_webview_panel("bar") {
        bar.show_and_make_key();
    }
    let _ = app.emit_to("bar", "bar-opened", ());
}

/// Enter sends `Some(text)` and Esc sends `None`. Either way the bar closes.
#[tauri::command]
pub fn submit_text(app: AppHandle, shell: tauri::State<Shell>, text: Option<String>) {
    if let Ok(bar) = app.get_webview_panel("bar") {
        bar.hide();
    }
    restore_focus(&shell);
    if let Some(text) = text {
        if let Err(e) = record_typed(&shell, text) {
            shell.error(&format!("trace failed: {e}"));
        }
    }
}

fn restore_focus(shell: &Shell) {
    let Some(owner) = shell.bar_owner.lock().unwrap().take() else {
        return;
    };
    // The bar is nonactivating, so the owner is usually still in front.
    if MacFrontApp.front().as_ref() != Some(&owner) && !MacFrontApp.activate(&owner) {
        shell.error(&format!("could not return focus to {}", owner.name));
    }
}

/// Until the agent exists (step 3 onward), a typed run is only the input itself.
fn record_typed(shell: &Shell, text: String) -> std::io::Result<()> {
    let mut run = Run::start(&shell.runs, &shell.limits, Utc::now())?;
    run.log(Event::InputReceived {
        kind: InputKind::Typed,
        text,
    })?;
    let dir = run.finish("no_agent_yet")?;
    shell.info(&format!("typed run written to {}", dir.display()));
    prune(&shell.runs, &shell.limits, Utc::now())?;
    Ok(())
}
