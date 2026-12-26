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

/// A field that takes typed text.
pub fn is_text_box(e: &Element) -> bool {
    let boxes = ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"];
    boxes.contains(&e.role.as_str())
}

pub fn type_into(elements: &[Element]) -> TypeInto {
    let is_box = is_text_box;
    if elements.iter().any(|e| is_box(e) && e.focused) {
        return TypeInto::Focused;
    }
    match elements.iter().position(|e| is_box(e) && !e.secure) {
        Some(n) => TypeInto::Box(n),
        None if elements.iter().any(is_box) => TypeInto::Nowhere,
        None => TypeInto::App,
    }
}

/// An open browser tab. The address is empty when the browser does not give it.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub title: String,
    pub url: String,
}

impl Tab {
    /// "Title - github.com/aristocrat71/pebble": the address without its scheme or www.
    /// Long titles are cut, so the address still shows in one line.
    pub fn shown(&self) -> String {
        let url = self
            .url
            .split_once("://")
            .map_or(self.url.as_str(), |(_, u)| u);
        let url = url.trim_start_matches("www.").trim_end_matches('/');
        let title = match self.title.char_indices().nth(45) {
            Some((i, _)) => format!("{}…", &self.title[..i]),
            None => self.title.clone(),
        };
        match url.is_empty() {
            true => title,
            false => format!("{title} - {url}"),
        }
    }
}
