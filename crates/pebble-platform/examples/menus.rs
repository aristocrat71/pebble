//! Prints an app's menu item titles and how long reading them took:
//! `cargo run -p pebble-platform --example menus -- PID`. Needs Accessibility.
use pebble_platform::Elements;
use pebble_platform::macos::MacElements;

fn main() {
    let pid: i32 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .expect("give a PID");
    let start = std::time::Instant::now();
    let found = MacElements.menu_items(pid);
    for title in &found {
        println!("{title}");
    }
    println!(
        "{} items in {} ms",
        found.len(),
        start.elapsed().as_millis()
    );
}
