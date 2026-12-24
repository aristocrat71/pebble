use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFRetained, CFString};

use super::ax::{attr, element, flag, text};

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
