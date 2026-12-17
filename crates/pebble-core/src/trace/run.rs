use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{Map, Value, json};

use super::{Event, Limits};

/// Longest string kept in a trace line. Longer strings are cut with a marker.
pub const MAX_TEXT: usize = 64 * 1024;

pub struct Run {
    id: String,
    dir: PathBuf,
    trace: File,
    step: u32,
    pub(super) bytes: u64,
    pub(super) frame_bytes: u64,
    run_bytes: u64,
    capped: bool,
    watcher: Option<Box<dyn FnMut(&Event) + Send>>,
}

/// Folder name and run id for a run that starts at `t`.
pub fn run_id(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H-%M-%SZ").to_string()
}

impl Run {
    pub fn start(root: &Path, limits: &Limits, now: DateTime<Utc>) -> io::Result<Run> {
        fs::create_dir_all(root)?;
        let base = run_id(now);
        for n in 1..=100 {
            let id = if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            let dir = root.join(&id);
            match fs::create_dir(&dir) {
                Ok(()) => {
                    let trace = OpenOptions::new()
                        .create_new(true)
                        .append(true)
                        .open(dir.join("trace.jsonl"))?;
                    let mut run = Run {
                        id,
                        dir,
                        trace,
                        step: 0,
                        bytes: 0,
                        frame_bytes: limits.frame_bytes,
                        run_bytes: limits.run_bytes,
                        capped: false,
                        watcher: None,
                    };
                    run.log(Event::RunStarted)?;
                    return Ok(run);
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            ErrorKind::AlreadyExists,
            "too many runs in one second",
        ))
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn step(&self) -> u32 {
        self.step
    }

    pub fn next_step(&mut self) -> u32 {
        self.step += 1;
        self.step
    }

    /// Bytes this run has written so far, trace and frames together.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub(super) fn has_room(&self, n: u64) -> bool {
        self.bytes + n <= self.run_bytes
    }

    /// Shows every event that is logged from now on to `watcher`, such as a debug view.
    pub fn watch(&mut self, watcher: impl FnMut(&Event) + Send + 'static) {
        self.watcher = Some(Box::new(watcher));
    }

    /// Writes one line straight to the file, so a crash loses at most that line.
    pub fn log(&mut self, event: Event) -> io::Result<()> {
        if let Some(watcher) = &mut self.watcher {
            watcher(&event);
        }
        let small = matches!(
            event,
            Event::LimitReached { .. } | Event::FrameSkipped { .. } | Event::RunFinished { .. }
        );
        let line = self.line(event);
        if !small && !self.has_room(line.len() as u64) {
            if !self.capped {
                self.capped = true;
                self.log(Event::LimitReached {
                    limit: "run_bytes".into(),
                })?;
            }
            return Ok(());
        }
        self.trace.write_all(line.as_bytes())?;
        self.bytes += line.len() as u64;
        Ok(())
    }

    pub fn finish(mut self, outcome: &str) -> io::Result<PathBuf> {
        self.log(Event::RunFinished {
            outcome: outcome.into(),
        })?;
        Ok(self.dir)
    }

    fn line(&self, event: Event) -> String {
        let mut obj = Map::new();
        obj.insert(
            "ts".into(),
            json!(Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)),
        );
        obj.insert("run".into(), json!(self.id));
        obj.insert("step".into(), json!(self.step));
        if let Value::Object(fields) = serde_json::to_value(event).expect("events serialize") {
            obj.extend(fields);
        }
        let mut value = Value::Object(obj);
        cut_long(&mut value);
        format!("{value}\n")
    }
}

fn cut_long(v: &mut Value) {
    match v {
        Value::String(s) if s.len() > MAX_TEXT => {
            let mut end = MAX_TEXT;
            while !s.is_char_boundary(end) {
                end -= 1;
            }
            let cut = s.len() - end;
            s.truncate(end);
            s.push_str(&format!("…[cut {cut} bytes]"));
        }
        Value::Array(items) => items.iter_mut().for_each(cut_long),
        Value::Object(map) => map.values_mut().for_each(cut_long),
        _ => {}
    }
}

/// Reads a trace and skips lines that do not parse, such as a line cut short by a crash.
pub fn read(path: &Path) -> io::Result<Vec<Value>> {
    let bytes = fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect())
}
