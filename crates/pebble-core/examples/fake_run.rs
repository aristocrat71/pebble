//! Writes one fake run into the folder given as the first argument and prints its trace.

use std::path::PathBuf;

use chrono::Utc;
use pebble_core::trace::{Event, InputKind, Limits, Run, prune};
use serde_json::json;

fn main() -> std::io::Result<()> {
    let root: PathBuf = std::env::args()
        .nth(1)
        .expect("usage: fake_run <runs folder>")
        .into();
    let limits = Limits::default();
    let mut run = Run::start(&root, &limits, Utc::now())?;
    run.log(Event::InputReceived {
        kind: InputKind::Typed,
        text: "open YouTube for me".into(),
    })?;
    run.next_step();
    run.log(Event::ModelRequest {
        model: "placeholder".into(),
        body: json!({"messages": []}),
    })?;
    run.log(Event::ModelReply {
        text: "open url https://youtube.com\ndone".into(),
        prompt_tokens: Some(120),
        reply_tokens: Some(9),
        ms: 640,
    })?;
    run.save_frame(|q| vec![0xFF; 1000 + q as usize])?;
    let dir = run.finish("done")?;
    prune(&root, &limits, Utc::now())?;
    print!("{}", std::fs::read_to_string(dir.join("trace.jsonl"))?);
    Ok(())
}
