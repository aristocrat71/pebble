use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::redirect::Policy;
use serde::Serialize;
use serde_json::{Value, json};
use url::Url;

use crate::{ModelConfig, ModelError, check_local};

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    pub role: String,
    /// A string, or a list of text and image parts.
    pub content: Value,
}

impl Message {
    pub fn new(role: &str, content: &str) -> Self {
        Self {
            role: role.into(),
            content: json!(content),
        }
    }

    /// Text with one JPEG image, as a base64 data URL.
    pub fn with_image(role: &str, text: &str, jpeg: &[u8]) -> Self {
        Self::image_message(role, text, jpeg, false)
    }

    /// Text and one JPEG image, the image first when `image_first`. Holo3.1 answers
    /// in prose, not tool calls, when the text comes first.
    pub fn image_message(role: &str, text: &str, jpeg: &[u8], image_first: bool) -> Self {
        let url = format!("data:image/jpeg;base64,{}", BASE64.encode(jpeg));
        let text = json!({ "type": "text", "text": text });
        let image = json!({ "type": "image_url", "image_url": { "url": url } });
        let content = match image_first {
            true => json!([image, text]),
            false => json!([text, image]),
        };
        Self {
            role: role.into(),
            content,
        }
    }
}

/// The body with every image data URL replaced by `name`, for the trace.
pub fn without_images(body: &Value, name: &str) -> Value {
    match body {
        Value::String(s) if s.starts_with("data:image/") => json!(name),
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| without_images(v, name)).collect())
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), without_images(v, name)))
                .collect(),
        ),
        other => other.clone(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub text: String,
    pub prompt_tokens: Option<u64>,
    pub reply_tokens: Option<u64>,
    pub ms: u64,
}

pub struct ModelClient {
    endpoint: Url,
    model: String,
    thinking: bool,
    tools: Option<Value>,
    http: reqwest::Client,
}

impl ModelClient {
    pub fn new(config: &ModelConfig) -> Result<Self, ModelError> {
        check_local(&config.base_url)?;
        let endpoint = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
        let endpoint = check_local(&endpoint)?;
        // No proxy and no redirects: a system proxy or a redirect could send the
        // request off this machine.
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|e| ModelError::ServerDown(e.to_string()))?;
        Ok(Self {
            endpoint,
            model: config.model.clone(),
            thinking: config.thinking,
            tools: config.dialect.tools(),
            http,
        })
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// The request body, built separately so the trace can record exactly what is sent.
    pub fn body(&self, messages: &[Message]) -> Value {
        // Temperature 0: the same screen and request should give the same commands.
        let mut body = json!({
            "model": self.model,
            "messages": messages,
            "stream": false,
            "temperature": 0,
        });
        if !self.thinking {
            body["reasoning_effort"] = json!("none");
        }
        if let Some(tools) = &self.tools {
            body["tools"] = tools.clone();
        }
        body
    }

    /// A body without tools, for a plain question such as the completion check.
    pub fn question_body(&self, messages: &[Message]) -> Value {
        let mut body = self.body(messages);
        if let Some(obj) = body.as_object_mut() {
            obj.remove("tools");
        }
        body
    }

    pub async fn chat(&self, body: &Value) -> Result<Reply, ModelError> {
        let start = Instant::now();
        let resp = self
            .http
            .post(self.endpoint.clone())
            .json(body)
            .send()
            .await
            .map_err(classify)?;
        let status = resp.status();
        let text = resp.text().await.map_err(classify)?;
        if !status.is_success() {
            return Err(ModelError::Http(status.as_u16(), text));
        }
        parse_reply(&text, start.elapsed())
    }
}

fn classify(e: reqwest::Error) -> ModelError {
    if e.is_timeout() {
        ModelError::Timeout
    } else {
        ModelError::ServerDown(e.to_string())
    }
}

pub fn parse_reply(text: &str, elapsed: Duration) -> Result<Reply, ModelError> {
    let v: Value = serde_json::from_str(text).map_err(|e| ModelError::BadReply(e.to_string()))?;
    let message = &v["choices"][0]["message"];
    let calls = message["tool_calls"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut text = match message["content"].as_str() {
        Some(c) => c.to_string(),
        None if !calls.is_empty() => String::new(),
        None => return Err(ModelError::BadReply("no choices[0].message.content".into())),
    };
    // Each call goes into the text in Mage's form, so one parser reads both and the trace keeps it.
    for call in calls {
        let f = &call["function"];
        let args = match &f["arguments"] {
            Value::String(s) => serde_json::from_str(s).unwrap_or(json!(s)),
            other => other.clone(),
        };
        let call = json!({"name": f["name"], "arguments": args});
        text.push_str(&format!("\n<tool_call>\n{call}\n</tool_call>"));
    }
    Ok(Reply {
        text: text.trim().to_string(),
        prompt_tokens: v["usage"]["prompt_tokens"].as_u64(),
        reply_tokens: v["usage"]["completion_tokens"].as_u64(),
        ms: elapsed.as_millis() as u64,
    })
}
