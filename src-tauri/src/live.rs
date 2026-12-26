use std::thread::sleep;
use std::time::Duration;

use pebble_core::command::{Command, Direction, closest_app, to_screen};
use pebble_core::gate::Context;
use pebble_core::intent::{element_named, menu_title, tabs_named};
use pebble_core::observe::{TypeInto, is_text_box, type_into};
use pebble_core::runner::Hands;
use pebble_platform::macos::{MacElements, MacFrontApp, MacInput, MacInspect};
use pebble_platform::{AppRef, Element, Elements, FrontApp, Input, Inspect};

/// Live executor: sends real input to the app the run is working in.
pub struct LiveHands {
    /// The app the run acts on. Opening an app or a URL moves it to the new front app.
    target: Option<AppRef>,
    /// The numbered list the model saw. `#N` is `elements[N - 1]`.
    elements: Vec<Element>,
    /// A click this turn may have focused a box that the list, read before it, shows as not.
    clicked: bool,
    /// The element a click by label found when the gate looked, so it is read once.
    named: Option<(i32, Element)>,
    /// Several open tabs matched a switch: the run stops here and the user picks one.
    pub choices: Option<(AppRef, Vec<String>)>,
    /// Tabs read and tabs matched by the last switch, for the app log.
    pub tabs_seen: Option<(usize, usize)>,
}

impl LiveHands {
    pub fn new(target: Option<AppRef>) -> Self {
        Self {
            target,
            elements: Vec::new(),
            clicked: false,
            named: None,
            choices: None,
            tabs_seen: None,
        }
    }

    fn element(&self, n: u32) -> Result<(i32, Element), String> {
        let el = self
            .elements
            .get(n as usize - 1)
            .ok_or(format!("there is no element #{n}"))?;
        let pid = self.target.as_ref().ok_or("no target app")?.pid;
        Ok((pid, el.clone()))
    }

    /// For elements that have no press action or refuse focus.
    fn click_center(el: &Element) -> Result<(), String> {
        MacInput.click(el.x + el.w / 2.0, el.y + el.h / 2.0)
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

    /// Switches to the one open tab named `name`, in the browser that would open `url`.
    /// False if there is none, so the caller opens a new tab. Several are kept for a pick.
    fn switch_to_tab(&mut self, name: &str, url: &str) -> Result<bool, String> {
        let Some(browser) = MacFrontApp.browser_for(url) else {
            return Ok(false);
        };
        let titles = MacElements.tabs(browser.pid);
        let found: Vec<String> = tabs_named(name, &titles)
            .into_iter()
            .map(|i| titles[i].clone())
            .collect();
        self.tabs_seen = Some((titles.len(), found.len()));
        match found.as_slice() {
            [] => Ok(false),
            [title] => {
                MacFrontApp.activate(&browser);
                MacElements.select_tab(browser.pid, title)?;
                Ok(true)
            }
            _ => {
                self.choices = Some((browser, found));
                Ok(true)
            }
        }
    }

    /// Focuses the first text box if none has focus. A request without the model
    /// has no element list yet, so the window is read here.
    fn choose_box(&self) -> Result<(), String> {
        let pid = self.target.as_ref().ok_or("no target app")?.pid;
        let read;
        let list = match self.elements.is_empty() {
            true => {
                read = MacElements.list(pid);
                &read
            }
            false => &self.elements,
        };
        match type_into(list) {
            TypeInto::Focused | TypeInto::App => Ok(()),
            TypeInto::Nowhere => {
                Err("cannot perform action: the only text boxes are password fields".into())
            }
            TypeInto::Box(n) => match MacElements.focus(pid, &list[n]) {
                Err(e) if e.starts_with("could not focus") => Self::click_center(&list[n]),
                other => other,
            },
        }
    }

    fn find_named(&self, label: &str) -> Result<(i32, Element), String> {
        let pid = self.target.as_ref().ok_or("no target app")?.pid;
        let list = MacElements.list(pid);
        let n = element_named(label, &list)
            .ok_or_else(|| format!("nothing in the front window is labelled {label:?}"))?;
        Ok((pid, list[n].clone()))
    }

    /// A text box gets focus, so typing goes there; anything else is pressed.
    fn click_element(pid: i32, el: &Element) -> Result<(), String> {
        let done = match is_text_box(el) {
            true => MacElements.focus(pid, el),
            false => MacElements.press(pid, el),
        };
        match done {
            Err(e) if e.starts_with("AXPress failed") || e.starts_with("could not focus") => {
                Self::click_center(el)
            }
            other => other,
        }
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
            | Command::Drag { .. }
            | Command::Type { .. }
            | Command::Press { .. }
            | Command::Scroll { .. }
            | Command::PressElement { .. }
            | Command::TypeElement { .. }
            | Command::Menu { .. }
            | Command::ClickLabel { .. }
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
            Command::PressElement { n } | Command::TypeElement { n, .. } => {
                self.element(*n).ok().map(|(_, e)| e.label)
            }
            Command::ClickLabel { label } => {
                self.named = self.find_named(label).ok();
                self.named.as_ref().map(|(_, e)| e.label.clone())
            }
            _ => None,
        };
        let secure_element = match cmd {
            Command::TypeElement { n, .. } => self.element(*n).is_ok_and(|(_, e)| e.secure),
            _ => false,
        };
        Context {
            app: front.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
            window: front
                .as_ref()
                .map(|a| MacInspect.window_title(a.pid))
                .unwrap_or_default(),
            label,
            secure_field: secure_element
                || (matches!(cmd, Command::Type { .. }) && MacInspect.focused_is_secure()),
        }
    }

    fn execute(&mut self, cmd: &Command) -> Result<(), String> {
        if acts_on_screen(cmd) {
            self.bring_target_front();
        }
        self.clicked |= matches!(
            cmd,
            Command::Click { .. } | Command::PressElement { .. } | Command::ClickLabel { .. }
        );
        match cmd {
            Command::Click { x, y } => {
                let (sx, sy) = Self::point(*x, *y)?;
                MacInput.click(sx, sy)
            }
            Command::Drag { x1, y1, x2, y2 } => {
                MacInput.drag(Self::point(*x1, *y1)?, Self::point(*x2, *y2)?)
            }
            Command::Type { text } => {
                if !self.clicked {
                    self.choose_box()?;
                }
                MacInput.type_text(text)
            }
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
                let installed = MacInput.installed_apps();
                let name = closest_app(name, &installed).ok_or_else(|| {
                    format!("no app is named {name:?}; for a website, use open url")
                })?;
                MacInput.open_app(name)?;
                self.follow_new_front();
                Ok(())
            }
            Command::OpenUrl { url } => {
                MacInput.open_url(url)?;
                self.follow_new_front();
                Ok(())
            }
            Command::SwitchTab { name, url } => {
                if !self.switch_to_tab(name, url)? {
                    MacInput.open_url(url)?;
                }
                if self.choices.is_none() {
                    self.follow_new_front();
                }
                Ok(())
            }
            Command::PressElement { n } => {
                let (pid, el) = self.element(*n)?;
                match MacElements.press(pid, &el) {
                    Err(e) if e.starts_with("AXPress failed") => Self::click_center(&el),
                    other => other,
                }
            }
            Command::TypeElement { n, text } => {
                let (pid, el) = self.element(*n)?;
                match MacElements.focus(pid, &el) {
                    Err(e) if e.starts_with("could not focus") => Self::click_center(&el)?,
                    other => other?,
                }
                MacInput.type_text(text)
            }
            Command::Menu { item } => {
                let pid = self.target.as_ref().ok_or("no target app")?.pid;
                let title = menu_title(item, &MacElements.menu_items(pid))
                    .ok_or_else(|| format!("no menu item of the front app matches {item:?}"))?;
                MacElements.press_menu(pid, &title)
            }
            Command::ClickLabel { label } => {
                let (pid, el) = match self.named.take() {
                    Some(found) => found,
                    None => self.find_named(label)?,
                };
                Self::click_element(pid, &el)
            }
            Command::Media { key } => MacInput.media_key(*key),
            Command::Wait { .. } | Command::Done => Ok(()),
        }
    }

    fn release_all(&mut self) {
        MacInput.release_all();
    }
}
