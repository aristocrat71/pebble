use std::time::{Duration, Instant};

use reqwest::redirect::Policy;
use serde::Serialize;
use serde_json::{Value, json};
use url::Url;

use crate::{ModelConfig, ModelError, check_local};

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn new(role: &str, content: &str) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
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
            http,
        })
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// The request body, built separately so the trace can record exactly what is sent.
    pub fn body(&self, messages: &[Message]) -> Value {
        json!({ "model": self.model, "messages": messages, "stream": false })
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
    let content = v["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| ModelError::BadReply("no choices[0].message.content".into()))?;
    Ok(Reply {
        text: content.to_string(),
        prompt_tokens: v["usage"]["prompt_tokens"].as_u64(),
        reply_tokens: v["usage"]["completion_tokens"].as_u64(),
        ms: elapsed.as_millis() as u64,
    })
}
