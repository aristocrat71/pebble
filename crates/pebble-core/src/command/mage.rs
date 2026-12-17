//! Mage-VL-Cowork's own format: Mage is trained on its prompt and replies with
//! `<tool_call>` JSON, which is turned here into Pebble commands.

use serde_json::Value;

use super::{Parsed, parse_line};

/// Mage's system prompt from its model card, with the `bash` tool taken out:
/// Pebble never runs shell commands.
pub const MAGE_SYSTEM_PROMPT: &str = include_str!("mage_prompt.txt");

/// A full-screen scroll (999) in Pebble's scroll lines.
const SCREEN_LINES: f64 = 25.0;

/// The user turn: Mage's card starts it with "Task:".
pub fn mage_turn(request: &str, history: &str) -> String {
    format!(
        "Task: {request}\n\nSteps so far (ok means the command ran, not that it worked):\n{history}"
    )
}

pub fn parse_mage(reply: &str) -> Parsed {
    each_call(reply, to_line)
}

/// Reads every `<tool_call>` JSON block in the reply. `to_line` turns one into a Pebble line.
pub(super) fn each_call(reply: &str, to_line: fn(&Value) -> Result<String, String>) -> Parsed {
    let mut out = Parsed::default();
    for call in reply.split("<tool_call>").skip(1) {
        let json = call.split("</tool_call>").next().unwrap_or_default().trim();
        let line = match serde_json::from_str::<Value>(json) {
            Ok(v) => to_line(&v),
            Err(_) => Err("the tool call is not valid JSON".into()),
        };
        let result = line.and_then(|l| match parse_line(&l) {
            Some(Ok(cmd)) => Ok((l, cmd)),
            Some(Err(e)) => Err(e),
            None => Err("not a command".into()),
        });
        match result {
            Ok(_) if out.commands.len() >= super::MAX_BATCH => out.dropped += 1,
            Ok(pair) => out.commands.push(pair),
            Err(reason) => out.errors.push((json.chars().take(200).collect(), reason)),
        }
    }
    out
}

fn to_line(call: &Value) -> Result<String, String> {
    let args = &call["arguments"];
    match call["name"].as_str() {
        Some("computer_use") => {}
        Some("bash") => return Err("Pebble does not run shell commands".into()),
        other => return Err(format!("unknown tool {other:?}")),
    }
    let point = |key: &str| -> Result<String, String> {
        match args[key].as_array().map(|a| (a.first(), a.get(1))) {
            Some((Some(x), Some(y))) => Ok(format!("{} {}", num(x)?, num(y)?)),
            _ => Err(format!("{key} needs [x, y]")),
        }
    };
    match args["action"].as_str().unwrap_or_default() {
        "click" if matches!(args["button"].as_str(), None | Some("left")) => {
            Ok(format!("click {}", point("coordinate")?))
        }
        "drag" => Ok(format!("drag {} {}", point("start")?, point("end")?)),
        "type" => Ok(format!("type {}", args["text"])),
        "keypress" => {
            let keys: Vec<&str> = match args["keys"].as_array() {
                Some(k) => k.iter().filter_map(Value::as_str).collect(),
                None => args["keys"].as_str().into_iter().collect(),
            };
            Ok(format!("press {}", keys.join("+")))
        }
        "scroll" => {
            let (dx, dy) = (args["scroll_x"].as_f64(), args["scroll_y"].as_f64());
            let (dir, v) = match (dx.unwrap_or(0.0), dy.unwrap_or(0.0)) {
                (_, y) if y < 0.0 => ("down", y),
                (_, y) if y > 0.0 => ("up", y),
                (x, _) if x < 0.0 => ("left", x),
                (x, _) => ("right", x),
            };
            let lines = (v.abs() / 999.0 * SCREEN_LINES).round().clamp(1.0, 50.0);
            Ok(format!("scroll {dir} {lines}"))
        }
        "wait" => {
            let ms = (args["time"].as_f64().unwrap_or(1.0) * 1000.0).clamp(0.0, 10_000.0);
            Ok(format!("wait {}", ms as u32))
        }
        "terminate" => Ok("done".into()),
        other => Err(format!("Pebble cannot do {other:?} yet")),
    }
}

fn num(v: &Value) -> Result<u32, String> {
    v.as_f64()
        .filter(|n| (0.0..=1000.0).contains(n))
        .map(|n| n.round() as u32)
        .ok_or_else(|| format!("{v} is not a position from 0 to 999"))
}

/// Which format the model speaks: Pebble's command lines, or a model's own trained format.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dialect {
    #[default]
    Pebble,
    Mage,
    /// Pebble's commands declared as tools, for models trained on function calling.
    Tools,
}

impl Dialect {
    pub fn system_prompt(self) -> &'static str {
        match self {
            Dialect::Pebble => super::SYSTEM_PROMPT,
            Dialect::Mage => MAGE_SYSTEM_PROMPT,
            Dialect::Tools => super::tools::TOOLS_SYSTEM_PROMPT,
        }
    }

    /// Mage clicks by position, so it gets no element list.
    pub fn turn(self, request: &str, history: &str, listing: &str) -> String {
        match self {
            Dialect::Pebble => crate::agent::turn_prompt(request, history, listing),
            Dialect::Mage => mage_turn(request, history),
            Dialect::Tools => crate::agent::tools_turn(request, history, listing),
        }
    }

    pub fn parse(self, reply: &str) -> Parsed {
        match self {
            Dialect::Pebble => super::parse(reply),
            Dialect::Mage => parse_mage(reply),
            Dialect::Tools => super::tools::parse_tools(reply),
        }
    }

    /// Models trained on their own format expect the screenshot before the text.
    pub fn image_first(self) -> bool {
        self != Dialect::Pebble
    }

    /// The `tools` field of the request, for the dialects that declare tools.
    pub fn tools(self) -> Option<serde_json::Value> {
        (self == Dialect::Tools).then(super::tools::tool_list)
    }
}
