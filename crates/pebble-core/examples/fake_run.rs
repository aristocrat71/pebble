//! Writes one fake run into the folder given as the first argument and prints its trace.

use std::path::PathBuf;

use chrono::Utc;
use pebble_core::trace::{Event, InputKind, Limits, Run, prune};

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
    run.log(Event::Matched {
        commands: vec!["open https://youtube.com".into()],
        ms: 3,
    })?;
    run.save_frame(|q| vec![0xFF; 1000 + q as usize])?;
    let dir = run.finish("done")?;
    prune(&root, &limits, Utc::now())?;
    print!("{}", std::fs::read_to_string(dir.join("trace.jsonl"))?);
    Ok(())
}
