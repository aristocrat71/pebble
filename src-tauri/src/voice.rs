use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use pebble_core::trace::InputKind;
use pebble_speech::resample::resample;
use pebble_speech::vad::Segmenter;
use pebble_speech::{Engine, Listener, SPEECH_RATE, is_filler};
use tauri::{AppHandle, Manager};

use crate::agent::{self, Input};
use crate::shell::Shell;

/// A microphone that gives only zeros this long was refused by macOS.
const SILENT_CHECK_MS: u64 = 3000;

/// The open microphone and the speech model. Both are in memory only while listening is on.
pub struct Voice {
    listening: AtomicBool,
    /// Counts each start and stop. A request heard in an earlier session never runs.
    session: AtomicU64,
    mic: Mutex<Option<Listener>>,
    /// The input picked in the tray, or `None` for the one chosen in System Settings.
    mic_name: Mutex<Option<String>>,
    engine: Mutex<Engine>,
}

impl Voice {
    pub fn new(model: &Path, mic: Option<String>) -> Self {
        Self {
            listening: AtomicBool::new(false),
            session: AtomicU64::new(0),
            mic: Mutex::new(None),
            mic_name: Mutex::new(mic),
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
fn warm(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let voice = app.state::<Voice>();
        let mut engine = voice.engine.lock().unwrap();
        // Listening may have stopped before this thread got the model.
        if !voice.listening.load(Ordering::SeqCst) || engine.is_loaded() {
            return;
        }
        let start = Instant::now();
        let result = engine.load();
        let model = engine.path().display().to_string();
        drop(engine);
        let shell = app.state::<Shell>();
        match result {
            Ok(()) => shell.info(&format!(
                "speech model {model} loaded in {} ms",
                start.elapsed().as_millis()
            )),
            Err(e) => shell.error(&format!("{e}. Run scripts/fetch-speech-model.sh")),
        }
    });
}

pub fn chosen_mic(app: &AppHandle) -> Option<String> {
    app.state::<Voice>().mic_name.lock().unwrap().clone()
}

/// Uses another microphone from now on, and moves to it at once if listening.
pub fn use_mic(app: &AppHandle, name: Option<String>) {
    *app.state::<Voice>().mic_name.lock().unwrap() = name;
    if is_listening(app) {
        stop(app);
        start(app);
    }
}

pub fn is_listening(app: &AppHandle) -> bool {
    app.state::<Voice>().listening.load(Ordering::SeqCst)
}

/// Opens the microphone on another thread: keys arrive on the key tap's thread.
pub fn start(app: &AppHandle) {
    let voice = app.state::<Voice>();
    voice.listening.store(true, Ordering::SeqCst);
    let shell = app.state::<Shell>();
    shell.set_state(app, shell.state().on_listen_toggle(true));
    warm(app);
    let session = voice.session.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        let (tx, rx) = mpsc::channel();
        let voice = app.state::<Voice>();
        let shell = app.state::<Shell>();
        let wanted = voice.mic_name.lock().unwrap().clone();
        match Listener::start(tx, wanted.as_deref()) {
            // A stop that came while the microphone opened wins: dropping it closes it.
            Ok(_) if voice.session.load(Ordering::SeqCst) != session => {}
            Ok(mic) => {
                let rate = mic.rate();
                shell.info(&format!("listening on {}", mic.name()));
                *voice.mic.lock().unwrap() = Some(mic);
                hear(&app, rx, rate, session);
            }
            Err(e) => {
                shell.note(&app, &format!("microphone: {e}"));
                stop(&app);
            }
        }
    });
}

/// Closes the microphone. Requests already heard but not yet run are dropped.
pub fn stop(app: &AppHandle) {
    let voice = app.state::<Voice>();
    voice.listening.store(false, Ordering::SeqCst);
    voice.session.fetch_add(1, Ordering::SeqCst);
    voice.mic.lock().unwrap().take();
    let shell = app.state::<Shell>();
    shell.set_state(app, shell.state().on_listen_toggle(false));
    // A request still being heard holds the model, so it is freed off the key thread.
    let app = app.clone();
    std::thread::spawn(move || {
        let voice = app.state::<Voice>();
        let mut engine = voice.engine.lock().unwrap();
        if !voice.listening.load(Ordering::SeqCst) && engine.is_loaded() {
            engine.unload();
            app.state::<Shell>().info("speech model freed");
        }
    });
}

/// Runs until the microphone closes: cuts its sound into requests and runs each in turn.
fn hear(app: &AppHandle, sound: Receiver<Vec<f32>>, rate: u32, session: u64) {
    let voice = app.state::<Voice>();
    let mut segmenter = Segmenter::new(rate);
    let (mut heard, mut loudest) = (0u64, 0f32);
    for chunk in sound {
        if heard < SILENT_CHECK_MS {
            heard += chunk.len() as u64 * 1000 / u64::from(rate.max(1));
            loudest = chunk.iter().fold(loudest, |m, s| m.max(s.abs()));
            if heard >= SILENT_CHECK_MS && loudest == 0.0 {
                let msg = "the microphone gives only silence: allow Pebble under Microphone";
                app.state::<Shell>().note(app, msg);
            }
        }
        for request in segmenter.push(&chunk) {
            if voice.session.load(Ordering::SeqCst) != session {
                return;
            }
            run(app, &request, rate);
        }
    }
}

fn run(app: &AppHandle, request: &[f32], rate: u32) {
    let shell = app.state::<Shell>();
    let samples: Vec<f32> = resample(request, rate, SPEECH_RATE)
        .into_iter()
        .map(|s| s.clamp(-1.0, 1.0))
        .collect();
    let voice = app.state::<Voice>();
    let heard = {
        let mut engine = voice.engine.lock().unwrap();
        engine.load().and_then(|()| engine.transcribe(&samples))
    };
    let audio_ms = (samples.len() as u64 * 1000) / u64::from(SPEECH_RATE);
    match heard {
        Ok(text) if is_filler(&text) => shell.info(&format!("ignored filler {text:?}")),
        Ok(text) => {
            let input = Input {
                kind: InputKind::Voice,
                text,
                audio_ms: Some(audio_ms),
            };
            // One request at a time, in the order they were said.
            tauri::async_runtime::block_on(agent::run(app.clone(), input));
        }
        Err(e) => shell.error(&e.to_string()),
    }
}
