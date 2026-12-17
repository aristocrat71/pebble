use std::process::Command;

use objc2_core_graphics::CGPreflightScreenCaptureAccess;

use crate::{Screen, Shot};

pub struct MacScreen;

impl Screen for MacScreen {
    fn capture(&self) -> Result<Shot, String> {
        if !CGPreflightScreenCaptureAccess() {
            return Err("Screen Recording permission is missing".into());
        }
        // screencapture writes only to a file. The file lives for milliseconds, then goes.
        let path = std::env::temp_dir().join(format!("pebble-shot-{}.png", std::process::id()));
        let status = Command::new("/usr/sbin/screencapture")
            .args(["-x", "-m", "-t", "png"])
            .arg(&path)
            .status()
            .map_err(|e| e.to_string())?;
        let read = image::open(&path);
        let _ = std::fs::remove_file(&path);
        if !status.success() {
            return Err(format!("screencapture failed: {status}"));
        }
        Ok(Shot::from_image(read.map_err(|e| e.to_string())?))
    }
}
