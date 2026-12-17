//! Asks the local model one question with the default settings and prints the reply.
//! Usage: cargo run -p pebble-model --example ask -- "your question" [model]

use pebble_model::{Message, ModelClient, ModelConfig};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let question = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "What is the capital of France?".into());
    let mut config = ModelConfig::default();
    if let Some(model) = std::env::args().nth(2) {
        config.model = model;
    }
    let client = ModelClient::new(&config).expect("local server");
    let body = client.body(&[Message::new("user", &question)]);
    match client.chat(&body).await {
        Ok(r) => println!(
            "{}\n[{} ms, {:?} prompt tokens, {:?} reply tokens]",
            r.text, r.ms, r.prompt_tokens, r.reply_tokens
        ),
        Err(e) => println!("error: {e}"),
    }
}
