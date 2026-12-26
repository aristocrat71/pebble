use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    CGDisplayBounds, CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventType,
    CGMainDisplayID, CGMouseButton, CGScrollEventUnit,
};
use objc2_foundation::NSPoint;

use super::keycodes::{keycode, modifier};
use crate::{Input, MediaKey};

/// macOS's numbers for the media keys, from IOKit's ev_keymap.h.
fn media_code(key: MediaKey) -> isize {
    match key {
        MediaKey::VolumeUp => 0,
        MediaKey::VolumeDown => 1,
        MediaKey::Mute => 7,
        MediaKey::PlayPause => 16,
        MediaKey::Next => 17,
        MediaKey::Previous => 18,
    }
}

/// Written into every event Pebble posts, so the key tap can tell them from the user's.
pub const PEBBLE_MARK: i64 = 0x7065_6262;

pub struct MacInput;

fn post(event: Option<CFRetained<CGEvent>>) -> Result<(), String> {
    let event = event.ok_or("could not create the event")?;
    CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, PEBBLE_MARK);
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    Ok(())
}

fn mouse(kind: CGEventType, at: CGPoint) -> Result<(), String> {
    let event = CGEvent::new_mouse_event(None, kind, at, CGMouseButton::Left);
    if let Some(e) = &event {
        CGEvent::set_integer_value_field(Some(e), CGEventField::MouseEventClickState, 1);
    }
    post(event)
}

fn key(code: u16, down: bool, flags: CGEventFlags) -> Result<(), String> {
    let event = CGEvent::new_keyboard_event(None, code, down);
    if let Some(e) = &event {
        CGEvent::set_flags(Some(e), flags);
    }
    post(event)
}

fn open(args: &[&str]) -> Result<(), String> {
    let status = Command::new("/usr/bin/open")
        .args(args)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("open {args:?} failed: {status}"))
    }
}

impl Input for MacInput {
    /// Media keys are not key events: they are "system defined" events of subtype 8.
    fn media_key(&self, key: MediaKey) -> Result<(), String> {
        for state in [0xa, 0xb] {
            let data1 = (media_code(key) << 16) | (state << 8);
            let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
                NSEventType::SystemDefined,
                NSPoint::new(0.0, 0.0),
                NSEventModifierFlags((state << 8) as usize),
                0.0,
                0,
                None,
                8,
                data1,
                -1,
            )
            .and_then(|e| e.CGEvent())
            .ok_or("could not create the media key event")?;
            CGEvent::set_integer_value_field(
                Some(&event),
                CGEventField::EventSourceUserData,
                PEBBLE_MARK,
            );
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        }
        Ok(())
    }

    fn click(&self, x: f64, y: f64) -> Result<(), String> {
        let at = CGPoint::new(x, y);
        mouse(CGEventType::MouseMoved, at)?;
        sleep(Duration::from_millis(30));
        mouse(CGEventType::LeftMouseDown, at)?;
        sleep(Duration::from_millis(30));
        mouse(CGEventType::LeftMouseUp, at)
    }

    fn drag(&self, from: (f64, f64), to: (f64, f64)) -> Result<(), String> {
        let at = |t: f64| CGPoint::new(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        mouse(CGEventType::MouseMoved, at(0.0))?;
        sleep(Duration::from_millis(30));
        mouse(CGEventType::LeftMouseDown, at(0.0))?;
        // Apps select text only when they see the pointer move with the button held.
        for step in 1..=10 {
            sleep(Duration::from_millis(20));
            mouse(CGEventType::LeftMouseDragged, at(step as f64 / 10.0))?;
        }
        sleep(Duration::from_millis(30));
        mouse(CGEventType::LeftMouseUp, at(1.0))
    }

    fn type_text(&self, text: &str) -> Result<(), String> {
        // One character per event: terminals read only the first character of an event,
        // so "make dev" sent in one event arrived as "m".
        let mut buf = [0u16; 2];
        for ch in text.chars() {
            let chunk = ch.encode_utf16(&mut buf);
            for down in [true, false] {
                let event = CGEvent::new_keyboard_event(None, 0, down);
                if let Some(e) = &event {
                    unsafe {
                        CGEvent::keyboard_set_unicode_string(
                            Some(e),
                            chunk.len() as _,
                            chunk.as_ptr(),
                        )
                    };
                }
                post(event)?;
            }
            sleep(Duration::from_millis(4));
        }
        Ok(())
    }

    fn press(&self, keys: &[String]) -> Result<(), String> {
        let (main, mods) = keys.split_last().ok_or("no key")?;
        let mut flags = CGEventFlags::empty();
        for m in mods {
            flags |= modifier(m)
                .ok_or_else(|| format!("unknown modifier {m}"))?
                .0;
        }
        let code = keycode(main).ok_or_else(|| format!("no key code for {main}"))?;
        key(code, true, flags)?;
        sleep(Duration::from_millis(20));
        key(code, false, flags)
    }

    fn scroll(&self, dx: i32, dy: i32) -> Result<(), String> {
        post(CGEvent::new_scroll_wheel_event2(
            None,
            CGScrollEventUnit::Line,
            2,
            dy,
            dx,
            0,
        ))
    }

    fn open_app(&self, name: &str) -> Result<(), String> {
        open(&["-a", name])
    }

    fn installed_apps(&self) -> Vec<String> {
        let home = std::env::var("HOME").unwrap_or_default();
        let dirs = [
            "/Applications".to_string(),
            "/Applications/Utilities".into(),
            "/System/Applications".into(),
            "/System/Applications/Utilities".into(),
            "/System/Library/CoreServices".into(),
            format!("{home}/Applications"),
        ];
        let mut names: Vec<String> = dirs
            .iter()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flatten()
            .filter_map(|e| {
                e.ok()?
                    .file_name()
                    .to_str()?
                    .strip_suffix(".app")
                    .map(String::from)
            })
            .collect();
        names.sort();
        names.dedup();
        names
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        open(&[url])
    }

    fn release_all(&self) {
        for name in ["cmd", "shift", "option", "ctrl", "fn"] {
            let _ = key(
                modifier(name).expect("known modifier").1,
                false,
                CGEventFlags::empty(),
            );
        }
        let here = CGEvent::location(CGEvent::new(None).as_deref());
        let _ = mouse(CGEventType::LeftMouseUp, here);
    }

    fn screen_size(&self) -> (f64, f64) {
        let bounds = CGDisplayBounds(CGMainDisplayID());
        (bounds.size.width, bounds.size.height)
    }
}
