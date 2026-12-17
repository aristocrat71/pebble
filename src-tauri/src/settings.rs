use std::fs;
use std::path::{Path, PathBuf};

use pebble_model::ModelConfig;
use serde::{Deserialize, Serialize};

/// `~/Library/Application Support/Pebble/settings.json`. Missing fields take defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub model: ModelConfig,
    /// If set, steps that open or switch to something go to this model, such as Holo3.1.
    pub open_model: Option<ModelConfig>,
    /// The Parakeet GGUF file. `scripts/fetch-speech-model.sh` puts it here.
    pub speech_model: PathBuf,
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

impl Default for Settings {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_default();
        let models = Path::new(&home).join("Library/Application Support/Pebble/models");
        Self {
            model: ModelConfig::default(),
            open_model: None,
            speech_model: models.join("parakeet-tdt-0.6b-v2-Q8_0.gguf"),
            live: false,
        }
    }
}
