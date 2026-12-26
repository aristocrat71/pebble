//! Prints a browser's open tabs in every window and how long reading them took:
//! `cargo run -p pebble-platform --example tabs -- PID`. Needs Accessibility.
use pebble_platform::Elements;
use pebble_platform::macos::MacElements;

fn main() {
    let pid: i32 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .expect("give a PID");
    let start = std::time::Instant::now();
    let tabs = MacElements.tabs(pid);
    for (n, title) in tabs.iter().enumerate() {
        println!("{}  {}", n + 1, title.shown());
    }
    println!("{} tabs in {} ms", tabs.len(), start.elapsed().as_millis());
}
