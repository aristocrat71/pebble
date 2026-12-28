use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// `~/Library/Application Support/Pebble/settings.json`. Missing fields take defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The Parakeet GGUF file. `scripts/fetch-speech-model.sh` puts it here.
    pub speech_model: PathBuf,
    /// Your own names after open, switch to or go to: `{"music": "youtube music"}`.
    pub aliases: BTreeMap<String, String>,
    pub avatar_gradient: Gradient,
    /// The input to listen on, by its name in System Settings. None means the default input.
    pub microphone: Option<String>,
}

/// The three paint colours of the avatar stone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gradient {
    #[default]
    Ocean,
    Lime,
    Candy,
}

impl Gradient {
    pub const ALL: [Gradient; 3] = [Gradient::Ocean, Gradient::Lime, Gradient::Candy];

    pub fn name(self) -> &'static str {
        match self {
            Gradient::Ocean => "ocean",
            Gradient::Lime => "lime",
            Gradient::Candy => "candy",
        }
    }
}

/// Writes one field into the file and keeps every other field as the user wrote it.
pub fn save_field(path: &Path, key: &str, value: serde_json::Value) -> Result<(), String> {
    let text = fs::read_to_string(path).unwrap_or_else(|_| "{}".into());
    let mut all: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let fields = all
        .as_object_mut()
        .ok_or("settings file is not an object")?;
    fields.insert(key.into(), value);
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    fs::write(path, text + "\n").map_err(|e| e.to_string())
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
            speech_model: models.join("parakeet-tdt-0.6b-v2-Q8_0.gguf"),
            aliases: BTreeMap::new(),
            avatar_gradient: Gradient::default(),
            microphone: None,
        }
    }
}
