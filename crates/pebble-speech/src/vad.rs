//! Cuts a stream of microphone sound into requests at pauses, by loudness alone.
//! Each 30 ms frame counts as speech when it is well above the room's own noise.

use std::collections::VecDeque;

const FRAME_MS: usize = 30;
/// Loud frames in a row before a request starts, so a click or a cough does not.
const START_FRAMES: usize = 3;
/// A pause this long ends a request.
const END_MS: usize = 500;
/// Sound kept from before the start, so the first sound of a word is not cut.
const PREROLL_MS: usize = 300;
/// Requests with less speech than this were noise.
const MIN_SPEECH_MS: usize = 200;
/// A request is cut here even without a pause, so one cannot grow without end.
const MAX_MS: usize = 15_000;
/// Speech must be this many times louder than the room's noise.
const RATIO: f32 = 3.0;
/// The quietest sound that can count as speech, for a very quiet room.
const MIN_LEVEL: f32 = 0.004;
/// Frames spent measuring the room when listening starts, before any request can.
const WARMUP_FRAMES: usize = 10;

pub struct Segmenter {
    frame: usize,
    partial: Vec<f32>,
    noise: f32,
    warmup: usize,
    loud_run: usize,
    before: VecDeque<f32>,
    request: Option<Request>,
}

struct Request {
    sound: Vec<f32>,
    speech_frames: usize,
    quiet_frames: usize,
}

impl Segmenter {
    /// `rate` is the sound's sample rate. The sound must be one channel.
    pub fn new(rate: u32) -> Self {
        Self {
            frame: (rate as usize * FRAME_MS / 1000).max(1),
            partial: Vec::new(),
            noise: 0.0,
            warmup: WARMUP_FRAMES,
            loud_run: 0,
            before: VecDeque::new(),
            request: None,
        }
    }

    /// Takes the next sound and gives back each request that ended in it.
    pub fn push(&mut self, sound: &[f32]) -> Vec<Vec<f32>> {
        let mut done = Vec::new();
        self.partial.extend_from_slice(sound);
        let whole = self.partial.len() / self.frame * self.frame;
        let frames: Vec<f32> = self.partial.drain(..whole).collect();
        for frame in frames.chunks(self.frame) {
            done.extend(self.frame_in(frame));
        }
        done
    }

    /// True while a request is being heard.
    pub fn hearing(&self) -> bool {
        self.request.is_some()
    }

    fn frame_in(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        let level = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        let loud = level > (self.noise * RATIO).max(MIN_LEVEL);
        // The noise drops at once to a quieter frame and rises slowly. Speech has gaps
        // between words, so it cannot raise it, but a fan that starts is learnt in seconds.
        let rise = if self.warmup > 0 { 0.3 } else { 0.01 };
        self.noise = match level < self.noise || self.noise == 0.0 {
            true => level,
            false => self.noise + (level - self.noise) * rise,
        };
        let frames_of = |ms: usize| ms / FRAME_MS;
        if self.warmup > 0 {
            self.warmup -= 1;
            return None;
        }
        let Some(req) = &mut self.request else {
            self.before.extend(frame);
            let keep = self.frame * frames_of(PREROLL_MS);
            while self.before.len() > keep {
                self.before.pop_front();
            }
            self.loud_run = if loud { self.loud_run + 1 } else { 0 };
            if self.loud_run >= START_FRAMES {
                self.request = Some(Request {
                    sound: self.before.drain(..).collect(),
                    speech_frames: START_FRAMES,
                    quiet_frames: 0,
                });
                self.loud_run = 0;
            }
            return None;
        };
        req.sound.extend_from_slice(frame);
        match loud {
            true => (req.speech_frames, req.quiet_frames) = (req.speech_frames + 1, 0),
            false => req.quiet_frames += 1,
        }
        let paused = req.quiet_frames >= frames_of(END_MS);
        let too_long = req.sound.len() >= self.frame * frames_of(MAX_MS);
        if !paused && !too_long {
            return None;
        }
        let req = self.request.take()?;
        (req.speech_frames >= frames_of(MIN_SPEECH_MS)).then_some(req.sound)
    }
}
