//! Firefox's open tabs with their addresses, from the session file it rewrites about
//! every 15 s. Accessibility gives titles only, and many titles lack the site's name.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

/// The file starts with this, then the decompressed size, then one LZ4 block.
const MAGIC: &[u8] = b"mozLz40\0";

/// Title and address of each open tab, in window order. Empty if the file is missing.
pub fn session_tabs() -> Vec<(String, String)> {
    newest_session()
        .and_then(|path| fs::read(path).ok())
        .and_then(|data| decode(&data))
        .map(|session| tabs(&session))
        .unwrap_or_default()
}

/// The profile used most recently has the newest session file.
fn newest_session() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let profiles = PathBuf::from(home).join("Library/Application Support/Firefox/Profiles");
    fs::read_dir(profiles)
        .ok()?
        .flatten()
        .map(|p| p.path().join("sessionstore-backups/recovery.jsonlz4"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f)))
        .max()
        .map(|(_, f)| f)
}

fn decode(data: &[u8]) -> Option<Value> {
    let rest = data.strip_prefix(MAGIC)?;
    let size = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
    let json = lz4_flex::block::decompress(rest.get(4..)?, size).ok()?;
    serde_json::from_slice(&json).ok()
}

/// Each tab's shown page is `entries[index - 1]`: entries hold its back history too.
pub fn tabs(session: &Value) -> Vec<(String, String)> {
    let windows = session["windows"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for tab in windows
        .iter()
        .flat_map(|w| w["tabs"].as_array().into_iter().flatten())
    {
        let entries = tab["entries"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let index = tab["index"].as_u64().unwrap_or(entries.len() as u64) as usize;
        if let Some(shown) = entries.get(index.saturating_sub(1)) {
            let text = |k: &str| shown[k].as_str().unwrap_or_default().to_string();
            out.push((text("title"), text("url")));
        }
    }
    out
}
