//! One recording, in memory only, mixed to one channel. Copied from Odyn's audio code.

use std::time::Duration;

use crate::resample;

/// The sample rate that the speech model takes.
pub const SPEECH_RATE: u32 = 16_000;
/// A recording stops taking sound after this long, so a forgotten `\` cannot fill the memory.
pub const LONGEST: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct Take {
    rate: u32,
    channels: usize,
    mono: Vec<f32>,
    limit: usize,
}

impl Take {
    pub fn new(rate: u32, channels: u16) -> Self {
        Self {
            rate,
            channels: usize::from(channels.max(1)),
            mono: Vec::new(),
            limit: (u64::from(rate) * LONGEST.as_secs()) as usize,
        }
    }

    /// Adds sound as the microphone gives it: the channels in turn, from -1 to 1.
    pub fn push(&mut self, samples: impl IntoIterator<Item = f32>) {
        let mut samples = samples.into_iter();
        while self.mono.len() < self.limit {
            let Some(first) = samples.next() else { return };
            let rest: f32 = samples.by_ref().take(self.channels - 1).sum();
            self.mono.push((first + rest) / self.channels as f32);
        }
    }

    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.mono.len() as f64 / f64::from(self.rate.max(1)))
    }

    /// True when every sample rounds to 0 at 16 bits. A refused microphone gives this.
    pub fn is_silent(&self) -> bool {
        self.mono
            .iter()
            .all(|s| (s.abs() * f32::from(i16::MAX)).round() == 0.0)
    }

    /// The recording for the speech model: one channel at 16 kHz, samples from -1 to 1.
    pub fn samples(&self) -> Vec<f32> {
        let resampled = resample::resample(&self.mono, self.rate, SPEECH_RATE);
        resampled.into_iter().map(|s| s.clamp(-1.0, 1.0)).collect()
    }
}
