use pebble_core::command::Dialect;
use serde::{Deserialize, Serialize};
use url::{Host, Url};

use crate::ModelError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelConfig {
    /// Base URL of the server's chat-completions API, such as Ollama's `/v1`.
    pub base_url: String,
    pub model: String,
    pub timeout_secs: u64,
    /// Off sends `reasoning_effort: "none"`, which Ollama honors. Off is about 5x faster.
    pub thinking: bool,
    /// The prompt and reply format: `pebble`, `mage` for Mage-VL-Cowork, or `tools` for
    /// models trained on function calling, such as Holo3.1.
    pub dialect: Dialect,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:11434/v1".into(),
            // The llama.cpp build: Ollama 0.40's MLX build gains about 50 MB per request.
            model: "qwen3.5:4b-q4_K_M".into(),
            timeout_secs: 120,
            thinking: false,
            dialect: Dialect::Pebble,
        }
    }
}

/// Accepts only plain HTTP to this machine: localhost or a loopback address.
pub fn check_local(url: &str) -> Result<Url, ModelError> {
    let refuse = || ModelError::NotLocal(url.to_string());
    let parsed = Url::parse(url).map_err(|_| refuse())?;
    if parsed.scheme() != "http" || !parsed.username().is_empty() {
        return Err(refuse());
    }
    let local = match parsed.host() {
        Some(Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };
    if local { Ok(parsed) } else { Err(refuse()) }
}

#[cfg(test)]
mod tests {
    use super::check_local;

    #[test]
    fn local_addresses_pass() {
        for url in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:1234/v1",
            "http://[::1]:8080",
            "http://127.5.0.1",
        ] {
            assert!(check_local(url).is_ok(), "{url}");
        }
    }

    #[test]
    fn other_addresses_are_refused() {
        for url in [
            "http://api.openai.com/v1",
            "https://localhost:11434/v1",
            "http://192.168.1.5:11434",
            "http://localhost.example.com",
            "http://user@localhost:11434",
            "http://0.0.0.0:11434",
            "not a url",
        ] {
            assert!(check_local(url).is_err(), "{url}");
        }
    }
}
