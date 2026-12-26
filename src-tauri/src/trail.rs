//! The debug trail: a click-through panel at the top left that shows each run as it
//! happens. The tray menu turns it on and off.

use pebble_core::trace::Event;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_nspanel::ManagerExt;

use crate::windows;

const LABEL: &str = "trail";
const MAX_TEXT: usize = 300;

/// One line of the trail. `kind` picks its color in the page.
#[derive(Clone, Serialize)]
pub struct Line {
    kind: &'static str,
    text: String,
}

/// The window is made the first time it is shown. After that it is only hidden, so it
/// keeps its lines, and new ones still arrive while it is off.
pub fn show(app: &AppHandle, on: bool) -> tauri::Result<()> {
    match app.get_webview_panel(LABEL) {
        Ok(panel) if on => panel.order_front_regardless(),
        Ok(panel) => panel.hide(),
        Err(_) if on => open(app)?,
        Err(_) => {}
    }
    Ok(())
}

fn open(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("/trail".into()))
        .position(8.0, 32.0)
        .inner_size(460.0, 320.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .focused(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        // Hidden from screen capture, so the model does not read the trail in its screenshot.
        .content_protected(true)
        .build()?;
    windows::make_overlay(&window)
}

/// Sends each event of a run to the trail as one line.
pub fn watcher(app: &AppHandle) -> impl FnMut(&Event) + Send + 'static {
    let app = app.clone();
    move |event| {
        if let Some(line) = line(event) {
            if app.get_webview_window(LABEL).is_some() {
                let _ = app.emit_to(LABEL, "trail", line);
            }
        }
    }
}

fn line(event: &Event) -> Option<Line> {
    let (kind, text) = match event {
        Event::InputReceived { text, .. } => ("request", text.clone()),
        Event::GateVerdict {
            command,
            verdict,
            reason,
        } if verdict != "allow" => ("asks", format!("{verdict} {command}: {reason}")),
        Event::UserAnswer { question, answer } => ("asks", format!("{question} {answer}")),
        Event::ExecutionResult {
            command, ok: true, ..
        } => ("does", command.clone()),
        Event::ExecutionResult { command, error, .. } => (
            "error",
            format!("{command}: {}", error.as_deref().unwrap_or("failed")),
        ),
        Event::BatchCut { dropped } => ("does", format!("screen changed, {dropped} skipped")),
        Event::NoStopKey => ("error", "the stop key (Esc twice) is not available".into()),
        Event::LimitReached { limit } => ("end", format!("limit: {limit}")),
        Event::Matched { commands, ms } => {
            ("matched", format!("{} ({ms} ms)", commands.join(", then ")))
        }
        Event::NotUnderstood { part } => ("error", format!("not understood: {part}")),
        Event::TabChoices { titles } => ("asks", format!("which tab: {}", titles.join(" | "))),
        Event::RunFinished { outcome } => ("end", outcome.clone()),
        _ => return None,
    };
    let text = match text.char_indices().nth(MAX_TEXT) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text,
    };
    Some(Line { kind, text })
}
