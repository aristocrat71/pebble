//! OS jobs behind traits. A second OS is a new module that implements them.

#[cfg(target_os = "macos")]
pub mod macos;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotKey {
    ToggleListening,
    OpenTextBar,
    /// Esc reaches the front app too. Pebble only watches it.
    Escape,
    /// The user moved the mouse, clicked, scrolled or typed. Pebble's own events never count.
    UserInput,
}

pub trait GlobalKeys {
    /// Starts catching Pebble's keys and calls `on_key` for each press.
    /// The `\` keys never reach the front app.
    fn start(&self, on_key: Box<dyn Fn(HotKey) + Send + Sync>) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRef {
    pub pid: i32,
    pub name: String,
}

pub trait FrontApp {
    fn front(&self) -> Option<AppRef>;
    fn activate(&self, app: &AppRef) -> bool;
    /// The running app that would open `url`, such as the default browser. None if not running.
    fn browser_for(&self, url: &str) -> Option<AppRef>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    InputMonitoring,
    Accessibility,
    Microphone,
}

impl Permission {
    pub const ALL: [Permission; 3] = [
        Permission::InputMonitoring,
        Permission::Accessibility,
        Permission::Microphone,
    ];
}

/// Whether the computer is playing sound right now, from any app.
pub trait Media {
    fn playing(&self) -> bool;
}

pub trait Permissions {
    fn granted(&self, p: Permission) -> bool;
    /// Does what lets the user allow `p`: the system prompt, or the matching
    /// System Settings pane with Pebble already in its list.
    fn grant(&self, p: Permission);
}

/// Sends input to the OS. Coordinates are screen points from the top-left corner.
pub trait Input {
    fn click(&self, x: f64, y: f64) -> Result<(), String>;
    fn drag(&self, from: (f64, f64), to: (f64, f64)) -> Result<(), String>;
    fn type_text(&self, text: &str) -> Result<(), String>;
    /// Modifiers first, then one main key, as the command language writes them.
    fn press(&self, keys: &[String]) -> Result<(), String>;
    /// Positive `dy` scrolls up, positive `dx` scrolls left, both in lines.
    fn scroll(&self, dx: i32, dy: i32) -> Result<(), String>;
    fn media_key(&self, key: MediaKey) -> Result<(), String>;
    fn open_app(&self, name: &str) -> Result<(), String>;
    /// Names of the apps that `open_app` can open, without ".app".
    fn installed_apps(&self) -> Vec<String>;
    fn open_url(&self, url: &str) -> Result<(), String>;
    fn release_all(&self);
    fn screen_size(&self) -> (f64, f64);
}

/// Reads what is on screen through accessibility, for the safety gate.
pub trait Inspect {
    /// Label of the element at a screen point, or of its nearest labelled parent.
    fn label_at(&self, x: f64, y: f64) -> Option<String>;
    fn focused_is_secure(&self) -> bool;
    fn window_title(&self, pid: i32) -> String;
}

pub use pebble_core::command::MediaKey;
pub use pebble_core::observe::{Element, Tab};

pub trait Elements {
    /// The front window's buttons, links and fields, in screen order.
    fn list(&self, pid: i32) -> Vec<Element>;
    /// Finds `el` again and presses it. An error if it changed or is gone.
    fn press(&self, pid: i32, el: &Element) -> Result<(), String>;
    /// Finds `el` again and gives it keyboard focus.
    fn focus(&self, pid: i32, el: &Element) -> Result<(), String>;
    /// The titles of the app's enabled menu items.
    fn menu_items(&self, pid: i32) -> Vec<String>;
    /// Chooses the enabled menu item with this title.
    fn press_menu(&self, pid: i32, title: &str) -> Result<(), String>;
    /// A browser's tabs in every window, in window and then strip order.
    fn tabs(&self, pid: i32) -> Vec<Tab>;
    /// Selects the first tab with this title and brings its window to the front.
    fn select_tab(&self, pid: i32, title: &str) -> Result<(), String>;
}
