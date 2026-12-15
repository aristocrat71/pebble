use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType, CGPreflightListenEventAccess,
    CGPreflightPostEventAccess, CGRequestListenEventAccess,
};

// kVK_ANSI_Backslash. Other keyboard layouts can put the key elsewhere.
const BACKSLASH: i64 = 42;

static TAP: AtomicPtr<CFMachPort> = AtomicPtr::new(null_mut());

unsafe extern "C-unwind" fn on_event(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _user: *mut c_void,
) -> *mut CGEvent {
    let ev = unsafe { event.as_ref() };
    // macOS turns the tap off if a callback is slow; turn it back on.
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        let tap = TAP.load(Ordering::Relaxed);
        if !tap.is_null() {
            CGEvent::tap_enable(unsafe { &*tap }, true);
            println!("tap re-enabled");
        }
        return event.as_ptr();
    }
    let code = CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventKeycode);
    if code != BACKSLASH {
        return event.as_ptr();
    }
    let flags = CGEvent::flags(Some(ev));
    let down = kind == CGEventType::KeyDown;
    let repeat = CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventAutorepeat) != 0;

    if flags.contains(CGEventFlags::MaskCommand) {
        return event.as_ptr();
    }
    if flags.contains(CGEventFlags::MaskAlternate) {
        // Option+\ types « on a US layout, so drop Option to deliver a plain \.
        CGEvent::set_flags(Some(ev), flags - CGEventFlags::MaskAlternate);
        if down {
            println!("option+\\ -> passed through as \\");
        }
        return event.as_ptr();
    }
    if down && !repeat {
        if flags.contains(CGEventFlags::MaskControl) {
            println!("ctrl+\\ -> open text bar (swallowed)");
        } else {
            println!("\\ -> toggle listening (swallowed)");
        }
    }
    null_mut()
}

fn main() {
    println!(
        "input monitoring (listen): {}",
        CGPreflightListenEventAccess()
    );
    println!("accessibility (post): {}", CGPreflightPostEventAccess());
    if !CGPreflightListenEventAccess() {
        CGRequestListenEventAccess();
    }
    let mask = (1u64 << CGEventType::KeyDown.0) | (1u64 << CGEventType::KeyUp.0);
    let tap: CFRetained<CFMachPort> = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            mask,
            Some(on_event),
            null_mut(),
        )
    }
    .expect("event tap refused: grant Accessibility to this terminal, then rerun");
    TAP.store(CFRetained::as_ptr(&tap).as_ptr(), Ordering::Relaxed);

    let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0).expect("run loop source");
    let run_loop = CFRunLoop::current().expect("run loop");
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    CGEvent::tap_enable(&tap, true);
    println!("listening for \\ ... press Ctrl+C to quit");
    CFRunLoop::run();
}
