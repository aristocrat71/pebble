use pebble_core::command::from_screen;
use pebble_core::trace::Run;
use pebble_platform::macos::{MacElements, MacInput, MacScreen};
use pebble_platform::{AppRef, Element, Elements, Input, Screen};

/// What the model is shown for one step.
pub struct Seen {
    pub jpeg: Vec<u8>,
    /// The saved frame's file name, or a note that it was skipped.
    pub frame: String,
    pub elements: Vec<Element>,
    pub listing: String,
}

/// Takes the screenshot and the element list, and saves the frame to the run.
pub fn look(run: &mut Run, app: Option<&AppRef>) -> Result<Seen, String> {
    let shot = MacScreen.capture()?;
    let saved = run
        .save_frame(|q| shot.jpeg(q))
        .map_err(|e| e.to_string())?;
    let jpeg = match &saved {
        Some(name) => std::fs::read(run.dir().join(name)).map_err(|e| e.to_string())?,
        None => shot.jpeg(50),
    };
    let mut elements = app.map(|a| MacElements.list(a.pid)).unwrap_or_default();
    drop_repeats(&mut elements);
    let listing = listing(
        app.map(|a| a.name.as_str()).unwrap_or("unknown"),
        &mut elements,
    );
    let frame = saved.unwrap_or_else(|| "frame skipped: run size limit".into());
    Ok(Seen {
        jpeg,
        frame,
        elements,
        listing,
    })
}

/// Keeps two of each role and label, such as a "Close tab" button on every tab.
fn drop_repeats(elements: &mut Vec<Element>) {
    let mut seen = std::collections::HashMap::new();
    elements.retain(|e| {
        let n = seen.entry((e.role.clone(), e.label.clone())).or_insert(0);
        *n += 1;
        *n <= 2
    });
}

/// Ollama's default context is 4096 tokens, and the image takes about 1100 of them.
/// About 3.5 characters make a token, so this keeps the list near 1300 tokens.
const MAX_LISTING: usize = 4500;

/// The numbered list as the model reads it, positions on the model's 0 to 1000 scale. Elements past the
/// size limit are dropped from `elements` too, so `#N` only names listed ones.
fn listing(app: &str, elements: &mut Vec<Element>) -> String {
    let (sw, sh) = MacInput.screen_size();
    let mut out =
        format!("Front app: {app}\nElements (number, role, label, center from 0 to 1000):\n");
    for (i, e) in elements.iter().enumerate() {
        let (cx, cy) = from_screen(e.x + e.w / 2.0, e.y + e.h / 2.0, sw, sh);
        let role = e.role.trim_start_matches("AX");
        out.push_str(&format!("#{} {role} {:?} at {cx},{cy}", i + 1, e.label));
        if let Some(v) = &e.value {
            out.push_str(&format!(" value {v:?}"));
        }
        if e.secure {
            out.push_str(" (password)");
        }
        if e.selected {
            out.push_str(if e.role == "AXCheckBox" {
                " (checked)"
            } else {
                " (selected)"
            });
        }
        if e.focused {
            out.push_str(" (focused)");
        }
        out.push('\n');
        if out.len() > MAX_LISTING {
            let left = elements.len() - (i + 1);
            out.push_str(&format!("({left} more elements not listed)\n"));
            elements.truncate(i + 1);
            break;
        }
    }
    out
}
