use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc;

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType,
};

use super::PEBBLE_MARK;
use crate::{GlobalKeys, HotKey};

// kVK_ANSI_Backslash. Other keyboard layouts can put the key elsewhere.
const BACKSLASH: i64 = 42;
const ESCAPE: i64 = 53;
const SPACE: i64 = 49;

type Handler = Box<dyn Fn(HotKey) + Send + Sync>;
static HANDLER: OnceLock<Handler> = OnceLock::new();
static TAP: AtomicPtr<CFMachPort> = AtomicPtr::new(null_mut());

pub struct MacKeys;

impl GlobalKeys for MacKeys {
    fn start(&self, on_key: Handler) -> Result<(), String> {
        HANDLER
            .set(on_key)
            .map_err(|_| "keys already started".to_string())?;
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("pebble-keys".into())
            .spawn(move || run_tap(tx))
            .map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?
    }
}

fn run_tap(ready: mpsc::Sender<Result<(), String>>) {
    let kinds = [
        CGEventType::KeyDown,
        CGEventType::KeyUp,
        CGEventType::MouseMoved,
        CGEventType::LeftMouseDown,
        CGEventType::RightMouseDown,
        CGEventType::LeftMouseDragged,
        CGEventType::ScrollWheel,
    ];
    let mask = kinds.iter().fold(0u64, |m, k| m | (1u64 << k.0));
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            mask,
            Some(on_event),
            null_mut(),
        )
    };
    let Some(tap): Option<CFRetained<CFMachPort>> = tap else {
        let _ = ready.send(Err(
            "event tap refused: Input Monitoring or Accessibility is missing".into(),
        ));
        return;
    };
    TAP.store(CFRetained::as_ptr(&tap).as_ptr(), Ordering::Relaxed);
    let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0).expect("run loop source");
    let run_loop = CFRunLoop::current().expect("run loop");
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    CGEvent::tap_enable(&tap, true);
    let _ = ready.send(Ok(()));
    CFRunLoop::run();
}

unsafe extern "C-unwind" fn on_event(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _user: *mut c_void,
) -> *mut CGEvent {
    // macOS turns the tap off if a callback is slow; turn it back on.
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        let tap = TAP.load(Ordering::Relaxed);
        if !tap.is_null() {
            CGEvent::tap_enable(unsafe { &*tap }, true);
        }
        return event.as_ptr();
    }
    let ev = unsafe { event.as_ref() };
    if CGEvent::integer_value_field(Some(ev), CGEventField::EventSourceUserData) == PEBBLE_MARK {
        return event.as_ptr();
    }
    if kind != CGEventType::KeyDown && kind != CGEventType::KeyUp {
        emit(HotKey::UserInput);
        return event.as_ptr();
    }
    let code = CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventKeycode);
    let flags = CGEvent::flags(Some(ev));
    let repeat = CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventAutorepeat) != 0;
    let others = CGEventFlags::MaskCommand | CGEventFlags::MaskControl | CGEventFlags::MaskShift;
    if code == SPACE && flags.contains(CGEventFlags::MaskAlternate) && !flags.intersects(others) {
        if kind == CGEventType::KeyDown && !repeat {
            emit(HotKey::OpenTextBar);
        }
        return null_mut();
    }
    if code != BACKSLASH {
        if kind == CGEventType::KeyDown {
            emit(if code == ESCAPE {
                HotKey::Escape
            } else {
                HotKey::UserInput
            });
        }
        return event.as_ptr();
    }
    if flags.intersects(CGEventFlags::MaskCommand | CGEventFlags::MaskControl) {
        return event.as_ptr();
    }
    if flags.contains(CGEventFlags::MaskAlternate) {
        // Option+\ types « on a US layout, so drop Option to deliver a plain \.
        CGEvent::set_flags(Some(ev), flags - CGEventFlags::MaskAlternate);
        return event.as_ptr();
    }
    if kind == CGEventType::KeyDown && !repeat {
        emit(HotKey::ToggleListening);
    }
    // Drop key up and repeats too, or the front app sees a stray half of the press.
    null_mut()
}

fn emit(key: HotKey) {
    if let Some(handler) = HANDLER.get() {
        handler(key);
    }
}
