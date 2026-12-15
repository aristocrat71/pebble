use std::thread::sleep;
use std::time::Duration;

use pebble_core::command::{Command, Direction, to_screen};
use pebble_core::gate::Context;
use pebble_core::runner::Hands;
use pebble_platform::macos::{MacFrontApp, MacInput, MacInspect};
use pebble_platform::{AppRef, FrontApp, Input, Inspect};

/// Live executor: sends real input to the app the run is working in.
pub struct LiveHands {
    /// The app the run acts on. Opening an app or a URL moves it to the new front app.
    target: Option<AppRef>,
}

impl LiveHands {
    pub fn new(target: Option<AppRef>) -> Self {
        Self { target }
    }

    /// Brings the target app to the front before Pebble acts on the screen.
    fn bring_target_front(&self) {
        let Some(target) = &self.target else { return };
        if MacFrontApp.front().as_ref() != Some(target) && MacFrontApp.activate(target) {
            sleep(Duration::from_millis(300));
        }
    }

    fn point(x: u32, y: u32) -> Result<(f64, f64), String> {
        let (w, h) = MacInput.screen_size();
        to_screen(x, y, w, h).ok_or_else(|| format!("({x}, {y}) is outside the screenshot"))
    }

    fn follow_new_front(&mut self) {
        sleep(Duration::from_millis(800));
        self.target = MacFrontApp.front();
    }
}

fn acts_on_screen(cmd: &Command) -> bool {
    matches!(
        cmd,
        Command::Click { .. }
            | Command::Type { .. }
            | Command::Press { .. }
            | Command::Scroll { .. }
    )
}

impl Hands for LiveHands {
    fn context(&mut self, cmd: &Command) -> Context {
        if acts_on_screen(cmd) {
            self.bring_target_front();
        }
        let front = MacFrontApp.front();
        let label = match cmd {
            Command::Click { x, y } => Self::point(*x, *y)
                .ok()
                .and_then(|(sx, sy)| MacInspect.label_at(sx, sy)),
            _ => None,
        };
        Context {
            app: front.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
            window: front
                .as_ref()
                .map(|a| MacInspect.window_title(a.pid))
                .unwrap_or_default(),
            label,
            secure_field: matches!(cmd, Command::Type { .. }) && MacInspect.focused_is_secure(),
        }
    }

    fn execute(&mut self, cmd: &Command) -> Result<(), String> {
        if acts_on_screen(cmd) {
            self.bring_target_front();
        }
        match cmd {
            Command::Click { x, y } => {
                let (sx, sy) = Self::point(*x, *y)?;
                MacInput.click(sx, sy)
            }
            Command::Type { text } => MacInput.type_text(text),
            Command::Press { keys } => MacInput.press(keys),
            Command::Scroll { direction, amount } => {
                let n = *amount as i32;
                match direction {
                    Direction::Up => MacInput.scroll(0, n),
                    Direction::Down => MacInput.scroll(0, -n),
                    Direction::Left => MacInput.scroll(n, 0),
                    Direction::Right => MacInput.scroll(-n, 0),
                }
            }
            Command::OpenApp { name } => {
                MacInput.open_app(name)?;
                self.follow_new_front();
                Ok(())
            }
            Command::OpenUrl { url } => {
                MacInput.open_url(url)?;
                self.follow_new_front();
                Ok(())
            }
            Command::PressElement { .. } | Command::TypeElement { .. } => {
                Err("element commands need the element list".into())
            }
            Command::Wait { .. } | Command::Done => Ok(()),
        }
    }

    fn release_all(&mut self) {
        MacInput.release_all();
    }
}
