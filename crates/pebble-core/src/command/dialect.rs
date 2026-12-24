use super::Parsed;

/// Which format the model speaks: Pebble's command lines, or Pebble's commands as tools.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dialect {
    #[default]
    Pebble,
    /// Pebble's commands declared as tools, for models trained on function calling.
    Tools,
}

impl Dialect {
    pub fn system_prompt(self) -> &'static str {
        match self {
            Dialect::Pebble => super::SYSTEM_PROMPT,
            Dialect::Tools => super::tools::TOOLS_SYSTEM_PROMPT,
        }
    }

    pub fn turn(self, request: &str, history: &str, listing: &str) -> String {
        match self {
            Dialect::Pebble => crate::agent::turn_prompt(request, history, listing),
            Dialect::Tools => crate::agent::tools_turn(request, history, listing),
        }
    }

    pub fn parse(self, reply: &str) -> Parsed {
        match self {
            Dialect::Pebble => super::parse(reply),
            Dialect::Tools => super::tools::parse_tools(reply),
        }
    }

    /// Holo3.1 answers in prose, not tool calls, when the text comes before the screenshot.
    pub fn image_first(self) -> bool {
        self == Dialect::Tools
    }

    /// The `tools` field of the request, for the dialects that declare tools.
    pub fn tools(self) -> Option<serde_json::Value> {
        (self == Dialect::Tools).then(super::tools::tool_list)
    }
}
