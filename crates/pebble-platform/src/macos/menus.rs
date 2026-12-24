use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFNumber, CFRetained, CFString};

use super::ax::{attr, element, flag, text};
use crate::Shortcut;

/// A menu bar can hold hundreds of items, and each read is a call into the app.
const MAX_ITEMS: usize = 600;

/// Calls `visit` on each enabled, titled item of the app's menu bar, one submenu deep,
/// until it returns true.
fn each_item(pid: i32, visit: &mut dyn FnMut(&AXUIElement, String) -> bool) {
    let app = unsafe { AXUIElement::new_application(pid) };
    unsafe { app.set_messaging_timeout(0.5) };
    let Some(bar) = attr(&app, "AXMenuBar").and_then(element) else {
        return;
    };
    let mut read = 0;
    // The first menu is the Apple menu, the same in every app.
    for menu in children(&bar).iter().skip(1) {
        for item in children(menu).iter().flat_map(|m| children(m)) {
            if items(&item, visit, &mut read, 1) {
                return;
            }
        }
    }
}

fn items(
    item: &AXUIElement,
    visit: &mut dyn FnMut(&AXUIElement, String) -> bool,
    read: &mut usize,
    depth: u8,
) -> bool {
    *read += 1;
    if *read > MAX_ITEMS || !flag(item, "AXEnabled") {
        return *read > MAX_ITEMS;
    }
    if let Some(title) = text(item, "AXTitle")
        && visit(item, title)
    {
        return true;
    }
    depth > 0
        && children(item)
            .iter()
            .flat_map(|m| children(m))
            .any(|sub| items(&sub, visit, read, depth - 1))
}

/// The enabled menu items that have a shortcut.
pub fn shortcuts(pid: i32) -> Vec<Shortcut> {
    let mut out = Vec::new();
    each_item(pid, &mut |item, title| {
        let number = |name| {
            attr(item, name).and_then(|v| v.downcast_ref::<CFNumber>().and_then(|n| n.as_i64()))
        };
        let ch = text(item, "AXMenuItemCmdChar");
        let mods = number("AXMenuItemCmdModifiers").unwrap_or(0);
        if let Some(keys) = menu_keys(ch.as_deref(), mods, number("AXMenuItemCmdGlyph")) {
            out.push(Shortcut { item: title, keys });
        }
        false
    });
    out
}

pub fn titles(pid: i32) -> Vec<String> {
    let mut out = Vec::new();
    each_item(pid, &mut |_, title| {
        out.push(title);
        false
    });
    out
}

/// Titles match without case and without a trailing "…", which menus add for dialogs.
pub fn press(pid: i32, wanted: &str) -> Result<(), String> {
    let bare = |t: &str| t.trim_end_matches(['…', '.']).trim().to_lowercase();
    let mut result = Err(format!(
        "the menu item {wanted:?} is not in the front app's menus"
    ));
    each_item(pid, &mut |item, title| {
        if bare(&title) != bare(wanted) {
            return false;
        }
        result = match unsafe { item.perform_action(&CFString::from_str("AXPress")) } {
            AXError::Success => Ok(()),
            err => Err(format!(
                "the menu item {title:?} did not respond ({})",
                err.0
            )),
        };
        true
    });
    result
}

fn children(el: &AXUIElement) -> Vec<CFRetained<AXUIElement>> {
    let Some(kids) = attr(el, "AXChildren") else {
        return Vec::new();
    };
    let Some(kids) = kids.downcast_ref::<CFArray>() else {
        return Vec::new();
    };
    let kids = unsafe { &*(kids as *const CFArray as *const CFArray<AXUIElement>) };
    kids.iter().collect()
}

/// A menu item's shortcut as `press` takes it, such as `cmd+shift+t`. The modifier bits
/// and glyph numbers are macOS's own: shift 1, option 2, control 4, no command 8, fn 16.
pub fn menu_keys(ch: Option<&str>, modifiers: i64, glyph: Option<i64>) -> Option<String> {
    let key = match ch.and_then(|c| c.chars().next()) {
        Some(c) => char_key(c)?,
        None => glyph_key(glyph?)?,
    };
    let mut keys: Vec<&str> = Vec::new();
    for (bit, name) in [(16, "fn"), (4, "ctrl"), (2, "option"), (1, "shift")] {
        if modifiers & bit != 0 {
            keys.push(name);
        }
    }
    if modifiers & 8 == 0 {
        keys.insert(0, "cmd");
    }
    keys.push(&key);
    Some(keys.join("+"))
}

fn char_key(c: char) -> Option<String> {
    Some(match c {
        '\r' | '\u{3}' => "enter".into(),
        '\t' => "tab".into(),
        ' ' => "space".into(),
        '\u{1b}' => "escape".into(),
        '\u{8}' | '\u{7f}' => "delete".into(),
        '\u{F700}' => "up".into(),
        '\u{F701}' => "down".into(),
        '\u{F702}' => "left".into(),
        '\u{F703}' => "right".into(),
        '\u{F704}'..='\u{F70F}' => format!("f{}", c as u32 - 0xF704 + 1),
        '\u{F729}' => "home".into(),
        '\u{F72B}' => "end".into(),
        '\u{F72C}' => "pageup".into(),
        '\u{F72D}' => "pagedown".into(),
        // Only keys `press` can name: "+" in cmd++ would split the combination.
        c if c.is_ascii_alphanumeric() || ",./;'[]\\-=`".contains(c) => {
            c.to_ascii_lowercase().to_string()
        }
        _ => return None,
    })
}

fn glyph_key(glyph: i64) -> Option<String> {
    Some(match glyph {
        0x02 => "tab".into(),
        0x04 | 0x0B => "enter".into(),
        0x09 => "space".into(),
        0x17 => "delete".into(),
        0x1B => "escape".into(),
        0x62 => "pageup".into(),
        0x6B => "pagedown".into(),
        0x64 => "left".into(),
        0x65 => "right".into(),
        0x68 => "up".into(),
        0x6A => "down".into(),
        0x6F..=0x7A => format!("f{}", glyph - 0x6F + 1),
        _ => return None,
    })
}
