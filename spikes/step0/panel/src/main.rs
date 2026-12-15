use std::time::Duration;

use objc2_app_kit::{NSApplication, NSWorkspace};
use tauri::{AppHandle, Manager};
use tauri_nspanel::{
    CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt, tauri_panel,
};

tauri_panel! {
    panel!(TextBar {
        config: {
            can_become_key_window: true,
            is_floating_panel: true
        }
    })
}

fn front_app() -> String {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|a| a.localizedName())
        .map(|n| n.to_string())
        .unwrap_or_default()
}

#[tauri::command]
fn submit(app: AppHandle, text: Option<String>) {
    match text {
        Some(t) => println!("submitted: {t:?}"),
        None => println!("cancelled"),
    }
    if let Ok(panel) = app.get_webview_panel("bar") {
        panel.hide();
    }
    println!("front app after close: {}", front_app());
}

fn report(app: &AppHandle, before: &str) {
    let mtm = MainThreadMarker::new().expect("main thread");
    let panel = app.get_webview_panel("bar").expect("panel");
    println!("front app before: {before}");
    println!("front app now:    {}", front_app());
    println!(
        "pebble active:    {}",
        NSApplication::sharedApplication(mtm).isActive()
    );
    println!("panel is key:     {}", panel.as_panel().isKeyWindow());
    if std::env::var("AUTO_HIDE").is_ok() {
        panel.hide();
        println!(
            "after hide: front={} key={}",
            front_app(),
            panel.as_panel().isKeyWindow()
        );
    }
}

fn main() {
    let before = front_app();
    tauri::Builder::default()
        // Tauri activates the app at launch by default, which steals focus.
        .activate_ignoring_other_apps(false)
        .plugin(tauri_nspanel::init())
        .invoke_handler(tauri::generate_handler![submit])
        .setup(move |app| {
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let window = app.get_webview_window("bar").expect("bar window");
            let panel = window.to_panel::<TextBar>()?;
            panel.set_level(PanelLevel::Floating.value());
            // A nonactivating panel can take typing without making Pebble the active app.
            panel.set_style_mask(StyleMask::empty().nonactivating_panel().into())?;
            panel.set_collection_behavior(
                CollectionBehavior::new()
                    .full_screen_auxiliary()
                    .can_join_all_spaces()
                    .into(),
            );

            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(1));
                let h = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    println!(
                        "before show: front={} active={}",
                        front_app(),
                        NSApplication::sharedApplication(MainThreadMarker::new().unwrap())
                            .isActive()
                    );
                    h.get_webview_panel("bar")
                        .expect("panel")
                        .show_and_make_key();
                });
                std::thread::sleep(Duration::from_secs(1));
                let h = handle.clone();
                let _ = handle.run_on_main_thread(move || report(&h, &before));
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tauri app");
}
