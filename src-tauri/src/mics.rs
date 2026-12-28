//! The tray's Microphone menu: the default input, then every input macOS offers now.

use std::sync::Mutex;

use tauri::menu::{CheckMenuItem, Submenu};
use tauri::{AppHandle, Manager, Wry};

use crate::shell::Shell;
use crate::voice;

/// Menu ids start with this, then the input's name. The default input has no name.
pub const PREFIX: &str = "mic:";

pub struct MicMenu {
    menu: Submenu<Wry>,
    checks: Mutex<Vec<CheckMenuItem<Wry>>>,
}

pub fn make(app: &AppHandle) -> tauri::Result<Submenu<Wry>> {
    let menu = Submenu::new(app, "Microphone", true)?;
    app.manage(MicMenu {
        menu: menu.clone(),
        checks: Mutex::new(Vec::new()),
    });
    refresh(app);
    Ok(menu)
}

/// Lists the inputs again, so earbuds connected since the last look show up.
pub fn refresh(app: &AppHandle) {
    let held = app.state::<MicMenu>();
    let chosen = voice::chosen_mic(app);
    let names = pebble_speech::input_names();
    let mut items = vec![(String::new(), "Default (System Settings)".to_string())];
    items.extend(names.iter().map(|n| (n.clone(), n.clone())));
    // A picked input that is not connected stays listed, so the tick still shows the choice.
    if let Some(gone) = chosen.as_ref().filter(|c| !names.contains(c)) {
        items.push((gone.clone(), format!("{gone} (not connected)")));
    }
    let mut checks = held.checks.lock().unwrap();
    for old in checks.drain(..) {
        let _ = held.menu.remove(&old);
    }
    for (name, label) in items {
        let on = chosen.as_deref().unwrap_or("") == name;
        let id = format!("{PREFIX}{name}");
        if let Ok(item) = CheckMenuItem::with_id(app, id, label, true, on, None::<&str>) {
            let _ = held.menu.append(&item);
            checks.push(item);
        }
    }
}

/// Handles a pick from the menu. False if the id is not one of this menu's.
pub fn choose(app: &AppHandle, id: &str) -> bool {
    let Some(name) = id.strip_prefix(PREFIX) else {
        return false;
    };
    let name = (!name.is_empty()).then(|| name.to_string());
    let value = name
        .clone()
        .map_or(serde_json::Value::Null, serde_json::Value::from);
    app.state::<Shell>().save_setting("microphone", value);
    voice::use_mic(app, name);
    refresh(app);
    true
}
