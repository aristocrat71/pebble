use std::time::Duration;

use pebble_speech::{SPEECH_RATE, Take};

#[test]
fn stereo_is_mixed_to_mono() {
    let mut take = Take::new(16_000, 2);
    take.push([1.0, 0.0, 0.5, 0.5]);
    assert_eq!(take.samples(), [0.5, 0.5]);
}

#[test]
fn a_long_recording_stops_at_the_limit() {
    let mut take = Take::new(1_000, 1);
    take.push(std::iter::repeat_n(0.1, 1_000 * 120));
    assert_eq!(take.duration(), Duration::from_secs(60));
}

#[test]
fn recording_is_resampled_to_16_khz_at_the_same_level() {
    let mut take = Take::new(48_000, 1);
    take.push(std::iter::repeat_n(0.25, 48_000));
    let out = take.samples();
    assert_eq!(out.len(), SPEECH_RATE as usize);
    let middle = &out[1_000..15_000];
    assert!(middle.iter().all(|s| (s - 0.25).abs() < 1e-3));
}

#[test]
fn silence_is_noticed() {
    let mut take = Take::new(16_000, 1);
    take.push([0.0, 0.00001, -0.00001]);
    assert!(take.is_silent());
    take.push([0.2]);
    assert!(!take.is_silent());
}
