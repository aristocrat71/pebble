//! The debug trail: a click-through panel at the top left that shows each run as it
//! happens. Opened only when Pebble starts with the argument logger=1.

use pebble_core::trace::Event;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::windows;

pub const FLAG: &str = "logger=1";
const LABEL: &str = "trail";
const MAX_TEXT: usize = 300;

/// One line of the trail. `kind` picks its color in the page.
#[derive(Clone, Serialize)]
pub struct Line {
    kind: &'static str,
    text: String,
}

pub fn wanted() -> bool {
    std::env::args().any(|a| a == FLAG)
}

pub fn open(app: &AppHandle) -> tauri::Result<()> {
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
        Event::Observation { app, elements, .. } => {
            let marked: Vec<String> = elements
                .iter()
                .filter(|e| e.selected || e.focused)
                .take(3)
                .map(|e| format!("{:?}", e.label))
                .collect();
            let marked = match marked.is_empty() {
                true => String::new(),
                false => format!(", selected or focused: {}", marked.join(", ")),
            };
            (
                "sees",
                format!("{app}, {} elements{marked}", elements.len()),
            )
        }
        Event::QueueStep {
            n,
            of,
            kind,
            text,
            model,
        } => (
            "plans",
            format!("step {n} of {of}, {kind} with {model}: {text}"),
        ),
        Event::ModelReply { text, ms, .. } => (
            "thinks",
            format!("{} ({:.1} s)", text.trim(), *ms as f64 / 1000.0),
        ),
        Event::ModelError { error } => ("error", error.clone()),
        Event::ParseError { line, reason } => ("error", format!("{line}: {reason}")),
        Event::GateVerdict {
            command,
            verdict,
            reason,
        } if verdict != "allow" => ("asks", format!("{verdict} {command}: {reason}")),
        Event::UserAnswer { question, answer } => ("asks", format!("{question} {answer}")),
        Event::DryRun { would, .. } => ("does", format!("dry run: {would}")),
        Event::ExecutionResult {
            command, ok: true, ..
        } => ("does", command.clone()),
        Event::ExecutionResult { command, error, .. } => (
            "error",
            format!("{command}: {}", error.as_deref().unwrap_or("failed")),
        ),
        Event::BatchCut { dropped } => ("does", format!("screen changed, {dropped} skipped")),
        Event::LiveRefused { reason } => ("error", reason.clone()),
        Event::LimitReached { limit } => ("end", format!("limit: {limit}")),
        Event::RunFinished { outcome } => ("end", outcome.clone()),
        _ => return None,
    };
    let text = match text.char_indices().nth(MAX_TEXT) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text,
    };
    Some(Line { kind, text })
}
