//! Microphone capture and Parakeet transcription, all on this machine.
//! The approach is copied from Odyn's speech code. Audio is never written to disk.

mod engine;
pub mod resample;
pub mod take;

pub use engine::{Engine, SpeechError};
pub use take::{SPEECH_RATE, Take};
