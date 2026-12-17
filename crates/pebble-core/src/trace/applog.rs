use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};

use super::Limits;

/// `pebble.log`: startup, permission and crash messages, outside any run.
/// Rotates to `pebble.log.1`, `pebble.log.2`, ... and keeps `log_files` files in all.
pub struct AppLog {
    path: PathBuf,
    max_bytes: u64,
    files: usize,
}

impl AppLog {
    pub fn new(path: &Path, limits: &Limits) -> Self {
        Self {
            path: path.to_path_buf(),
            max_bytes: limits.log_bytes,
            files: limits.log_files,
        }
    }

    pub fn write(&self, level: &str, msg: &str) -> io::Result<()> {
        let ts = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let line = format!("{ts} {level} {msg}\n");
        let size = fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        if size > 0 && size + line.len() as u64 > self.max_bytes {
            self.rotate()?;
        }
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(line.as_bytes())
    }

    fn rotate(&self) -> io::Result<()> {
        if self.files <= 1 {
            return fs::remove_file(&self.path);
        }
        for i in (1..self.files).rev() {
            let from = self.numbered(i - 1);
            if from.exists() {
                fs::rename(&from, self.numbered(i))?;
            }
        }
        Ok(())
    }

    fn numbered(&self, i: usize) -> PathBuf {
        if i == 0 {
            return self.path.clone();
        }
        let mut name = self.path.clone().into_os_string();
        name.push(format!(".{i}"));
        name.into()
    }
}
