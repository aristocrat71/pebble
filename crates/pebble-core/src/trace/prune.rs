use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDateTime, Utc};

use super::Limits;

struct RunDir {
    start: DateTime<Utc>,
    suffix: u32,
    path: PathBuf,
    bytes: u64,
}

/// Deletes the oldest runs until age, count and total size are all within limits.
/// Folders whose names are not run ids are left alone. Returns the deleted run ids.
pub fn prune(root: &Path, limits: &Limits, now: DateTime<Utc>) -> io::Result<Vec<String>> {
    let mut runs = match fs::read_dir(root) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| run_dir(e.path()))
            .collect::<Vec<_>>(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    runs.sort_by_key(|r| (r.start, r.suffix));

    let oldest_kept = now - limits.max_age;
    let mut total: u64 = runs.iter().map(|r| r.bytes).sum();
    let mut deleted = vec![];
    while let Some(oldest) = runs.first() {
        let too_old = oldest.start < oldest_kept;
        if !too_old && runs.len() <= limits.max_runs && total <= limits.total_bytes {
            break;
        }
        let run = runs.remove(0);
        fs::remove_dir_all(&run.path)?;
        total -= run.bytes;
        deleted.push(run.path.file_name().unwrap().to_string_lossy().into_owned());
    }
    Ok(deleted)
}

fn run_dir(path: PathBuf) -> Option<RunDir> {
    let name = path.file_name()?.to_str()?;
    let (stamp, rest) = name.split_at_checked(20)?;
    let start = NaiveDateTime::parse_from_str(stamp, "%Y-%m-%dT%H-%M-%SZ")
        .ok()?
        .and_utc();
    let suffix = match rest {
        "" => 1,
        _ => rest.strip_prefix('-')?.parse().ok()?,
    };
    let bytes = dir_bytes(&path);
    Some(RunDir {
        start,
        suffix,
        path,
        bytes,
    })
}

fn dir_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_bytes(&e.path()),
            _ => e.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .sum()
}
