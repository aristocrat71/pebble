//! OS jobs behind traits. A second OS is a new module that implements them.

#[cfg(target_os = "macos")]
pub mod macos;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotKey {
    ToggleListening,
    OpenTextBar,
}

pub trait GlobalKeys {
    /// Starts catching Pebble's keys and calls `on_key` for each press.
    /// The keys never reach the front app.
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    InputMonitoring,
    Accessibility,
    ScreenRecording,
    Microphone,
}

impl Permission {
    pub const ALL: [Permission; 4] = [
        Permission::InputMonitoring,
        Permission::Accessibility,
        Permission::ScreenRecording,
        Permission::Microphone,
    ];
}

pub trait Permissions {
    fn granted(&self, p: Permission) -> bool;
    /// Shows the system prompt, or adds Pebble to the list in System Settings.
    fn request(&self, p: Permission);
    fn open_settings(&self, p: Permission);
}
