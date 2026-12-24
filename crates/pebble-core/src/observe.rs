//! The front window's elements, and where typed text goes among them.

use serde::{Deserialize, Serialize};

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
