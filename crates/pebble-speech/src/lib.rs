//! Microphone capture and Parakeet transcription, all on this machine.
//! The approach is copied from Odyn's speech code. Audio is never written to disk.

mod engine;
mod mic;
pub mod resample;
pub mod take;
pub mod vad;

pub use engine::{Engine, SpeechError};
pub use mic::Recording;
pub use take::{SPEECH_RATE, Take};
