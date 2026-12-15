use std::fs::{self, File};
use std::path::Path;

use chrono::{DateTime, Duration, TimeZone, Utc};
use pebble_core::trace::{Limits, prune, run_id};

const MB: u64 = 1024 * 1024;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap()
}

/// Makes a run folder that started `mins_ago` minutes before `now()`.
/// The trace is a sparse file, so a large size costs no disk space.
fn fake_run(root: &Path, mins_ago: i64, bytes: u64) -> String {
    let id = run_id(now() - Duration::minutes(mins_ago));
    fs::create_dir_all(root.join(&id)).unwrap();
    File::create(root.join(&id).join("trace.jsonl"))
        .unwrap()
        .set_len(bytes)
        .unwrap();
    id
}

fn left(root: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn folder_past_500_mb_loses_oldest_runs_first() {
    let root = tempfile::tempdir().unwrap();
    let ids: Vec<_> = (0..6)
        .rev()
        .map(|i| fake_run(root.path(), i, 100 * MB))
        .collect();

    let deleted = prune(root.path(), &Limits::default(), now()).unwrap();
    assert_eq!(deleted, [ids[0].clone()]);
    assert_eq!(left(root.path()), ids[1..]);
}

#[test]
fn runs_past_the_count_limit_are_deleted_oldest_first() {
    let root = tempfile::tempdir().unwrap();
    let ids: Vec<_> = (0..5).rev().map(|i| fake_run(root.path(), i, 10)).collect();
    let limits = Limits {
        max_runs: 3,
        ..Limits::default()
    };

    let deleted = prune(root.path(), &limits, now()).unwrap();
    assert_eq!(deleted, ids[..2]);
    assert_eq!(left(root.path()), ids[2..]);
}

#[test]
fn runs_older_than_14_days_are_deleted() {
    let root = tempfile::tempdir().unwrap();
    let old = fake_run(root.path(), 15 * 24 * 60, 10);
    let fresh = fake_run(root.path(), 13 * 24 * 60, 10);

    assert_eq!(
        prune(root.path(), &Limits::default(), now()).unwrap(),
        [old]
    );
    assert_eq!(left(root.path()), [fresh]);
}

#[test]
fn suffixed_runs_sort_by_number_and_other_folders_stay() {
    let root = tempfile::tempdir().unwrap();
    let base = fake_run(root.path(), 1, 10);
    for n in [2, 10] {
        fs::create_dir(root.path().join(format!("{base}-{n}"))).unwrap();
    }
    fs::create_dir(root.path().join("notes")).unwrap();
    let limits = Limits {
        max_runs: 1,
        ..Limits::default()
    };

    let deleted = prune(root.path(), &limits, now()).unwrap();
    assert_eq!(deleted, [base.clone(), format!("{base}-2")]);
    assert_eq!(left(root.path()), [format!("{base}-10"), "notes".into()]);
}

#[test]
fn missing_root_is_not_an_error() {
    let root = tempfile::tempdir().unwrap();
    let gone = root.path().join("runs");
    assert!(prune(&gone, &Limits::default(), now()).unwrap().is_empty());
}
