//! The command language: one command per line in the model's reply.
//! Model output is untrusted, so a bad line is reported and skipped, never a panic.

mod apps;
mod coords;
mod describe;
mod keys;
mod url;

pub use apps::closest_app;
pub(crate) use apps::distance;
pub use coords::{from_screen, to_screen};
pub use describe::describe;
pub use keys::parse_keys;
pub use url::{parse_url, site_name, tab_matches};

use serde::Serialize;

pub const MAX_BATCH: usize = 10;
const MAX_LINE: usize = 4096;
const COMMAND_WORDS: [&str; 11] = [
    "click", "drag", "type", "press", "scroll", "open", "switch", "wait", "done", "menu", "media",
];
const MAX_TYPE: usize = 2000;
const MAX_WAIT_MS: u32 = 10_000;
const MAX_SCROLL: u32 = 50;
const MAX_COORD: u32 = coords::SCALE as u32;
const MAX_ELEMENT: u32 = 999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// The Mac's media keys. They reach whatever is playing, even a video in a browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
    VolumeUp,
    VolumeDown,
    Mute,
}

impl MediaKey {
    pub const ALL: [(&str, MediaKey); 6] = [
        ("playpause", MediaKey::PlayPause),
        ("next", MediaKey::Next),
        ("previous", MediaKey::Previous),
        ("volumeup", MediaKey::VolumeUp),
        ("volumedown", MediaKey::VolumeDown),
        ("mute", MediaKey::Mute),
    ];

    pub fn name(self) -> &'static str {
        MediaKey::ALL
            .iter()
            .find(|(_, k)| *k == self)
            .map(|(n, _)| *n)
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// Pixels in the screenshot the model saw, not screen points.
    Click {
        x: u32,
        y: u32,
    },
    /// Presses at the first point, moves to the second and lets go: selects text.
    Drag {
        x1: u32,
        y1: u32,
        x2: u32,
        y2: u32,
    },
    Type {
        text: String,
    },
    /// Modifiers first, then one main key, for example `["cmd", "shift", "t"]`.
    Press {
        keys: Vec<String>,
    },
    /// Presses element `n` of the numbered element list.
    PressElement {
        n: u32,
    },
    /// Focuses element `n` of the numbered element list and types into it.
    TypeElement {
        n: u32,
        text: String,
    },
    Scroll {
        direction: Direction,
        amount: u32,
    },
    OpenApp {
        name: String,
    },
    /// Opens the address in a new tab.
    OpenUrl {
        url: String,
    },
    /// Switches to the open tab whose title has `name`, lists several for a pick,
    /// or opens `url` in a new tab if none matches.
    SwitchTab {
        name: String,
        url: String,
    },
    Wait {
        ms: u32,
    },
    /// Clicks the front window's element with this label, found when it runs.
    ClickLabel {
        label: String,
    },
    /// Chooses the front app's menu item with this title.
    Menu {
        item: String,
    },
    Media {
        key: MediaKey,
    },
    Done,
}

#[derive(Debug, Default, PartialEq)]
pub struct Parsed {
    pub commands: Vec<(String, Command)>,
    pub errors: Vec<(String, String)>,
    /// Commands found after the batch was full.
    pub dropped: usize,
}

pub fn parse(reply: &str) -> Parsed {
    let mut out = Parsed::default();
    for raw in reply.lines() {
        let line = strip_noise(raw);
        match parse_line(line) {
            None => {}
            Some(Err(reason)) => out.errors.push((short(line), reason)),
            Some(Ok(_)) if out.commands.len() >= MAX_BATCH => out.dropped += 1,
            Some(Ok(cmd)) => out.commands.push((line.to_string(), cmd)),
        }
    }
    out
}

/// None when the line does not start with a command word, so it is prose.
pub fn parse_line(line: &str) -> Option<Result<Command, String>> {
    let (word, rest) = split_word(line);
    let word = word.trim_end_matches(['.', '!', ':']).to_ascii_lowercase();
    if !COMMAND_WORDS.contains(&word.as_str()) {
        return None;
    }
    if line.len() > MAX_LINE {
        return Some(Err("line too long".into()));
    }
    Some(match word.as_str() {
        // Small models often write click #N for an element.
        "click" if rest.starts_with('#') => element(rest).map(|n| Command::PressElement { n }),
        "click" if rest.starts_with('"') => quoted(rest).map(|label| Command::ClickLabel { label }),
        "click" => click(rest),
        "drag" => drag(rest),
        "type" if rest.starts_with('#') => type_element(rest),
        "type" => type_text(rest),
        "press" if rest.starts_with('#') => element(rest).map(|n| Command::PressElement { n }),
        "press" => keys::parse_keys(rest).map(|keys| Command::Press { keys }),
        "scroll" => scroll(rest),
        "open" => open(rest),
        "switch" => match split_word(rest) {
            (kind, target) if kind.eq_ignore_ascii_case("url") => {
                url::parse_url(target).map(|url| Command::SwitchTab {
                    name: url::site_name(&url),
                    url,
                })
            }
            _ => Err("switch needs url".into()),
        },
        "wait" => number(rest, MAX_WAIT_MS, "wait").map(|ms| Command::Wait { ms }),
        "menu" => quoted(rest).map(|item| Command::Menu { item }),
        "media" => media(rest),
        _ => done(rest),
    })
}

/// Removes list marks, backticks and spaces that small models add around commands.
fn strip_noise(line: &str) -> &str {
    let mut s = line.trim().trim_matches('`').trim();
    if let Some(rest) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
        s = rest;
    }
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        if let Some(rest) = s[digits..]
            .strip_prefix(". ")
            .or_else(|| s[digits..].strip_prefix(") "))
        {
            s = rest;
        }
    }
    s.trim().trim_matches('`').trim()
}

fn split_word(s: &str) -> (&str, &str) {
    match s.split_once(char::is_whitespace) {
        Some((w, rest)) => (w, rest.trim()),
        None => (s, ""),
    }
}

fn short(line: &str) -> String {
    line.chars().take(200).collect()
}

fn number(s: &str, max: u32, what: &str) -> Result<u32, String> {
    let n: u32 = s
        .parse()
        .map_err(|_| format!("{what} needs a whole number, got {s:?}"))?;
    if n > max {
        return Err(format!("{what} {n} is over the limit of {max}"));
    }
    Ok(n)
}

fn click(rest: &str) -> Result<Command, String> {
    let parts: Vec<_> = rest.split_whitespace().collect();
    let [x, y] = parts[..] else {
        return Err("click needs X and Y".into());
    };
    Ok(Command::Click {
        x: number(x, MAX_COORD, "x")?,
        y: number(y, MAX_COORD, "y")?,
    })
}

fn drag(rest: &str) -> Result<Command, String> {
    let parts: Vec<_> = rest.split_whitespace().collect();
    let [x1, y1, x2, y2] = parts[..] else {
        return Err("drag needs X1 Y1 X2 Y2".into());
    };
    Ok(Command::Drag {
        x1: number(x1, MAX_COORD, "x")?,
        y1: number(y1, MAX_COORD, "y")?,
        x2: number(x2, MAX_COORD, "x")?,
        y2: number(y2, MAX_COORD, "y")?,
    })
}

fn type_text(rest: &str) -> Result<Command, String> {
    // Small models also write the element last: type "text" #N.
    if let Some((text, n)) = rest.rsplit_once(char::is_whitespace) {
        let digits = n.strip_prefix('#').unwrap_or_default();
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            return Ok(Command::TypeElement {
                n: element(n)?,
                text: quoted(text.trim())?,
            });
        }
    }
    quoted(rest).map(|text| Command::Type { text })
}

fn media(rest: &str) -> Result<Command, String> {
    let wanted = rest.to_ascii_lowercase();
    MediaKey::ALL
        .iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, key)| Command::Media { key: *key })
        .ok_or_else(|| "media needs playpause, next, previous, volumeup, volumedown or mute".into())
}

fn quoted(rest: &str) -> Result<String, String> {
    let text: String =
        serde_json::from_str(rest).map_err(|_| "type needs one quoted string".to_string())?;
    if text.is_empty() || text.chars().count() > MAX_TYPE {
        return Err(format!("type text must be 1 to {MAX_TYPE} characters"));
    }
    Ok(text)
}

/// `#N` for element N of the list. Elements are numbered from 1.
fn element(word: &str) -> Result<u32, String> {
    let n = word.strip_prefix('#').ok_or("an element is written #N")?;
    let n = number(n, MAX_ELEMENT, "element")?;
    if n == 0 {
        Err("elements are numbered from 1".into())
    } else {
        Ok(n)
    }
}

fn type_element(rest: &str) -> Result<Command, String> {
    let (n, text) = split_word(rest);
    Ok(Command::TypeElement {
        n: element(n)?,
        text: quoted(text)?,
    })
}

fn scroll(rest: &str) -> Result<Command, String> {
    let (dir, amount) = split_word(rest);
    let direction = match dir.to_ascii_lowercase().as_str() {
        "up" => Direction::Up,
        "down" => Direction::Down,
        "left" => Direction::Left,
        "right" => Direction::Right,
        _ => return Err(format!("unknown scroll direction {dir:?}")),
    };
    let amount = number(amount, MAX_SCROLL, "scroll amount")?;
    if amount == 0 {
        return Err("scroll amount must be at least 1".into());
    }
    Ok(Command::Scroll { direction, amount })
}

fn open(rest: &str) -> Result<Command, String> {
    let (kind, target) = split_word(rest);
    match kind.to_ascii_lowercase().as_str() {
        "app" => {
            let name =
                serde_json::from_str::<String>(target).unwrap_or_else(|_| target.to_string());
            let name = name.trim();
            if name.is_empty() || name.len() > 100 {
                return Err("open app needs a name".into());
            }
            // A model sometimes runs several commands together on one line.
            let words: Vec<&str> = name.split_whitespace().skip(1).collect();
            if words
                .iter()
                .any(|w| COMMAND_WORDS.contains(&w.to_ascii_lowercase().as_str()))
            {
                return Err("put each command on its own line".into());
            }
            Ok(Command::OpenApp {
                name: name.to_string(),
            })
        }
        "url" => url::parse_url(target).map(|url| Command::OpenUrl { url }),
        _ => Err("open needs app or url".into()),
    }
}

fn done(rest: &str) -> Result<Command, String> {
    if rest
        .trim_matches(|c: char| c.is_ascii_punctuation())
        .is_empty()
    {
        Ok(Command::Done)
    } else {
        Err("done takes no arguments".into())
    }
}
