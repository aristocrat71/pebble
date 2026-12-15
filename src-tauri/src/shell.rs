use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pebble_core::State;
use pebble_core::trace::{AppLog, Limits};
use tauri::{AppHandle, Emitter};

/// App-wide values that commands and key handlers share.
pub struct Shell {
    state: Mutex<State>,
    pub log: AppLog,
    pub runs: PathBuf,
    pub limits: Limits,
}

impl Shell {
    pub fn new(home: &Path) -> Self {
        let logs = home.join("Library/Logs/Pebble");
        let limits = Limits::default();
        Self {
            state: Mutex::new(State::Idle),
            log: AppLog::new(&logs.join("pebble.log"), &limits),
            runs: logs.join("runs"),
            limits,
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
}
