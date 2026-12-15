use std::fs;

use pebble_core::trace::{AppLog, Limits};

#[test]
fn log_rotates_and_keeps_three_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pebble.log");
    let limits = Limits {
        log_bytes: 200,
        ..Limits::default()
    };
    let log = AppLog::new(&path, &limits);
    for i in 0..40 {
        log.write("INFO", &format!("message {i:02}")).unwrap();
    }

    let mut names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["pebble.log", "pebble.log.1", "pebble.log.2"]);
    for name in &names {
        assert!(fs::metadata(dir.path().join(name)).unwrap().len() <= 200);
    }
    let newest = fs::read_to_string(&path).unwrap();
    assert!(newest.trim_end().ends_with("INFO message 39"));
    let older = fs::read_to_string(dir.path().join("pebble.log.1")).unwrap();
    assert!(!older.contains("message 39"));
}
