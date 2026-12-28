use std::sync::Mutex;
use std::time::Duration;

use pebble_platform::Media;
use pebble_platform::macos::MacMedia;

use tauri::{App, AppHandle, Emitter, Manager, PhysicalPosition};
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

/// Room above the stone in the avatar page, in points: the headphones and the
/// floating letters are drawn there, over the menu bar.
const ROOM_ABOVE: f64 = 24.0;
/// The stone's top edge sits this far below the menu bar.
const BELOW_MENU_BAR: f64 = 8.0;
const LOOK: Duration = Duration::from_millis(33);
/// Sound is checked once every this many pointer looks: about once a second.
const SOUND_EVERY: u32 = 30;

/// Puts the avatar at the top centre of the main display, under the notch.
pub fn place_avatar(app: &App) -> tauri::Result<()> {
    let window = app.get_webview_window("avatar").expect("avatar window");
    let Some(screen) = app.primary_monitor()? else {
        return Ok(());
    };
    let size = window.outer_size()?;
    let x = screen.position().x + (screen.size().width as i32 - size.width as i32) / 2;
    let lift = (BELOW_MENU_BAR - ROOM_ABOVE) * screen.scale_factor();
    window.set_position(PhysicalPosition::new(
        x,
        screen.work_area().position.y + lift as i32,
    ))
}

/// The stone and its note, in points from the avatar window's top left.
#[derive(Default)]
pub struct AvatarBox(Mutex<Option<Rect>>);

#[derive(Clone, Copy, serde::Deserialize)]
pub struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// The page sends this whenever the stone or its note change size.
#[tauri::command]
pub fn avatar_box(rect: Rect, held: tauri::State<AvatarBox>) {
    *held.0.lock().unwrap() = Some(rect);
}

/// The avatar window ignores the pointer, so it gets no hover events. This reads the
/// pointer instead and tells the page when it is over the stone or note, and if sound plays.
pub fn watch_pointer_and_sound(app: AppHandle) {
    std::thread::spawn(move || {
        let (mut over, mut tick) = (false, 0u32);
        loop {
            std::thread::sleep(LOOK);
            let now = is_over(&app);
            if now != over {
                over = now;
                let _ = app.emit_to("avatar", "hover", over);
            }
            tick += 1;
            if tick % SOUND_EVERY == 0 {
                let _ = app.emit_to("avatar", "media", MacMedia.playing());
            }
        }
    });
}

fn is_over(app: &AppHandle) -> bool {
    let (Ok(pointer), Some(window)) = (app.cursor_position(), app.get_webview_window("avatar"))
    else {
        return false;
    };
    let (Ok(at), Ok(scale)) = (window.outer_position(), window.scale_factor()) else {
        return false;
    };
    let Some(r) = *app.state::<AvatarBox>().0.lock().unwrap() else {
        return false;
    };
    let x = (pointer.x - f64::from(at.x)) / scale;
    let y = (pointer.y - f64::from(at.y)) / scale;
    x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
}
