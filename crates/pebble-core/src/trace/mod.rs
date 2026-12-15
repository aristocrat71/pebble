//! Per-run agent traces under one root folder, with size limits.

mod applog;
mod event;
mod frames;
mod prune;
mod run;

pub use applog::AppLog;
pub use event::{Event, InputKind};
pub use prune::prune;
pub use run::{MAX_TEXT, Run, read, run_id};

const KB: u64 = 1024;
const MB: u64 = 1024 * KB;

#[derive(Debug, Clone)]
pub struct Limits {
    pub frame_bytes: u64,
    pub run_bytes: u64,
    pub total_bytes: u64,
    pub max_runs: usize,
    pub max_age: chrono::Duration,
    pub log_bytes: u64,
    pub log_files: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            frame_bytes: 200 * KB,
            run_bytes: 25 * MB,
            total_bytes: 500 * MB,
            max_runs: 100,
            max_age: chrono::Duration::days(14),
            log_bytes: 5 * MB,
            log_files: 3,
        }
    }
}
