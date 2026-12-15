//! Microphone capture and Parakeet transcription, all on this machine.
//! The approach is copied from Odyn's speech code. Audio is never written to disk.

pub mod resample;
pub mod take;

pub use take::{SPEECH_RATE, Take};
