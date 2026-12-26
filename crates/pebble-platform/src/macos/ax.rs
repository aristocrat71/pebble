use std::ptr::NonNull;

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFBoolean, CFNumber, CFRetained, CFString, CFType};

use crate::Inspect;

/// Reads labels and roles through the Accessibility API. Never reads `AXValue`,
/// so a password field's contents cannot leak.
pub struct MacInspect;

pub(super) fn attr(el: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    let err =
        unsafe { el.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out)) };
    if err != AXError::Success || out.is_null() {
        return None;
    }
    Some(unsafe { CFRetained::from_raw(NonNull::new_unchecked(out as *mut CFType)) })
}

pub(super) fn text(el: &AXUIElement, name: &str) -> Option<String> {
    let s = attr(el, name)?.downcast_ref::<CFString>()?.to_string();
    (!s.is_empty()).then_some(s)
}

/// A yes-or-no attribute. Some apps give a boolean, others a number such as a radio's 1.
pub(super) fn flag(el: &AXUIElement, name: &str) -> bool {
    let Some(v) = attr(el, name) else {
        return false;
    };
    if let Some(b) = v.downcast_ref::<CFBoolean>() {
        return b.as_bool();
    }
    v.downcast_ref::<CFNumber>()
        .and_then(|n| n.as_i64())
        .is_some_and(|n| n != 0)
}

pub(super) fn element(v: CFRetained<CFType>) -> Option<CFRetained<AXUIElement>> {
    v.downcast::<AXUIElement>().ok()
}

pub(super) fn children(el: &AXUIElement) -> Vec<CFRetained<AXUIElement>> {
    elements(el, "AXChildren")
}

/// An attribute that holds a list of elements, such as `AXChildren` or `AXWindows`.
pub(super) fn elements(el: &AXUIElement, name: &str) -> Vec<CFRetained<AXUIElement>> {
    let Some(list) = attr(el, name) else {
        return Vec::new();
    };
    let Some(list) = list.downcast_ref::<CFArray>() else {
        return Vec::new();
    };
    let list = unsafe { &*(list as *const CFArray as *const CFArray<AXUIElement>) };
    list.iter().collect()
}

pub(super) fn label(el: &AXUIElement) -> Option<String> {
    text(el, "AXTitle")
        .or_else(|| text(el, "AXDescription"))
        .or_else(|| text(el, "AXHelp"))
}

impl Inspect for MacInspect {
    fn label_at(&self, x: f64, y: f64) -> Option<String> {
        let system = unsafe { AXUIElement::new_system_wide() };
        let mut out: *const AXUIElement = std::ptr::null();
        let err =
            unsafe { system.copy_element_at_position(x as f32, y as f32, NonNull::from(&mut out)) };
        if err != AXError::Success || out.is_null() {
            return None;
        }
        let mut el =
            unsafe { CFRetained::from_raw(NonNull::new_unchecked(out as *mut AXUIElement)) };
        // The hit is often a text run inside the button, so walk up a few parents.
        for _ in 0..4 {
            if let Some(l) = label(&el) {
                return Some(l);
            }
            el = element(attr(&el, "AXParent")?)?;
        }
        None
    }

    fn focused_is_secure(&self) -> bool {
        let system = unsafe { AXUIElement::new_system_wide() };
        let Some(focused) = attr(&system, "AXFocusedUIElement").and_then(element) else {
            return false;
        };
        text(&focused, "AXSubrole").as_deref() == Some("AXSecureTextField")
            || text(&focused, "AXRole").as_deref() == Some("AXSecureTextField")
    }

    fn window_title(&self, pid: i32) -> String {
        let app = unsafe { AXUIElement::new_application(pid) };
        attr(&app, "AXFocusedWindow")
            .and_then(element)
            .and_then(|w| text(&w, "AXTitle"))
            .unwrap_or_default()
    }
}
