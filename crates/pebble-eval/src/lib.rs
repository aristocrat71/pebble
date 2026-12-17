//! Evaluation cases: saved turns with the answers that count as right.

use pebble_core::command::{Command, from_screen};
use pebble_core::observe::{Element, listing};
use serde::{Deserialize, Serialize};

/// One saved turn. `frame.jpg` sits next to `case.json` in the case's folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Case {
    pub id: String,
    pub request: String,
    /// `History::text` as the model saw it.
    pub history: String,
    pub app: String,
    pub screen: (f64, f64),
    pub elements: Vec<Element>,
    /// Any one of these passes. Only the reply's first command is graded.
    pub expect: Vec<Expect>,
    #[serde(default)]
    pub note: String,
}

/// A right first command. Positions are on the model's 0 to 1000 scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Expect {
    /// Opens a page whose host ends with `host`.
    OpenUrl {
        host: String,
    },
    OpenApp {
        name: String,
    },
    /// Presses or types into element `n`, or clicks inside its box.
    Element {
        n: u32,
    },
    /// Clicks inside the area, or presses an element whose center is in it.
    Area {
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
    },
    /// A drag that starts and ends inside the area, such as over the text to select.
    Drag {
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
    },
    /// A key press such as "cmd+w".
    Keys {
        keys: String,
    },
    /// Types text that contains `contains`, into any element or the focused one.
    Typed {
        contains: String,
    },
    Done,
}

impl Case {
    pub fn listing(&self) -> String {
        listing(&self.app, &mut self.elements.clone(), self.screen)
    }

    /// The element's box on the model's scale.
    fn bounds(&self, n: u32) -> Option<(u32, u32, u32, u32)> {
        let e = self.elements.get((n as usize).checked_sub(1)?)?;
        let (x0, y0) = from_screen(e.x, e.y, self.screen.0, self.screen.1);
        let (x1, y1) = from_screen(e.x + e.w, e.y + e.h, self.screen.0, self.screen.1);
        Some((x0, y0, x1, y1))
    }

    fn center(&self, n: u32) -> Option<(u32, u32)> {
        self.bounds(n)
            .map(|(x0, y0, x1, y1)| ((x0 + x1) / 2, (y0 + y1) / 2))
    }

    pub fn passes(&self, first: Option<&Command>) -> bool {
        first.is_some_and(|cmd| self.expect.iter().any(|e| self.matches(e, cmd)))
    }

    fn matches(&self, expect: &Expect, cmd: &Command) -> bool {
        let inside = |(x, y): (u32, u32), (x0, y0, x1, y1): (u32, u32, u32, u32)| {
            (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
        };
        match (expect, cmd) {
            (Expect::OpenUrl { host }, Command::OpenUrl { url }) => url::Url::parse(url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_lowercase))
                .is_some_and(|h| h == *host || h.ends_with(&format!(".{host}"))),
            (Expect::OpenApp { name }, Command::OpenApp { name: got }) => {
                got.eq_ignore_ascii_case(name)
            }
            (Expect::Element { n }, Command::PressElement { n: got })
            | (Expect::Element { n }, Command::TypeElement { n: got, .. }) => got == n,
            (Expect::Element { n }, Command::Click { x, y }) => {
                self.bounds(*n).is_some_and(|b| inside((*x, *y), b))
            }
            (Expect::Area { x0, y0, x1, y1 }, Command::Click { x, y }) => {
                inside((*x, *y), (*x0, *y0, *x1, *y1))
            }
            (Expect::Area { x0, y0, x1, y1 }, Command::PressElement { n }) => self
                .center(*n)
                .is_some_and(|c| inside(c, (*x0, *y0, *x1, *y1))),
            (
                Expect::Drag { x0, y0, x1, y1 },
                Command::Drag {
                    x1: a,
                    y1: b,
                    x2,
                    y2,
                },
            ) => {
                let area = (*x0, *y0, *x1, *y1);
                (a != x2 || b != y2) && inside((*a, *b), area) && inside((*x2, *y2), area)
            }
            (Expect::Keys { keys }, Command::Press { keys: got }) => {
                got.join("+").eq_ignore_ascii_case(keys)
            }
            (Expect::Typed { contains }, Command::Type { text })
            | (Expect::Typed { contains }, Command::TypeElement { text, .. }) => {
                text.to_lowercase().contains(&contains.to_lowercase())
            }
            (Expect::Done, Command::Done) => true,
            _ => false,
        }
    }
}

/// True if a command of the newest turn in a saved history ran. Pebble skips the
/// completion check otherwise. A line cut short counts as ran.
pub fn last_turn_ran(history: &str) -> bool {
    let turn = |l: &str| l.split(':').next().map(str::to_string);
    let Some(last) = history.lines().last().and_then(turn) else {
        return false;
    };
    history
        .lines()
        .filter(|l| turn(l).as_ref() == Some(&last) && l.starts_with("turn "))
        .any(|l| {
            !l.contains("-> failed:")
                && !l.contains("-> not a command")
                && !l.contains("commands did not run")
        })
}
