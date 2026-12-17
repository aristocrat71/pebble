use std::fs;
use std::io;

use super::{Event, Run};

/// JPEG qualities to try, best first, until a frame fits its limit.
const QUALITIES: [u8; 5] = [80, 65, 50, 35, 20];

impl Run {
    /// Saves the step's screenshot. `encode` turns a JPEG quality into bytes, so the
    /// core needs no image code. Returns the file name, or None if the frame was skipped.
    pub fn save_frame(
        &mut self,
        mut encode: impl FnMut(u8) -> Vec<u8>,
    ) -> io::Result<Option<String>> {
        let fit = QUALITIES
            .iter()
            .map(|&q| (q, encode(q)))
            .find(|(_, jpeg)| jpeg.len() as u64 <= self.frame_bytes);
        let Some((quality, jpeg)) = fit else {
            self.log(Event::FrameSkipped {
                reason: "frame_bytes".into(),
            })?;
            return Ok(None);
        };
        let bytes = jpeg.len() as u64;
        if !self.has_room(bytes) {
            self.log(Event::FrameSkipped {
                reason: "run_bytes".into(),
            })?;
            return Ok(None);
        }
        let file = format!("frames/step-{:03}.jpg", self.step());
        fs::create_dir_all(self.dir().join("frames"))?;
        fs::write(self.dir().join(&file), jpeg)?;
        self.bytes += bytes;
        self.log(Event::FrameSaved {
            file: file.clone(),
            bytes,
            quality,
        })?;
        Ok(Some(file))
    }
}
