mod bar;
mod shell;
mod windows;

use pebble_core::State;
use pebble_core::trace::prune;
use pebble_platform::macos::MacKeys;
use pebble_platform::{GlobalKeys, HotKey};
use shell::Shell;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Manager};

#[tauri::command]
fn current_state(shell: tauri::State<Shell>) -> State {
    shell.state()
}

fn on_key(app: &AppHandle, key: HotKey) {
    let shell = app.state::<Shell>();
    match key {
        // The avatar changes first, before any other work for the key starts.
        HotKey::ToggleListening => shell.set_state(app, shell.state().on_listen_key()),
        HotKey::OpenTextBar => bar::open(app),
    }
}

fn start_keys(app: &AppHandle) {
    let handle = app.clone();
    if let Err(e) = MacKeys.start(Box::new(move |key| on_key(&handle, key))) {
        app.state::<Shell>()
            .error(&format!("global keys not started: {e}"));
    }
}

fn make_tray(app: &App) -> tauri::Result<()> {
    let bar = MenuItem::with_id(app, "bar", "Open text bar", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Pebble", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&bar, &quit])?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().expect("app icon").clone())
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "bar" => bar::open(app),
            "quit" => app.exit(0),
            _ => {}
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
    app.manage(shell);
    make_tray(app)?;
    windows::make_panels(app)?;
    windows::follow_cursor(app.handle().clone());
    start_keys(app.handle());
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Tauri activates the app at launch by default, which steals the front.
        .activate_ignoring_other_apps(false)
        .plugin(tauri_nspanel::init())
        .invoke_handler(tauri::generate_handler![current_state, bar::submit_text])
        .setup(setup)
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
