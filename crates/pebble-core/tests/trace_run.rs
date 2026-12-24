use std::fs::OpenOptions;
use std::io::Write;

use chrono::{TimeZone, Utc};
use pebble_core::trace::{Event, InputKind, Limits, MAX_TEXT, Run, read};

fn t0() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 15, 8, 33, 22).unwrap()
}

#[test]
fn fake_run_writes_flat_readable_lines() {
    let root = tempfile::tempdir().unwrap();
    let mut run = Run::start(root.path(), &Limits::default(), t0()).unwrap();
    run.log(Event::InputReceived {
        kind: InputKind::Typed,
        text: "open YouTube for me".into(),
    })
    .unwrap();
    run.next_step();
    run.log(Event::ExecutionResult {
        command: "open url https://youtube.com".into(),
        ok: true,
        error: None,
    })
    .unwrap();
    let dir = run.finish("done").unwrap();

    assert!(dir.ends_with("2026-12-15T08-33-22Z"));
    let lines = read(&dir.join("trace.jsonl")).unwrap();
    let types: Vec<_> = lines.iter().map(|l| l["type"].as_str().unwrap()).collect();
    assert_eq!(
        types,
        [
            "run_started",
            "input_received",
            "execution_result",
            "run_finished"
        ]
    );
    assert_eq!(lines[1]["kind"], "typed");
    assert_eq!(lines[1]["run"], "2026-12-15T08-33-22Z");
    assert_eq!(lines[2]["step"], 1);
    assert!(lines[0]["ts"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn second_run_in_same_second_gets_suffix() {
    let root = tempfile::tempdir().unwrap();
    let a = Run::start(root.path(), &Limits::default(), t0()).unwrap();
    let b = Run::start(root.path(), &Limits::default(), t0()).unwrap();
    assert_eq!(a.id(), "2026-12-15T08-33-22Z");
    assert_eq!(b.id(), "2026-12-15T08-33-22Z-2");
}

#[test]
fn long_text_is_cut_with_marker() {
    let root = tempfile::tempdir().unwrap();
    let mut run = Run::start(root.path(), &Limits::default(), t0()).unwrap();
    run.log(Event::Transcript {
        text: "é".repeat(MAX_TEXT),
    })
    .unwrap();
    let dir = run.finish("done").unwrap();

    let lines = read(&dir.join("trace.jsonl")).unwrap();
    let text = lines[1]["text"].as_str().unwrap();
    assert!(text.ends_with(&format!("…[cut {} bytes]", MAX_TEXT)));
    assert!(text.len() < MAX_TEXT + 32);
}

#[test]
fn run_over_its_cap_drops_events_and_says_so_once() {
    let root = tempfile::tempdir().unwrap();
    let limits = Limits {
        run_bytes: 2_000,
        ..Limits::default()
    };
    let mut run = Run::start(root.path(), &limits, t0()).unwrap();
    for _ in 0..50 {
        run.log(Event::Transcript {
            text: "x".repeat(100),
        })
        .unwrap();
    }
    let dir = run.finish("done").unwrap();

    let lines = read(&dir.join("trace.jsonl")).unwrap();
    let capped = lines
        .iter()
        .filter(|l| l["type"] == "limit_reached")
        .count();
    assert_eq!(capped, 1);
    assert_eq!(lines.last().unwrap()["type"], "run_finished");
    assert!(lines.len() < 25);
}

#[test]
fn crashed_run_with_half_line_is_still_readable() {
    let root = tempfile::tempdir().unwrap();
    let mut run = Run::start(root.path(), &Limits::default(), t0()).unwrap();
    run.log(Event::Transcript {
        text: "hello".into(),
    })
    .unwrap();
    let path = run.dir().join("trace.jsonl");
    drop(run);
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(br#"{"ts":"2026-12-15T08:33:23.000Z","run":"#)
        .unwrap();

    let lines = read(&path).unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1]["text"], "hello");
}

#[test]
fn a_watcher_sees_each_event_as_it_is_logged() {
    use std::sync::{Arc, Mutex};
    let root = tempfile::tempdir().unwrap();
    let mut run = Run::start(root.path(), &Limits::default(), t0()).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let copy = seen.clone();
    run.watch(move |e| copy.lock().unwrap().push(e.clone()));
    run.log(Event::BatchCut { dropped: 2 }).unwrap();
    run.finish("done").unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0], Event::BatchCut { dropped: 2 });
    assert!(matches!(seen[1], Event::RunFinished { .. }));
}
