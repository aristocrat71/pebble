use std::time::Duration;

use pebble_model::{Message, ModelClient, ModelConfig, ModelError, parse_reply};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const REPLY: &str = r#"{"choices":[{"message":{"role":"assistant","content":"Hi"}}],
    "usage":{"prompt_tokens":12,"completion_tokens":3}}"#;

/// A one-shot local server that waits `delay`, then answers with `body`.
async fn fake_server(body: &'static str, delay: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut buf = vec![0; 64 * 1024];
        let _ = sock.read(&mut buf).await;
        tokio::time::sleep(delay).await;
        let resp = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        );
        let _ = sock.write_all(resp.as_bytes()).await;
    });
    format!("http://{addr}/v1")
}

fn config(base_url: String, timeout_secs: u64) -> ModelConfig {
    ModelConfig {
        base_url,
        timeout_secs,
        ..ModelConfig::default()
    }
}

#[tokio::test]
async fn chat_returns_text_tokens_and_time() {
    let url = fake_server(REPLY, Duration::ZERO).await;
    let client = ModelClient::new(&config(url, 5)).unwrap();
    let reply = client
        .chat(&client.body(&[Message::new("user", "hello")]))
        .await
        .unwrap();
    assert_eq!(reply.text, "Hi");
    assert_eq!(
        (reply.prompt_tokens, reply.reply_tokens),
        (Some(12), Some(3))
    );
}

#[tokio::test]
async fn slow_server_times_out() {
    let url = fake_server(REPLY, Duration::from_secs(3)).await;
    let client = ModelClient::new(&config(url, 1)).unwrap();
    let err = client.chat(&client.body(&[])).await.unwrap_err();
    assert_eq!(err, ModelError::Timeout);
}

#[tokio::test]
async fn stopped_server_is_reported_as_down() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    drop(listener);
    let client = ModelClient::new(&config(url, 5)).unwrap();
    let err = client.chat(&client.body(&[])).await.unwrap_err();
    assert!(matches!(err, ModelError::ServerDown(_)), "{err:?}");
}

#[test]
fn remote_server_is_refused() {
    let err = ModelClient::new(&config("http://example.com/v1".into(), 5))
        .err()
        .unwrap();
    assert!(matches!(err, ModelError::NotLocal(_)));
}

#[test]
fn reply_without_content_is_bad() {
    let err = parse_reply(r#"{"choices":[]}"#, Duration::ZERO).unwrap_err();
    assert!(matches!(err, ModelError::BadReply(_)));
}

#[test]
fn images_go_as_data_urls_and_leave_the_trace_as_file_names() {
    use pebble_model::without_images;
    let msg = Message::new("user", "hi");
    let img = Message::with_image("user", "what is this?", &[0xFF, 0xD8, 0xFF]);
    let client = ModelClient::new(&ModelConfig::default()).unwrap();
    let body = client.body(&[msg, img]);
    let url = body["messages"][1]["content"][1]["image_url"]["url"]
        .as_str()
        .unwrap();
    assert_eq!(url, "data:image/jpeg;base64,/9j/");
    let traced = without_images(&body, "frames/step-001.jpg");
    assert_eq!(
        traced["messages"][1]["content"][1]["image_url"]["url"],
        "frames/step-001.jpg"
    );
    assert_eq!(traced["messages"][0]["content"], "hi");
}

#[test]
fn thinking_is_off_unless_the_setting_turns_it_on() {
    let off = ModelClient::new(&ModelConfig::default()).unwrap();
    assert_eq!(off.body(&[])["reasoning_effort"], "none");
    assert_eq!(off.body(&[])["temperature"], 0);
    let on = ModelClient::new(&ModelConfig {
        thinking: true,
        ..ModelConfig::default()
    })
    .unwrap();
    assert!(on.body(&[]).get("reasoning_effort").is_none());
}

#[test]
fn tool_calls_are_written_into_the_reply_text() {
    let body = r#"{"choices":[{"message":{"content":null,"tool_calls":[
        {"type":"function","function":{"name":"open_app","arguments":"{\"name\":\"Notes\"}"}},
        {"type":"function","function":{"name":"done","arguments":{}}}]}}]}"#;
    let reply = parse_reply(body, Duration::ZERO).unwrap();
    let calls: Vec<&str> = reply.text.lines().filter(|l| l.starts_with('{')).collect();
    assert_eq!(
        calls[0],
        r#"{"name":"open_app","arguments":{"name":"Notes"}}"#
    );
    assert_eq!(calls[1], r#"{"name":"done","arguments":{}}"#);
}

#[test]
fn only_the_tools_dialect_sends_tools() {
    let mut config = ModelConfig::default();
    let msgs = [Message::new("user", "hi")];
    assert!(
        ModelClient::new(&config)
            .unwrap()
            .body(&msgs)
            .get("tools")
            .is_none()
    );
    config.dialect = pebble_core::command::Dialect::Tools;
    let client = ModelClient::new(&config).unwrap();
    assert!(client.body(&msgs)["tools"].is_array());
    assert!(client.question_body(&msgs).get("tools").is_none());
}

#[test]
fn the_image_can_come_first() {
    let m = Message::image_message("user", "Task: x", &[1, 2], true);
    assert_eq!(m.content[0]["type"], "image_url");
    assert_eq!(m.content[1]["text"], "Task: x");
    let m = Message::with_image("user", "Task: x", &[1, 2]);
    assert_eq!(m.content[0]["type"], "text");
}
