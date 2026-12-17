//! Transcribes a 16-bit mono WAV file with Parakeet and prints the text and the time.
//! Usage: cargo run -p pebble-speech --example transcribe -- <file.wav> [model.gguf]

use std::time::Instant;

use pebble_speech::{Engine, Take};

fn main() {
    let wav = std::env::args()
        .nth(1)
        .expect("usage: transcribe <file.wav> [model.gguf]");
    let model = std::env::args().nth(2).unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap();
        format!("{home}/Library/Application Support/Pebble/models/parakeet-tdt-0.6b-v2-Q8_0.gguf")
    });
    let bytes = std::fs::read(&wav).expect("read wav");
    let rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
    let data = bytes
        .windows(4)
        .position(|w| w == b"data")
        .expect("data chunk")
        + 8;
    let mut take = Take::new(rate, 1);
    take.push(
        bytes[data..]
            .chunks_exact(2)
            .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0),
    );

    let mut engine = Engine::new(&model);
    let start = Instant::now();
    engine.load().expect("load model");
    let loaded = start.elapsed();
    let start = Instant::now();
    let text = engine.transcribe(&take.samples()).expect("transcribe");
    println!("{text}");
    println!(
        "[{:.1} s of audio, load {} ms, transcribe {} ms]",
        take.duration().as_secs_f64(),
        loaded.as_millis(),
        start.elapsed().as_millis()
    );
}
