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

/// Where typed text goes, chosen from the front window's elements.
#[derive(Debug, PartialEq)]
pub enum TypeInto {
    /// A text box already has keyboard focus.
    Focused,
    /// No box has focus: element `n` (0-based) is the first box that is not a password field.
    Box(usize),
    /// The window has no text boxes, as in a terminal: keystrokes go straight to the app.
    App,
    /// The only boxes are password fields, which Pebble never types into.
    Nowhere,
}

pub fn type_into(elements: &[Element]) -> TypeInto {
    let boxes = ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"];
    let is_box = |e: &Element| boxes.contains(&e.role.as_str());
    if elements.iter().any(|e| is_box(e) && e.focused) {
        return TypeInto::Focused;
    }
    match elements.iter().position(|e| is_box(e) && !e.secure) {
        Some(n) => TypeInto::Box(n),
        None if elements.iter().any(is_box) => TypeInto::Nowhere,
        None => TypeInto::App,
    }
}

/// A menu item of the front app and the keys that choose it, as `press` takes them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shortcut {
    pub item: String,
    pub keys: String,
}

/// The shortcuts share the listing's size limit, so they take room from the elements.
pub const MAX_SHORTCUTS: usize = 1200;

/// One line, in menu order, cut at `MAX_SHORTCUTS` characters. Empty if there are none.
pub fn shortcut_line(shortcuts: &[Shortcut]) -> String {
    let mut line = String::new();
    for s in shortcuts {
        let part = format!("{} {}; ", s.item, s.keys);
        if line.len() + part.len() > MAX_SHORTCUTS {
            break;
        }
        line.push_str(&part);
    }
    match line.is_empty() {
        true => line,
        false => format!(
            "Menu shortcuts (item keys): {}\n",
            line.trim_end_matches("; ")
        ),
    }
}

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
    listing_with(app, elements, screen, &[])
}

/// `listing`, with the front app's menu shortcuts above the elements.
pub fn listing_with(
    app: &str,
    elements: &mut Vec<Element>,
    screen: (f64, f64),
    shortcuts: &[Shortcut],
) -> String {
    // Shortcuts first: after a long element list, the model overlooked them.
    let mut out = format!(
        "Front app: {app}\n{}Elements (number, role, label, center from 0 to 1000):\n",
        shortcut_line(shortcuts)
    );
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
