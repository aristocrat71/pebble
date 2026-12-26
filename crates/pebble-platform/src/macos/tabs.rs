//! A browser's tabs in every window, read from the tab strips through Accessibility.

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFBoolean, CFRetained, CFString};

use objc2_app_kit::NSRunningApplication;

use super::ax::{children, elements, label, text};
use crate::Tab;

/// A tab strip holds far fewer; this bounds a window with a very deep tree.
const MAX_VISITED: usize = 3000;

/// Each tab with its window, in window order and then tab strip order.
fn each_tab(pid: i32) -> Vec<(CFRetained<AXUIElement>, CFRetained<AXUIElement>, String)> {
    let app = unsafe { AXUIElement::new_application(pid) };
    unsafe { app.set_messaging_timeout(0.5) };
    let mut out = Vec::new();
    for window in elements(&app, "AXWindows") {
        let (mut stack, mut visited) = (vec![window.clone()], 0);
        while let Some(el) = stack.pop() {
            visited += 1;
            if visited > MAX_VISITED {
                break;
            }
            let role = text(&el, "AXRole").unwrap_or_default();
            // Radio buttons in a page are not tabs, so the page itself is skipped.
            if role == "AXWebArea" {
                continue;
            }
            if matches!(role.as_str(), "AXRadioButton" | "AXTab")
                && let Some(title) = label(&el)
            {
                out.push((window.clone(), el.clone(), title));
                continue;
            }
            stack.extend(children(&el).into_iter().rev());
        }
    }
    out
}

/// The tab strips give the live titles. Firefox's session file adds each address,
/// matched by title; a tab opened in the last 15 s has none yet.
pub fn tabs(pid: i32) -> Vec<Tab> {
    let titles = each_tab(pid).into_iter().map(|(_, _, t)| t);
    let mut session = match is_firefox(pid) {
        true => super::firefox::session_tabs(),
        false => Vec::new(),
    };
    titles
        .map(|title| {
            let url = match session.iter().position(|(t, _)| *t == title) {
                Some(i) => session.remove(i).1,
                None => String::new(),
            };
            Tab { title, url }
        })
        .collect()
}

fn is_firefox(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .and_then(|a| a.bundleIdentifier())
        .is_some_and(|b| b.to_string().starts_with("org.mozilla."))
}

/// Selects the first tab with this title and brings its window to the front.
pub fn select(pid: i32, title: &str) -> Result<(), String> {
    let (window, tab, _) = each_tab(pid)
        .into_iter()
        .find(|(_, _, t)| t == title)
        .ok_or_else(|| format!("no open tab is titled {title:?}"))?;
    let on = CFBoolean::new(true);
    unsafe {
        window.set_attribute_value(&CFString::from_str("AXMain"), on);
        window.perform_action(&CFString::from_str("AXRaise"));
    }
    match unsafe { tab.perform_action(&CFString::from_str("AXPress")) } {
        AXError::Success => Ok(()),
        err => Err(format!("the tab {title:?} did not respond ({})", err.0)),
    }
}
