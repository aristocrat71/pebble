mod agent;
mod bar;
mod control;
mod live;
mod mics;
mod settings;
mod setup;
mod shell;
mod trail;
mod voice;
mod windows;

use pebble_core::State;
use pebble_core::runner::Answer;
use pebble_core::trace::prune;
use pebble_platform::macos::MacKeys;
use pebble_platform::{GlobalKeys, HotKey};
use settings::Gradient;
use shell::Shell;
use std::sync::atomic::Ordering;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager};

#[tauri::command]
fn current_state(shell: tauri::State<Shell>) -> State {
    shell.state()
}

#[tauri::command]
fn avatar_gradient(shell: tauri::State<Shell>) -> settings::Gradient {
    shell.gradient()
}

fn on_key(app: &AppHandle, key: HotKey) {
    // Any key Pebble handles wakes the avatar if it is asleep.
    let _ = app.emit_to("avatar", "activity", ());
    let shell = app.state::<Shell>();
    match key {
        // The avatar changes first, before any other work for the key starts.
        HotKey::ToggleListening if shell.state() == State::Asking => {
            shell.run.answer(Answer::Yes);
        }
        HotKey::ToggleListening if voice::is_listening(app) => voice::stop(app),
        HotKey::ToggleListening => voice::start(app),
        // Keys arrive on the tap's thread, and AppKit windows may only change on the main one.
        HotKey::OpenTextBar => {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || bar::toggle(&handle));
        }
        HotKey::Escape => {
            // Esc twice also stops listening, so it ends everything Pebble is doing.
            if shell.run.escape() {
                shell.info("stop key pressed");
                voice::stop(app);
            }
        }
        HotKey::UserInput => shell.run.user_moved(),
    }
}

fn start_keys(app: &AppHandle) {
    let handle = app.clone();
    let shell = app.state::<Shell>();
    match MacKeys.start(Box::new(move |key| on_key(&handle, key))) {
        // Acting needs this: without the tap there is no Esc-twice stop key.
        Ok(()) => shell.keys_ok.store(true, Ordering::SeqCst),
        Err(e) => shell.error(&format!("global keys not started: {e}")),
    }
}

/// macOS flips the check mark before this runs, so it holds the wanted state.
fn toggle_trail(app: &AppHandle, item: &CheckMenuItem<tauri::Wry>) {
    let shown = item.is_checked().and_then(|on| trail::show(app, on));
    if let Err(e) = shown {
        app.state::<Shell>().error(&format!("debug trail: {e}"));
        let _ = item.set_checked(false);
    }
}

type Check = CheckMenuItem<tauri::Wry>;

/// A submenu of items where only one is ticked: `(id, label, ticked)` each.
fn choices(
    app: &App,
    title: &str,
    items: impl Iterator<Item = (String, String, bool)>,
) -> tauri::Result<(Submenu<tauri::Wry>, Vec<Check>)> {
    let checks = items
        .map(|(id, label, on)| CheckMenuItem::with_id(app, id, label, true, on, None::<&str>))
        .collect::<tauri::Result<Vec<_>>>()?;
    let items: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = checks
        .iter()
        .map(|c| c as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
        .collect();
    Ok((Submenu::with_items(app, title, true, &items)?, checks))
}

fn tick(checks: &[Check], id: &str) {
    for c in checks {
        let _ = c.set_checked(c.id().as_ref() == id);
    }
}

fn make_tray(app: &App) -> tauri::Result<()> {
    let bar = MenuItem::with_id(app, "bar", "Open text bar", true, None::<&str>)?;
    let perms = MenuItem::with_id(app, "setup", "Permissions…", true, None::<&str>)?;
    let trail = CheckMenuItem::with_id(app, "trail", "Debug trail", true, false, None::<&str>)?;
    let now = app.state::<Shell>().gradient();
    let (colour, colours) = choices(
        app,
        "Avatar colour",
        Gradient::ALL.iter().map(|g| {
            let label = format!("{}{}", g.name()[..1].to_uppercase(), &g.name()[1..]);
            (g.name().to_string(), label, *g == now)
        }),
    )?;
    let mic = mics::make(app.handle())?;
    let quit = MenuItem::with_id(app, "quit", "Quit Pebble", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&bar, &perms, &trail, &colour, &mic, &quit])?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().expect("app icon").clone())
        .menu(&menu)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Enter { .. } = event {
                mics::refresh(tray.app_handle());
            }
        })
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "bar" => bar::open(app),
            "setup" => setup::show(app),
            "trail" => toggle_trail(app, &trail),
            "quit" => app.exit(0),
            id if mics::choose(app, id) => {}
            id => {
                if let Some(g) = Gradient::ALL.into_iter().find(|g| g.name() == id) {
                    app.state::<Shell>().set_gradient(app, g);
                    tick(&colours, id);
                }
            }
        })
        .build(app)?;
    Ok(())
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    let shell = Shell::new(&app.path().home_dir()?);
    shell.info("pebble started");
    if let Err(e) = prune(&shell.runs, &shell.limits, chrono::Utc::now()) {
        shell.error(&format!("prune failed: {e}"));
    }
    let mic = shell.settings.microphone.clone();
    app.manage(voice::Voice::new(&shell.settings.speech_model, mic));
    app.manage(shell);
    app.manage(windows::AvatarBox::default());
    let handle = app.handle().clone();
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        handle.state::<Shell>().error(&format!("panic: {info}"));
        default_hook(info);
    }));
    make_tray(app)?;
    windows::make_panels(app)?;
    windows::place_avatar(app)?;
    windows::watch_pointer_and_sound(app.handle().clone());
    start_keys(app.handle());
    setup::show_if_needed(app.handle());
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Tauri activates the app at launch by default, which steals the front.
        .activate_ignoring_other_apps(false)
        .plugin(tauri_nspanel::init())
        .invoke_handler(tauri::generate_handler![
            current_state,
            windows::avatar_box,
            avatar_gradient,
            bar::submit_text,
            setup::permissions,
            setup::grant_permission,
            setup::close_setup
        ])
        .setup(setup)
        .on_window_event(|window, event| {
            // Hide the permission window instead of closing it, so the tray can reopen it.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "setup" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                voice::unload(app);
            }
        });
}
