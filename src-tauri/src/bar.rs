use pebble_core::trace::InputKind;
use pebble_platform::FrontApp;
use pebble_platform::macos::MacFrontApp;
use tauri::{AppHandle, Emitter, Manager};
use tauri_nspanel::ManagerExt;

use crate::agent;
use crate::shell::Shell;

/// Opens the bar, or closes it if it is already open. Must run on the main thread.
pub fn toggle(app: &AppHandle) {
    let open = app
        .get_webview_panel("bar")
        .is_ok_and(|bar| bar.is_visible());
    if open {
        close(app);
    } else {
        self::open(app);
    }
}

fn close(app: &AppHandle) {
    if let Ok(bar) = app.get_webview_panel("bar") {
        bar.hide();
    }
    let _ = app.emit_to("bar", "bar-closed", ());
    restore_focus(&app.state::<Shell>());
}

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
pub fn submit_text(app: AppHandle, text: Option<String>) {
    close(&app);
    if let Some(text) = text {
        let input = agent::Input {
            kind: InputKind::Typed,
            text,
            audio_ms: None,
        };
        tauri::async_runtime::spawn(agent::run(app.clone(), input));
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
