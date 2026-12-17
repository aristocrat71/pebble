//! Parakeet through transcribe.cpp. Copied from Odyn's `TranscribeCpp` engine.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Once;

use transcribe_cpp::{Model, RunOptions, Session};

static QUIET: Once = Once::new();

#[derive(Debug, Clone, PartialEq)]
pub enum SpeechError {
    NoModel(PathBuf),
    Load(String),
    NotLoaded,
    Failed(String),
}

impl fmt::Display for SpeechError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoModel(path) => write!(f, "the speech model is not at {}", path.display()),
            Self::Load(why) => write!(f, "the speech model did not load: {why}"),
            Self::NotLoaded => write!(f, "the speech model is not loaded"),
            Self::Failed(why) => write!(f, "the speech model failed: {why}"),
        }
    }
}

impl std::error::Error for SpeechError {}

/// One GGUF model file, and the model in memory once it is loaded.
pub struct Engine {
    path: PathBuf,
    // The session holds the model. Dropping it gives the memory back.
    session: Option<Session>,
}

impl Engine {
    /// Nothing is read until `load`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            session: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&mut self) -> Result<(), SpeechError> {
        if self.session.is_some() {
            return Ok(());
        }
        if !self.path.is_file() {
            return Err(SpeechError::NoModel(self.path.clone()));
        }
        // The library writes its progress to stderr unless told not to.
        QUIET.call_once(transcribe_cpp::disable_logging);
        let model = Model::load(&self.path).map_err(|e| SpeechError::Load(e.to_string()))?;
        self.session = Some(
            model
                .session()
                .map_err(|e| SpeechError::Load(e.to_string()))?,
        );
        Ok(())
    }

    /// Must run before the process exits: ggml's Metal device checks at exit that no
    /// model still holds GPU memory, and aborts if one does.
    pub fn unload(&mut self) {
        self.session = None;
    }

    pub fn is_loaded(&self) -> bool {
        self.session.is_some()
    }

    /// Text of one recording: one channel at 16 kHz, samples from -1 to 1.
    pub fn transcribe(&mut self, samples: &[f32]) -> Result<String, SpeechError> {
        let session = self.session.as_mut().ok_or(SpeechError::NotLoaded)?;
        if samples.is_empty() {
            return Ok(String::new());
        }
        let heard = session
            .run(samples, &RunOptions::default())
            .map_err(|e| SpeechError::Failed(e.to_string()))?;
        Ok(heard.text.trim().to_string())
    }
}
