//! The safety gate checks every command before it runs. See implementation.md, step 5.

use serde::Serialize;

use crate::command::Command;

/// What Pebble can see around a command. The platform layer fills it in.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// The app that will receive the command.
    pub app: String,
    /// The front window's title.
    pub window: String,
    /// Label of the element at the click point, if accessibility could read it.
    pub label: Option<String>,
    /// True when the focused element is a password field.
    pub secure_field: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "verdict", content = "reason", rename_all = "snake_case")]
pub enum Verdict {
    Allow,
    Confirm(String),
    Block(String),
}

const RISKY_WORDS: [&str; 18] = [
    "send",
    "delete",
    "remove",
    "trash",
    "erase",
    "buy",
    "purchase",
    "pay",
    "order",
    "checkout",
    "post",
    "publish",
    "submit",
    "tweet",
    "share",
    "reply",
    "transfer",
    "unsubscribe",
];

/// Apps where Enter usually sends a message or runs a shell command.
const ENTER_APPS: [&str; 15] = [
    "mail",
    "messages",
    "slack",
    "whatsapp",
    "discord",
    "telegram",
    "signal",
    "microsoft teams",
    "microsoft outlook",
    "terminal",
    "iterm2",
    "ghostty",
    "warp",
    "odyn",
    "kitty",
];

const PAY_URL_WORDS: [&str; 5] = ["checkout", "payment", "purchase", "/pay", "/buy"];

pub fn check(cmd: &Command, ctx: &Context) -> Verdict {
    if let Some(reason) = blocked(cmd, ctx) {
        return Verdict::Block(reason);
    }
    match cmd {
        Command::Click { .. } | Command::PressElement { .. } => {
            match ctx.label.as_deref().and_then(risky_word) {
                Some(word) => {
                    Verdict::Confirm(format!("click on an element labelled with {word:?}"))
                }
                None => Verdict::Allow,
            }
        }
        Command::Press { keys } => press(keys, ctx),
        // The label said and the label found can differ: "click delete" may find "Delete Account".
        Command::ClickLabel { label } => {
            match risky_word(label).or_else(|| ctx.label.as_deref().and_then(risky_word)) {
                Some(word) => Verdict::Confirm(format!("the element {label:?} has {word:?}")),
                None => Verdict::Allow,
            }
        }
        Command::Menu { item } => match risky_word(item) {
            Some(word) => Verdict::Confirm(format!("the menu item {item:?} has {word:?}")),
            None => Verdict::Allow,
        },
        Command::OpenUrl { url } | Command::SwitchTab { url, .. } => {
            let lower = url.to_lowercase();
            match PAY_URL_WORDS.iter().find(|w| lower.contains(*w)) {
                Some(w) => Verdict::Confirm(format!("the address looks like a payment page ({w})")),
                None => Verdict::Allow,
            }
        }
        _ => Verdict::Allow,
    }
}

fn blocked(cmd: &Command, ctx: &Context) -> Option<String> {
    let acts_on_screen = !matches!(
        cmd,
        Command::Wait { .. }
            | Command::Done
            | Command::OpenApp { .. }
            | Command::OpenUrl { .. }
            | Command::SwitchTab { .. }
            | Command::Media { .. }
    );
    let settings = ctx.app.eq_ignore_ascii_case("system settings");
    if acts_on_screen && settings && ctx.window.to_lowercase().contains("privacy") {
        return Some("Pebble never changes Privacy & Security settings".into());
    }
    if let Command::Type { .. } | Command::TypeElement { .. } = cmd
        && ctx.secure_field
    {
        return Some("Pebble never types into a password field".into());
    }
    if let Command::Press { keys } = cmd
        && has(keys, &["cmd", "shift"])
        && is_delete(keys)
    {
        return Some("Pebble never empties the Trash".into());
    }
    if let Command::Menu { item } = cmd
        && item.to_lowercase().contains("empty trash")
    {
        return Some("Pebble never empties the Trash".into());
    }
    None
}

fn press(keys: &[String], ctx: &Context) -> Verdict {
    if has(keys, &["cmd"]) && is_delete(keys) {
        return Verdict::Confirm("cmd+delete deletes or moves to the Trash".into());
    }
    let app = ctx.app.to_lowercase();
    if keys.last().is_some_and(|k| k == "enter") && ENTER_APPS.contains(&app.as_str()) {
        return Verdict::Confirm(format!(
            "Enter in {} can send a message or run a command",
            ctx.app
        ));
    }
    Verdict::Allow
}

fn has(keys: &[String], wanted: &[&str]) -> bool {
    wanted.iter().all(|w| keys.iter().any(|k| k == w))
}

fn is_delete(keys: &[String]) -> bool {
    keys.last()
        .is_some_and(|k| k == "delete" || k == "backspace")
}

fn risky_word(label: &str) -> Option<&'static str> {
    let lower = label.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
    RISKY_WORDS.iter().copied().find(|w| words.contains(w))
}
