use std::time::Duration;

use tauri::{App, AppHandle, Manager, PhysicalPosition};
use tauri_nspanel::{CollectionBehavior, PanelLevel, StyleMask, WebviewWindowExt, tauri_panel};

tauri_panel! {
    panel!(BarPanel {
        config: {
            can_become_key_window: true,
            is_floating_panel: true
        }
    })
    panel!(OverlayPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
    panel!(AvatarPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

const AVATAR_OFFSET: f64 = 18.0;

/// Turns the avatar and the text bar into nonactivating panels, so neither one
/// takes the front away from the user's app. See NOTES.md, step 0.
pub fn make_panels(app: &App) -> tauri::Result<()> {
    let behavior = CollectionBehavior::new()
        .can_join_all_spaces()
        .full_screen_auxiliary()
        .into();

    let bar = app
        .get_webview_window("bar")
        .expect("bar window")
        .to_panel::<BarPanel>()?;
    bar.set_level(PanelLevel::Floating.value());
    bar.set_style_mask(StyleMask::empty().nonactivating_panel().into())
        .map_err(err)?;
    bar.set_collection_behavior(behavior);

    let window = app.get_webview_window("avatar").expect("avatar window");
    window.set_ignore_cursor_events(true)?;
    let avatar = window.to_panel::<AvatarPanel>()?;
    avatar.set_level(PanelLevel::Status.value());
    avatar
        .set_style_mask(StyleMask::empty().nonactivating_panel().into())
        .map_err(err)?;
    avatar.set_collection_behavior(behavior);
    avatar.order_front_regardless();
    Ok(())
}

/// Makes a click-through panel that floats over every app and never takes the front.
pub fn make_overlay(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.set_ignore_cursor_events(true)?;
    let panel = window.to_panel::<OverlayPanel>()?;
    panel.set_level(PanelLevel::Status.value());
    panel
        .set_style_mask(StyleMask::empty().nonactivating_panel().into())
        .map_err(err)?;
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .can_join_all_spaces()
            .full_screen_auxiliary()
            .into(),
    );
    panel.order_front_regardless();
    Ok(())
}

fn err(e: impl std::fmt::Debug) -> tauri::Error {
    std::io::Error::other(format!("{e:?}")).into()
}

/// Moves the avatar next to the cursor about 60 times a second.
pub fn follow_cursor(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = PhysicalPosition::new(f64::NAN, f64::NAN);
        loop {
            std::thread::sleep(Duration::from_millis(16));
            let Ok(pos) = app.cursor_position() else {
                continue;
            };
            if pos == last {
                continue;
            }
            last = pos;
            if let Some(avatar) = app.get_webview_window("avatar") {
                let scale = avatar.scale_factor().unwrap_or(1.0);
                let offset = AVATAR_OFFSET * scale;
                let _ = avatar.set_position(PhysicalPosition::new(pos.x + offset, pos.y + offset));
            }
        }
    });
}
