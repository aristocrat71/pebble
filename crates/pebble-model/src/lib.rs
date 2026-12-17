//! Client for a local model server that speaks the chat-completions request format.
//! It refuses any server that is not on this machine.

mod client;
mod config;

pub use client::{Message, ModelClient, Reply, parse_reply, without_images};
pub use config::{ModelConfig, check_local};

#[derive(Debug, Clone, PartialEq)]
pub enum ModelError {
    NotLocal(String),
    ServerDown(String),
    Timeout,
    Http(u16, String),
    BadReply(String),
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::NotLocal(url) => write!(f, "refused: {url} is not on this machine"),
            Self::ServerDown(e) => write!(f, "the model server is not running: {e}"),
            Self::Timeout => write!(f, "the model server did not answer in time"),
            Self::Http(code, body) => write!(f, "the model server answered {code}: {body}"),
            Self::BadReply(e) => write!(f, "the model reply could not be read: {e}"),
        }
    }
}

impl std::error::Error for ModelError {}
