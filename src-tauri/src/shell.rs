use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use pebble_core::State;
use pebble_core::trace::{AppLog, Limits};
use pebble_platform::AppRef;

use crate::control::RunFlags;
use crate::settings::Settings;
use tauri::{AppHandle, Emitter};

/// App-wide values that commands and key handlers share.
pub struct Shell {
    state: Mutex<State>,
    pub log: AppLog,
    pub runs: PathBuf,
    pub limits: Limits,
    pub settings: Settings,
    /// The app that was in front when the text bar opened.
    pub bar_owner: Mutex<Option<AppRef>>,
    pub run: RunFlags,
    /// False if the key tap failed. Pebble then refuses to act: there is no stop key.
    pub keys_ok: AtomicBool,
}

impl Shell {
    pub fn new(home: &Path) -> Self {
        let logs = home.join("Library/Logs/Pebble");
        let limits = Limits::default();
        let log = AppLog::new(&logs.join("pebble.log"), &limits);
        let settings_path = home.join("Library/Application Support/Pebble/settings.json");
        let settings = Settings::load(&settings_path).unwrap_or_else(|e| {
            let _ = log.write("ERROR", &format!("bad settings, using defaults: {e}"));
            Settings::default()
        });
        Self {
            state: Mutex::new(State::Idle),
            log,
            runs: logs.join("runs"),
            limits,
            settings,
            bar_owner: Mutex::new(None),
            run: RunFlags::default(),
            keys_ok: AtomicBool::new(false),
        }
    }

    pub fn state(&self) -> State {
        *self.state.lock().unwrap()
    }

    pub fn set_state(&self, app: &AppHandle, state: State) {
        *self.state.lock().unwrap() = state;
        let _ = app.emit("state", state);
    }

    pub fn info(&self, msg: &str) {
        let _ = self.log.write("INFO", msg);
    }

    pub fn error(&self, msg: &str) {
        let _ = self.log.write("ERROR", msg);
    }

    /// Shows `msg` next to the avatar for a few seconds, and logs it.
    pub fn note(&self, app: &AppHandle, msg: &str) {
        self.error(msg);
        let _ = app.emit("note", msg);
    }
}
