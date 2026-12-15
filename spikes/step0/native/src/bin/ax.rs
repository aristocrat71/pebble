use std::ptr::NonNull;
use std::time::Duration;

use objc2_app_kit::NSWorkspace;
use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CGPoint, CGSize};

const MAX_DEPTH: usize = 25;
const MAX_ELEMENTS: usize = 500;

fn attr(el: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    let err =
        unsafe { el.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out)) };
    if err != AXError::Success || out.is_null() {
        return None;
    }
    Some(unsafe { CFRetained::from_raw(NonNull::new_unchecked(out as *mut CFType)) })
}

fn text(el: &AXUIElement, name: &str) -> Option<String> {
    let v = attr(el, name)?;
    let s = v.downcast_ref::<CFString>()?.to_string();
    (!s.is_empty()).then_some(s)
}

fn point(el: &AXUIElement) -> Option<(f64, f64, f64, f64)> {
    let pos = attr(el, "AXPosition")?;
    let size = attr(el, "AXSize")?;
    let (pos, size) = (
        pos.downcast_ref::<AXValue>()?,
        size.downcast_ref::<AXValue>()?,
    );
    let mut p = CGPoint::default();
    let mut s = CGSize::default();
    unsafe {
        pos.value(AXValueType::CGPoint, NonNull::from(&mut p).cast());
        size.value(AXValueType::CGSize, NonNull::from(&mut s).cast());
    }
    Some((p.x, p.y, s.width, s.height))
}

fn walk(el: &AXUIElement, depth: usize, count: &mut usize) {
    if depth > MAX_DEPTH || *count >= MAX_ELEMENTS {
        return;
    }
    *count += 1;
    let role = text(el, "AXRole").unwrap_or_else(|| "?".into());
    // Labels only: AXValue is never read, so password fields cannot leak.
    let label = text(el, "AXTitle")
        .or_else(|| text(el, "AXDescription"))
        .or_else(|| text(el, "AXPlaceholderValue"))
        .unwrap_or_default();
    let frame = point(el)
        .map(|(x, y, w, h)| format!("({x:.0},{y:.0} {w:.0}x{h:.0})"))
        .unwrap_or_default();
    println!(
        "{:3} {}{role} \"{label}\" {frame}",
        *count,
        "  ".repeat(depth)
    );

    let Some(children) = attr(el, "AXChildren") else {
        return;
    };
    let Some(children) = children.downcast_ref::<CFArray>() else {
        return;
    };
    let children = unsafe { &*(children as *const CFArray as *const CFArray<AXUIElement>) };
    for child in children.iter() {
        walk(&child, depth + 1, count);
    }
}

fn main() {
    let delay: u64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(3);
    println!("accessibility trusted: {}", unsafe { AXIsProcessTrusted() });
    println!("switch to the app to read; reading in {delay}s");
    std::thread::sleep(Duration::from_secs(delay));

    let app = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .expect("no front app");
    let name = app
        .localizedName()
        .map(|n| n.to_string())
        .unwrap_or_default();
    let pid = app.processIdentifier();
    println!("front app: {name} (pid {pid})");

    let root = unsafe { AXUIElement::new_application(pid) };
    // Chromium and Electron build their web element tree only when asked.
    unsafe {
        root.set_attribute_value(
            &CFString::from_str("AXManualAccessibility"),
            &objc2_core_foundation::CFBoolean::new(true),
        );
    }
    let window = attr(&root, "AXFocusedWindow");
    let start = window
        .as_ref()
        .and_then(|w| w.downcast_ref::<AXUIElement>())
        .unwrap_or(&root);
    let mut count = 0;
    walk(start, 0, &mut count);
    println!("{count} elements (cap {MAX_ELEMENTS})");
}
