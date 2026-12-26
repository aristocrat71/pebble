use objc2_app_kit::NSRunningApplication;
use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CGPoint, CGSize};
use std::ptr::NonNull;

use super::MacInput;
use super::ax::{attr, element, flag, label, text};
use crate::{Element, Elements, Input};

#[rustfmt::skip]
const ROLES: [&str; 14] = [
    "AXButton", "AXLink", "AXTextField", "AXTextArea", "AXCheckBox", "AXRadioButton", "AXPopUpButton",
    "AXComboBox", "AXMenuButton", "AXMenuItem", "AXSlider", "AXSearchField", "AXDisclosureTriangle", "AXTab",
];
const MAX_LISTED: usize = 150;
/// Tab titles end in the site's name, as in "Some video - YouTube", so cutting them
/// short would hide which site a tab shows.
const MAX_LABEL: usize = 300;
const MAX_VISITED: usize = 4000;
const MAX_DEPTH: usize = 40;

pub struct MacElements;

fn frame(el: &AXUIElement) -> Option<(f64, f64, f64, f64)> {
    let (pos, size) = (attr(el, "AXPosition")?, attr(el, "AXSize")?);
    let (pos, size) = (
        pos.downcast_ref::<AXValue>()?,
        size.downcast_ref::<AXValue>()?,
    );
    let (mut p, mut s) = (CGPoint::default(), CGSize::default());
    unsafe {
        pos.value(AXValueType::CGPoint, NonNull::from(&mut p).cast());
        size.value(AXValueType::CGSize, NonNull::from(&mut s).cast());
    }
    Some((p.x, p.y, s.width, s.height))
}

/// None for elements the model cannot use: off screen, or a control with no label.
fn describe(el: &AXUIElement, screen: (f64, f64)) -> Option<Element> {
    let role = text(el, "AXRole")?;
    if !ROLES.contains(&role.as_str()) {
        return None;
    }
    let (x, y, w, h) = frame(el)?;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    if w < 2.0 || h < 2.0 || !(0.0..screen.0).contains(&cx) || !(0.0..screen.1).contains(&cy) {
        return None;
    }
    let secure = text(el, "AXSubrole").as_deref() == Some("AXSecureTextField");
    let typed = matches!(
        role.as_str(),
        "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField"
    );
    // A password field's value is never read.
    let value = (typed && !secure)
        .then(|| text(el, "AXValue"))
        .flatten()
        .map(|v| v.chars().take(80).collect());
    let label: String = label(el)
        .or_else(|| text(el, "AXPlaceholderValue"))
        .unwrap_or_default()
        .chars()
        .take(MAX_LABEL)
        .collect();
    if label.trim().is_empty() && !typed {
        return None;
    }
    let selected = match role.as_str() {
        "AXRadioButton" | "AXTab" | "AXCheckBox" => flag(el, "AXValue") || flag(el, "AXSelected"),
        _ => flag(el, "AXSelected"),
    };
    let focused = typed && flag(el, "AXFocused");
    Some(Element {
        role,
        label,
        value,
        x,
        y,
        w,
        h,
        secure,
        selected,
        focused,
    })
}

/// Every listed element of the app's focused window, with its accessibility object.
fn walk(pid: i32) -> Vec<(CFRetained<AXUIElement>, Element)> {
    let app = unsafe { AXUIElement::new_application(pid) };
    // A hung app must not stall Pebble for the 6 s default.
    unsafe { app.set_messaging_timeout(0.5) };
    wake_web_content(&app, pid);
    let root = attr(&app, "AXFocusedWindow")
        .and_then(element)
        .unwrap_or(app);
    let screen = MacInput.screen_size();
    let (mut found, mut visited) = (Vec::new(), 0);
    let mut stack = vec![(root, 0usize)];
    while let Some((el, depth)) = stack.pop() {
        visited += 1;
        if visited > MAX_VISITED || found.len() >= MAX_LISTED {
            break;
        }
        if let Some(info) = describe(&el, screen) {
            found.push((el.clone(), info));
        }
        if depth >= MAX_DEPTH {
            continue;
        }
        let Some(kids) = attr(&el, "AXChildren") else {
            continue;
        };
        let Some(kids) = kids.downcast_ref::<CFArray>() else {
            continue;
        };
        let kids = unsafe { &*(kids as *const CFArray as *const CFArray<AXUIElement>) };
        // Reversed, so the stack visits children in screen order.
        let kids: Vec<_> = kids.iter().collect();
        stack.extend(kids.into_iter().rev().map(|k| (k, depth + 1)));
    }
    found
}

/// Chromium and Firefox build their web page tree only when a client asks for it.
fn wake_web_content(app: &AXUIElement, pid: i32) {
    let on = CFBoolean::new(true);
    unsafe { app.set_attribute_value(&CFString::from_str("AXManualAccessibility"), on) };
    let bundle = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .and_then(|a| a.bundleIdentifier())
        .map(|b| b.to_string())
        .unwrap_or_default();
    if bundle.starts_with("org.mozilla.") {
        unsafe { app.set_attribute_value(&CFString::from_str("AXEnhancedUserInterface"), on) };
    }
}

fn find(pid: i32, wanted: &Element) -> Result<CFRetained<AXUIElement>, String> {
    let same = |e: &Element| {
        e.role == wanted.role
            && e.label == wanted.label
            && (e.x - wanted.x).abs() < 2.0
            && (e.y - wanted.y).abs() < 2.0
    };
    walk(pid)
        .into_iter()
        .find(|(_, e)| same(e))
        .map(|(el, _)| el)
        .ok_or_else(|| {
            format!(
                "the {} \"{}\" changed or is gone, so it was skipped",
                wanted.role, wanted.label
            )
        })
}

impl Elements for MacElements {
    fn menu_items(&self, pid: i32) -> Vec<String> {
        super::menus::titles(pid)
    }

    fn press_menu(&self, pid: i32, title: &str) -> Result<(), String> {
        super::menus::press(pid, title)
    }

    fn tabs(&self, pid: i32) -> Vec<crate::Tab> {
        super::tabs::tabs(pid)
    }

    fn select_tab(&self, pid: i32, title: &str) -> Result<(), String> {
        super::tabs::select(pid, title)
    }

    fn list(&self, pid: i32) -> Vec<Element> {
        walk(pid).into_iter().map(|(_, e)| e).collect()
    }

    fn press(&self, pid: i32, el: &Element) -> Result<(), String> {
        let found = find(pid, el)?;
        match unsafe { found.perform_action(&CFString::from_str("AXPress")) } {
            AXError::Success => Ok(()),
            err => Err(format!("AXPress failed ({})", err.0)),
        }
    }

    fn focus(&self, pid: i32, el: &Element) -> Result<(), String> {
        let found = find(pid, el)?;
        let on = CFBoolean::new(true);
        match unsafe { found.set_attribute_value(&CFString::from_str("AXFocused"), on) } {
            AXError::Success => Ok(()),
            err => Err(format!("could not focus the element ({})", err.0)),
        }
    }
}
