//! The parts of the agent loop that need no OS: the history, each turn's prompt, and when to stop.

use crate::command::{Command, parse_line};
use crate::observe::Element;
use crate::trace::Event;

/// At most this many turns. A turn is one model call and the batch it returns.
pub const MAX_TURNS: u32 = 15;
/// This many turns in a row without a usable command end the run.
pub const MAX_EMPTY_TURNS: u32 = 2;
const MAX_LINE: usize = 160;

/// One short line for each command that ran, failed or could not be read.
#[derive(Debug, Default, Clone)]
pub struct History {
    lines: Vec<String>,
    /// The list the current turn's #N refer to. Later turns never see that list again.
    elements: Vec<Element>,
}

impl History {
    /// Sets the element list that this turn's commands use, to name what #N was.
    pub fn set_elements(&mut self, elements: Vec<Element>) {
        self.elements = elements;
    }

    /// `press #93` alone means nothing once the list is gone: add `(Button "Pause")`.
    fn named(&self, command: &str) -> String {
        let n = match parse_line(command) {
            Some(Ok(Command::PressElement { n } | Command::TypeElement { n, .. })) => n,
            _ => return command.to_string(),
        };
        match self.elements.get(n as usize - 1) {
            Some(e) => format!(
                "{command} ({} {:?})",
                e.role.trim_start_matches("AX"),
                e.label
            ),
            None => command.to_string(),
        }
    }

    /// Adds a line for the events the model must hear about. Ignores the rest.
    pub fn record(&mut self, turn: u32, event: &Event) {
        let line = match event {
            Event::ExecutionResult {
                command, ok: true, ..
            } => format!("{} -> ok", self.named(command)),
            Event::ExecutionResult { command, error, .. } => {
                format!(
                    "{} -> failed: {}",
                    self.named(command),
                    error.as_deref().unwrap_or("unknown error")
                )
            }
            Event::ParseError { line, reason } => format!("{line} -> not a command: {reason}"),
            Event::BatchCut { dropped } => {
                format!("the screen changed, so the next {dropped} commands did not run")
            }
            _ => return,
        };
        let mut line = format!("turn {turn}: {line}");
        if line.len() > MAX_LINE {
            let cut = (0..=MAX_LINE)
                .rev()
                .find(|&i| line.is_char_boundary(i))
                .unwrap_or(0);
            line.truncate(cut);
            line.push('…');
        }
        self.lines.push(line);
    }

    pub fn text(&self) -> String {
        match self.lines.is_empty() {
            true => "none yet".into(),
            false => self.lines.join("\n"),
        }
    }
}

/// Small models follow rules at the end of the message far better than in the system prompt.
const REMINDER: &str = "Reply with commands only. Mac apps open with open app NAME. Websites open with open url, never by typing in the address bar. Do not repeat a failed step. Write done alone if the request is complete.";

/// The user message of one turn. The screenshot goes with it as an image.
/// `history` is `History::text`, or the same text saved in a trace.
pub fn turn_prompt(request: &str, history: &str, listing: &str) -> String {
    format!(
        "Request: {request}\n\nSteps so far (ok means the command ran, not that it worked):\n{history}\n\n{listing}\n{REMINDER}"
    )
}

/// A separate yes/no question asked before each turn after commands ran. Small models
/// rarely choose done among commands, but judge "is it complete?" well. No element list: it hurt.
pub fn done_question(request: &str, history: &str) -> String {
    format!(
        "Request: {request}\n\nSteps so far:\n{history}\n\nLook at the screen. Is the request complete now? Answer yes or no."
    )
}

/// True only for a clear yes, so an odd reply keeps the run going.
pub fn says_yes(reply: &str) -> bool {
    let reply = reply.trim().to_lowercase();
    reply == "yes" || reply.starts_with("yes.") || reply.starts_with("yes,")
}

/// The user message for a model that answers with tool calls.
pub fn tools_turn(request: &str, history: &str, listing: &str) -> String {
    format!(
        "Request: {request}\n\nSteps so far (ok means the command ran, not that it worked):\n{history}\n\n{listing}\nCall tools for the next steps. Call done alone if the request is complete."
    )
}

/// Counts turns and decides when the loop must end.
#[derive(Debug, Default)]
pub struct Turns {
    taken: u32,
    empty: u32,
}

impl Turns {
    /// Starts the next turn. None if the turn limit is reached.
    pub fn next(&mut self) -> Option<u32> {
        (self.taken < MAX_TURNS).then(|| {
            self.taken += 1;
            self.taken
        })
    }

    /// Records whether the turn had a usable command. False when the run must end.
    pub fn had_commands(&mut self, any: bool) -> bool {
        self.empty = if any { 0 } else { self.empty + 1 };
        self.empty < MAX_EMPTY_TURNS
    }
}
