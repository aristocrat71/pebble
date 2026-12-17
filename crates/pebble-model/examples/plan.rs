//! Sends a request with Pebble's command prompt and prints the dry run of the reply.
//! Usage: cargo run -p pebble-model --example plan -- "open YouTube for me"

use pebble_core::command::{SYSTEM_PROMPT, describe, parse};
use pebble_model::{Message, ModelClient, ModelConfig};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let request = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "open YouTube for me".into());
    let client = ModelClient::new(&ModelConfig::default()).expect("local server");
    let body = client.body(&[
        Message::new("system", SYSTEM_PROMPT),
        Message::new("user", &request),
    ]);
    let reply = match client.chat(&body).await {
        Ok(r) => r,
        Err(e) => return println!("error: {e}"),
    };
    println!("reply ({} ms):\n{}\n", reply.ms, reply.text);
    let parsed = parse(&reply.text);
    for (_, cmd) in &parsed.commands {
        println!("dry run: {}", describe(cmd));
    }
    for (line, reason) in &parsed.errors {
        println!("skipped {line:?}: {reason}");
    }
}
