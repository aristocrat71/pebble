use std::fs;
use std::path::Path;

use pebble_model::ModelConfig;
use serde::{Deserialize, Serialize};

/// `~/Library/Application Support/Pebble/settings.json`. Missing fields take defaults.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub model: ModelConfig,
    /// Off by default: commands are only described. On: Pebble clicks and types for real.
    pub live: bool,
}

impl Settings {
    /// Reads the file, or writes one with the defaults so it is easy to find and edit.
    pub fn load(path: &Path) -> Result<Settings, String> {
        match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(_) => {
                let settings = Settings::default();
                let text = serde_json::to_string_pretty(&settings).expect("settings serialize");
                let _ = path.parent().map(fs::create_dir_all);
                let _ = fs::write(path, text);
                Ok(settings)
            }
        }
    }
}
