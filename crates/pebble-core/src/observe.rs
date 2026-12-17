//! What the model is told about the screen besides the image: the numbered element list.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::command::from_screen;

/// One element of the numbered list. The frame is in screen points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub role: String,
    pub label: String,
    /// The text in a field. Never read from a password field.
    pub value: Option<String>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub secure: bool,
    /// The active tab, a chosen radio button or a ticked checkbox.
    pub selected: bool,
    /// The field that has keyboard focus.
    pub focused: bool,
}

/// Ollama's default context is 4096 tokens, and the image takes about 1100 of them.
/// About 3.5 characters make a token, so this keeps the list near 1300 tokens.
pub const MAX_LISTING: usize = 4500;

/// Keeps two of each role and label, such as a "Close tab" button on every tab.
pub fn drop_repeats(elements: &mut Vec<Element>) {
    let mut seen = HashMap::new();
    elements.retain(|e| {
        let n = seen.entry((e.role.clone(), e.label.clone())).or_insert(0);
        *n += 1;
        *n <= 2
    });
}

/// The numbered list as the model reads it, positions on the model's 0 to 1000 scale.
/// Elements past the size limit are dropped from `elements` too, so `#N` only names listed ones.
pub fn listing(app: &str, elements: &mut Vec<Element>, screen: (f64, f64)) -> String {
    let mut out =
        format!("Front app: {app}\nElements (number, role, label, center from 0 to 1000):\n");
    for (i, e) in elements.iter().enumerate() {
        let (cx, cy) = from_screen(e.x + e.w / 2.0, e.y + e.h / 2.0, screen.0, screen.1);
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
