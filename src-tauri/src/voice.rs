use std::sync::Mutex;
use std::time::{Duration, Instant};

use pebble_core::State;
use pebble_core::trace::InputKind;
use pebble_speech::{Engine, Recording};
use tauri::{AppHandle, Manager};

use crate::agent::{self, Input};
use crate::shell::Shell;

/// A recording shorter than this was a slip of the key, not a request.
const SHORTEST: Duration = Duration::from_millis(300);

/// The microphone while it records, and the speech model, kept loaded between requests.
pub struct Voice {
    recording: Mutex<Option<Recording>>,
    engine: Mutex<Engine>,
}

impl Voice {
    pub fn new(model: &std::path::Path) -> Self {
        Self {
            recording: Mutex::new(None),
            engine: Mutex::new(Engine::new(model)),
        }
    }
}

/// Frees the speech model before Pebble exits. See `Engine::unload`.
pub fn unload(app: &AppHandle) {
    let voice = app.state::<Voice>();
    voice
        .engine
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .unload();
}

/// Loads the speech model in the background, so the first request does not wait for it.
pub fn warm(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        let result = app.state::<Voice>().engine.lock().unwrap().load();
        let shell = app.state::<Shell>();
        match result {
            Ok(()) => shell.info(&format!(
                "speech model loaded in {} ms",
                start.elapsed().as_millis()
            )),
            Err(e) => shell.error(&format!("{e}. Run scripts/fetch-speech-model.sh")),
        }
    });
}

pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || match Recording::start() {
        Ok(rec) => *app.state::<Voice>().recording.lock().unwrap() = Some(rec),
        Err(e) => {
            let shell = app.state::<Shell>();
            shell.error(&format!("microphone: {e}"));
            shell.set_state(&app, State::Idle);
        }
    });
}

pub fn finish(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let shell = app.state::<Shell>();
        let Some(rec) = wait_for_recording(&app) else {
            shell.error("the microphone was not open");
            return shell.set_state(&app, State::Idle);
        };
        let take = rec.stop();
        if take.duration() < SHORTEST || take.is_silent() {
            shell.info("heard nothing; if macOS asked for the microphone, allow it and try again");
            return shell.set_state(&app, State::Idle);
        }
        let samples = take.samples();
        drop(take);
        let voice = app.state::<Voice>();
        let heard = {
            let mut engine = voice.engine.lock().unwrap();
            match engine.load() {
                Ok(()) => engine.transcribe(&samples),
                Err(e) => Err(e),
            }
        };
        let audio_ms = (samples.len() as u64 * 1000) / u64::from(pebble_speech::SPEECH_RATE);
        match heard {
            Ok(text) if !text.is_empty() => {
                let input = Input {
                    kind: InputKind::Voice,
                    text,
                    audio_ms: Some(audio_ms),
                };
                tauri::async_runtime::spawn(agent::run(app.clone(), input));
            }
            Ok(_) => shell.set_state(&app, State::Idle),
            Err(e) => {
                shell.error(&e.to_string());
                shell.set_state(&app, State::Idle);
            }
        }
    });
}

/// The microphone opens on another thread, so a very quick second press can arrive first.
fn wait_for_recording(app: &AppHandle) -> Option<Recording> {
    let voice = app.state::<Voice>();
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        if let Some(rec) = voice.recording.lock().unwrap().take() {
            return Some(rec);
        }
        if Instant::now() > deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
