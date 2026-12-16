use pebble_platform::Memory;
use pebble_platform::macos::MacMemory;

fn main() {
    println!("this process: {} MB", MacMemory.pebble_mb());
    println!("model server: {} MB", MacMemory.model_server_mb());
}
