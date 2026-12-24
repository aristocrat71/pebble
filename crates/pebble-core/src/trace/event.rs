use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    Typed,
    Voice,
}

/// One trace event. Serialized flat beside `ts`, `run`, `step` and `type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    RunStarted,
    InputReceived {
        kind: InputKind,
        text: String,
    },
    AudioLength {
        ms: u64,
    },
    Transcript {
        text: String,
    },
    ModelRequest {
        model: String,
        body: Value,
    },
    ModelReply {
        text: String,
        prompt_tokens: Option<u64>,
        reply_tokens: Option<u64>,
        ms: u64,
    },
    ModelError {
        error: String,
    },
    ParsedCommand {
        line: String,
        command: Value,
    },
    ParseError {
        line: String,
        reason: String,
    },
    BatchCut {
        dropped: usize,
    },
    DryRun {
        command: String,
        would: String,
    },
    GateVerdict {
        command: String,
        verdict: String,
        reason: String,
    },
    LiveRefused {
        reason: String,
    },
    Paused {
        reason: String,
    },
    UserAnswer {
        question: String,
        answer: String,
    },
    ExecutionResult {
        command: String,
        ok: bool,
        error: Option<String>,
    },
    FrameSaved {
        file: String,
        bytes: u64,
        quality: u8,
    },
    FrameSkipped {
        reason: String,
    },
    /// The request matched known phrases, so it runs without the model.
    Matched {
        /// What will run, one description per command.
        commands: Vec<String>,
        ms: u64,
    },
    /// No known phrase matched this part of the request.
    NotUnderstood {
        part: String,
    },
    LimitReached {
        limit: String,
    },
    /// What the model was shown besides the image, so a turn can be replayed or labeled.
    /// Only the listed elements: `#N` is `elements[N - 1]`.
    Observation {
        app: String,
        screen_w: f64,
        screen_h: f64,
        elements: Vec<crate::observe::Element>,
        /// The front app's menu shortcuts. Missing in traces from before they were read.
        #[serde(default)]
        shortcuts: Vec<crate::observe::Shortcut>,
    },
    /// Physical memory once per turn, read after the model answered.
    Memory {
        pebble_mb: u64,
        model_server_mb: u64,
    },
    RunFinished {
        outcome: String,
    },
}
