use pebble_platform::macos::MacPermissions;
use pebble_platform::{Permission, Permissions};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::shell::Shell;

#[derive(Serialize)]
pub struct Row {
    permission: Permission,
    granted: bool,
}

#[tauri::command]
pub fn permissions() -> Vec<Row> {
    Permission::ALL
        .iter()
        .map(|&p| Row {
            permission: p,
            granted: MacPermissions.granted(p),
        })
        .collect()
}

#[tauri::command]
pub fn grant_permission(permission: Permission) {
    MacPermissions.grant(permission);
}

/// The page calls this when every permission is allowed.
#[tauri::command]
pub fn close_setup(app: AppHandle) {
    if let Some(window) = app.get_webview_window("setup") {
        let _ = window.hide();
    }
}

/// Shows the permission window if any permission is missing.
pub fn show_if_needed(app: &AppHandle) {
    let missing: Vec<_> = Permission::ALL
        .into_iter()
        .filter(|&p| !MacPermissions.granted(p))
        .collect();
    if missing.is_empty() {
        return;
    }
    app.state::<Shell>()
        .info(&format!("missing permissions: {missing:?}"));
    show(app);
}

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("setup") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}
