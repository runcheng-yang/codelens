use crate::error::{AppError, AppResult};
use crate::settings::ModelId;
use futures::StreamExt;
use serde::{Deserialize, Serialize};

pub mod orchestrator;
pub mod prompts;

#[derive(Debug, Clone, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".into(),
            content: content.into(),
        }
    }
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".into(),
            content: content.into(),
        }
    }
}

#[derive(Debug, Serialize)]
struct ChatReq<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct ChatRespNonStream {
    choices: Vec<ChoiceNonStream>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
struct ChoiceNonStream {
    message: ChatMessageOut,
}

#[derive(Debug, Deserialize)]
struct ChatMessageOut {
    content: Option<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct StreamChunk {
    choices: Vec<StreamChoice>,
}

#[derive(Debug, Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
}

#[derive(Debug, Deserialize, Default)]
struct StreamDelta {
    #[serde(default)]
    content: Option<String>,
}

pub struct DeepSeekClient {
    pub http: reqwest::Client,
    pub base_url: String,
    pub api_key: String,
}

impl DeepSeekClient {
    pub fn new(http: reqwest::Client, base_url: String, api_key: String) -> Self {
        Self {
            http,
            base_url,
            api_key,
        }
    }

    fn endpoint(&self) -> String {
        let base = self.base_url.trim_end_matches('/');
        format!("{base}/chat/completions")
    }

    pub async fn complete(
        &self,
        model: ModelId,
        messages: &[ChatMessage],
        json_mode: bool,
        max_tokens: Option<u32>,
    ) -> AppResult<(String, Option<Usage>)> {
        let req = ChatReq {
            model: model.api_name(),
            messages,
            temperature: Some(0.2),
            stream: false,
            response_format: if json_mode {
                Some(serde_json::json!({ "type": "json_object" }))
            } else {
                None
            },
            max_tokens,
        };

        let resp = self
            .http
            .post(self.endpoint())
            .bearer_auth(&self.api_key)
            .json(&req)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Ai(format!("DeepSeek {}: {}", status, text)));
        }
        let parsed: ChatRespNonStream = resp.json().await?;
        let content = parsed
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .unwrap_or_default();
        Ok((content, parsed.usage))
    }

    pub async fn complete_stream<F>(
        &self,
        model: ModelId,
        messages: &[ChatMessage],
        mut on_chunk: F,
    ) -> AppResult<()>
    where
        F: FnMut(&str) + Send,
    {
        let req = ChatReq {
            model: model.api_name(),
            messages,
            temperature: Some(0.3),
            stream: true,
            response_format: None,
            max_tokens: None,
        };
        let resp = self
            .http
            .post(self.endpoint())
            .bearer_auth(&self.api_key)
            .json(&req)
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Ai(format!("DeepSeek {}: {}", status, text)));
        }
        let mut stream = resp.bytes_stream();
        let mut buf = String::new();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            buf.push_str(&String::from_utf8_lossy(&bytes));
            // process complete SSE events
            while let Some(idx) = buf.find("\n\n") {
                let event = buf[..idx].to_string();
                buf.drain(..idx + 2);
                for line in event.lines() {
                    if let Some(rest) = line.strip_prefix("data: ") {
                        let data = rest.trim();
                        if data == "[DONE]" {
                            return Ok(());
                        }
                        if data.is_empty() {
                            continue;
                        }
                        match serde_json::from_str::<StreamChunk>(data) {
                            Ok(c) => {
                                for ch in c.choices {
                                    if let Some(content) = ch.delta.content {
                                        if !content.is_empty() {
                                            on_chunk(&content);
                                        }
                                    }
                                }
                            }
                            Err(_) => {
                                // ignore unrecognized lines
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Rough token estimate: count utf-8 characters and apply a multiplier.
/// English ~4 chars/token, Chinese ~1.5 chars/token; we use 2.5 as a middle.
pub fn estimate_tokens(text: &str) -> u32 {
    let chars = text.chars().count() as f32;
    (chars / 2.5).ceil() as u32
}

/// Slice text by token budget. Returns head (and tail when too long).
pub fn budget_slice(text: &str, max_tokens: u32) -> String {
    if estimate_tokens(text) <= max_tokens {
        return text.to_string();
    }
    let max_chars = (max_tokens as f32 * 2.5) as usize;
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return text.to_string();
    }
    let half = max_chars / 2 - 50;
    let head: String = chars.iter().take(half).collect();
    let tail: String = chars
        .iter()
        .skip(chars.len() - half)
        .collect::<String>();
    format!("{head}\n\n/* ...省略中段... */\n\n{tail}")
}
