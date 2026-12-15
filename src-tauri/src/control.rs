use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use pebble_core::State;
use pebble_core::runner::{Answer, Control};
use pebble_core::stop::StopKey;
use tauri::{AppHandle, Emitter, Manager};

use crate::shell::Shell;

const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

/// Shared flags between the key handler and a live run.
#[derive(Default)]
pub struct RunFlags {
    pub live: AtomicBool,
    stop: AtomicBool,
    input: AtomicBool,
    stop_key: Mutex<StopKey>,
    answer: Mutex<Option<Sender<Answer>>>,
}

impl RunFlags {
    pub fn begin(&self) {
        self.stop.store(false, Ordering::SeqCst);
        self.input.store(false, Ordering::SeqCst);
        self.live.store(true, Ordering::SeqCst);
    }

    pub fn end(&self) {
        self.live.store(false, Ordering::SeqCst);
    }

    /// Sends an answer if Pebble is asking. False if no question is open.
    pub fn answer(&self, a: Answer) -> bool {
        match self.answer.lock().unwrap().take() {
            Some(tx) => tx.send(a).is_ok(),
            None => false,
        }
    }

    /// One Esc press: the second within a second stops everything, a single one answers no.
    pub fn escape(&self) -> bool {
        if self.stop_key.lock().unwrap().press(Instant::now()) {
            self.stop.store(true, Ordering::SeqCst);
            self.answer(Answer::Stop);
            return true;
        }
        self.answer(Answer::No);
        false
    }

    pub fn user_moved(&self) {
        if self.live.load(Ordering::Relaxed) {
            self.input.store(true, Ordering::Relaxed);
        }
    }
}

/// The user's side of a live run, as the core runner sees it.
pub struct AppControl(pub AppHandle);

impl Control for AppControl {
    fn stopped(&self) -> bool {
        self.0.state::<Shell>().run.stop.load(Ordering::SeqCst)
    }

    fn user_input(&self) -> bool {
        self.0
            .state::<Shell>()
            .run
            .input
            .swap(false, Ordering::SeqCst)
    }

    fn ask(&self, question: &str) -> Answer {
        let shell = self.0.state::<Shell>();
        let (tx, rx) = mpsc::channel();
        *shell.run.answer.lock().unwrap() = Some(tx);
        shell.set_state(&self.0, State::Asking);
        let _ = self.0.emit("question", question);
        let answer = match rx.recv_timeout(ANSWER_TIMEOUT) {
            Ok(a) => a,
            Err(RecvTimeoutError::Timeout) => Answer::Timeout,
            Err(RecvTimeoutError::Disconnected) => Answer::No,
        };
        shell.run.answer.lock().unwrap().take();
        // Moving to answer is not a reason to pause again.
        shell.run.input.store(false, Ordering::SeqCst);
        shell.set_state(&self.0, State::Working);
        answer
    }
}
