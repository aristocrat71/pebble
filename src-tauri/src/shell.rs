use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use pebble_core::State;
use pebble_core::trace::{AppLog, Limits};
use pebble_platform::{AppRef, Tab};

use crate::control::RunFlags;
use crate::settings::{self, Gradient, Settings};
use tauri::{AppHandle, Emitter};

/// App-wide values that commands and key handlers share.
pub struct Shell {
    state: Mutex<State>,
    pub log: AppLog,
    pub runs: PathBuf,
    pub limits: Limits,
    pub settings: Settings,
    settings_path: PathBuf,
    /// Starts as the setting; the tray menu changes it while Pebble runs.
    gradient: Mutex<Gradient>,
    /// The app that was in front when the text bar opened.
    pub bar_owner: Mutex<Option<AppRef>>,
    pub run: RunFlags,
    /// False if the key tap failed. Pebble then refuses to act: there is no stop key.
    pub keys_ok: AtomicBool,
    choice: Mutex<Option<Choice>>,
}

/// Open tabs shown as a numbered list, waiting for the user to pick one.
pub struct Choice {
    pub browser: AppRef,
    pub tabs: Vec<Tab>,
    until: Instant,
}

/// The list stays this long; the avatar hides it after the same time.
const CHOICE_FOR: Duration = Duration::from_secs(30);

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
            gradient: Mutex::new(settings.avatar_gradient),
            settings,
            settings_path,
            bar_owner: Mutex::new(None),
            run: RunFlags::default(),
            keys_ok: AtomicBool::new(false),
            choice: Mutex::new(None),
        }
    }

    pub fn gradient(&self) -> Gradient {
        *self.gradient.lock().unwrap()
    }

    pub fn set_gradient(&self, app: &AppHandle, gradient: Gradient) {
        *self.gradient.lock().unwrap() = gradient;
        let _ = app.emit("gradient", gradient.name());
        self.save_setting("avatar_gradient", gradient.name().into());
    }

    pub fn save_setting(&self, key: &str, value: serde_json::Value) {
        if let Err(e) = settings::save_field(&self.settings_path, key, value) {
            self.error(&format!("could not save {key}: {e}"));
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
    /// Shows the tabs next to the avatar until one is picked or the time runs out.
    pub fn offer(&self, app: &AppHandle, browser: AppRef, tabs: Vec<Tab>) {
        let shown: Vec<String> = tabs.iter().map(Tab::shown).collect();
        let _ = app.emit("choices", &shown);
        let until = Instant::now() + CHOICE_FOR;
        *self.choice.lock().unwrap() = Some(Choice {
            browser,
            tabs,
            until,
        });
    }

    /// The shown list, if it has not run out, and hides it: only the next request may pick.
    pub fn take_choice(&self, app: &AppHandle) -> Option<Choice> {
        let choice = self.choice.lock().unwrap().take()?;
        let _ = app.emit("choices", Vec::<String>::new());
        (Instant::now() < choice.until).then_some(choice)
    }

    pub fn note(&self, app: &AppHandle, msg: &str) {
        self.error(msg);
        let _ = app.emit("note", msg);
    }
}
