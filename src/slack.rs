use std::sync::Arc;
use tokio::sync::RwLock;
use serde::Deserialize;

use crate::brain::Model;
use crate::keywords;
use crate::words;

/// Slack event envelope for Socket Mode.
#[derive(Debug, Deserialize)]
pub struct SocketEnvelope {
    #[serde(rename = "type")]
    pub envelope_type: String,
    pub envelope_id: Option<String>,
    pub payload: Option<EventPayload>,
}

#[derive(Debug, Deserialize)]
pub struct EventPayload {
    pub event: Option<SlackEvent>,
}

#[derive(Debug, Deserialize)]
pub struct SlackEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub text: Option<String>,
    pub channel: Option<String>,
    pub user: Option<String>,
    pub bot_id: Option<String>,
    pub thread_ts: Option<String>,
    pub ts: Option<String>,
}

pub struct SlackBot {
    pub app_token: String,
    pub bot_token: String,
    pub bot_user_id: Option<String>,
    pub model: Arc<RwLock<Model>>,
}

impl SlackBot {
    pub fn new(app_token: String, bot_token: String, model: Arc<RwLock<Model>>) -> Self {
        Self {
            app_token,
            bot_token,
            bot_user_id: None,
            model,
        }
    }

    /// Fetch the bot's own user ID via auth.test.
    pub async fn identify_self(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let client = reqwest::Client::new();
        let resp: serde_json::Value = client
            .post("https://slack.com/api/auth.test")
            .bearer_auth(&self.bot_token)
            .send()
            .await?
            .json()
            .await?;

        if let Some(user_id) = resp.get("user_id").and_then(|v| v.as_str()) {
            self.bot_user_id = Some(user_id.to_string());
            tracing::info!("Bot user ID: {}", user_id);
        }
        Ok(())
    }

    /// Get a WebSocket URL for Socket Mode.
    async fn get_ws_url(&self) -> Result<String, Box<dyn std::error::Error>> {
        let client = reqwest::Client::new();
        let resp: serde_json::Value = client
            .post("https://slack.com/api/apps.connections.open")
            .bearer_auth(&self.app_token)
            .send()
            .await?
            .json()
            .await?;

        let url = resp
            .get("url")
            .and_then(|v| v.as_str())
            .ok_or("No WebSocket URL in response")?
            .to_string();
        Ok(url)
    }

    /// Run the Socket Mode event loop.
    pub async fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        use tokio_tungstenite::tungstenite::Message;
        use futures_util::{StreamExt, SinkExt};

        self.identify_self().await?;

        loop {
            let ws_url = match self.get_ws_url().await {
                Ok(url) => url,
                Err(e) => {
                    tracing::error!("Failed to get WebSocket URL: {}", e);
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    continue;
                }
            };

            tracing::info!("Connecting to Slack Socket Mode...");
            let (ws_stream, _) = match tokio_tungstenite::connect_async(&ws_url).await {
                Ok(s) => s,
                Err(e) => {
                    tracing::error!("WebSocket connect failed: {}", e);
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    continue;
                }
            };
            tracing::info!("Connected to Slack Socket Mode");

            let (mut write, mut read) = ws_stream.split();

            while let Some(msg) = read.next().await {
                let msg = match msg {
                    Ok(m) => m,
                    Err(e) => {
                        tracing::error!("WebSocket read error: {}", e);
                        break;
                    }
                };

                let text = match msg {
                    Message::Text(t) => t,
                    Message::Ping(data) => {
                        let _ = write.send(Message::Pong(data)).await;
                        continue;
                    }
                    Message::Close(_) => {
                        tracing::info!("WebSocket closed by server");
                        break;
                    }
                    _ => continue,
                };

                let envelope: SocketEnvelope = match serde_json::from_str(&text) {
                    Ok(e) => e,
                    Err(_) => continue,
                };

                // Acknowledge the envelope
                if let Some(ref envelope_id) = envelope.envelope_id {
                    let ack = serde_json::json!({ "envelope_id": envelope_id });
                    let _ = write.send(Message::Text(ack.to_string().into())).await;
                }

                // Handle events_api type
                if envelope.envelope_type == "events_api" {
                    if let Some(payload) = &envelope.payload {
                        if let Some(event) = &payload.event {
                            self.handle_event(event).await;
                        }
                    }
                }
            }

            tracing::info!("Reconnecting in 2 seconds...");
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    }

    /// Handle a single Slack event.
    async fn handle_event(&self, event: &SlackEvent) {
        // Ignore bot messages
        if event.bot_id.is_some() {
            return;
        }

        let text = match &event.text {
            Some(t) => t.clone(),
            None => return,
        };

        let channel = match &event.channel {
            Some(c) => c.clone(),
            None => return,
        };

        let is_mention = event.event_type == "app_mention";
        let is_dm = event.event_type == "message"
            && channel.starts_with('D'); // DM channels start with D

        // Learn from plain messages only — skip mentions, code blocks, and quotes
        let should_learn = !is_mention
            && !is_dm
            && !text.contains("<@")
            && !text.contains("```")
            && !text.starts_with("&gt;"); // Slack encodes > as &gt;
        if should_learn {
            let upper = words::upper(&text);
            let word_list = words::make_words(&upper);
            if !word_list.is_empty() {
                let mut model = self.model.write().await;
                model.learn(&word_list);
            }
        }

        // Only reply to mentions and DMs
        if !is_mention && !is_dm {
            return;
        }

        let reply = {
            let cleaned = self.strip_mention(&text);
            let upper = words::upper(&cleaned);
            let word_list = words::make_words(&upper);

            let mut model = self.model.write().await;
            let aux = keywords::aux_words();
            let kw = keywords::make_keywords(&model, &word_list);
            tracing::debug!(
                input = %upper,
                keywords = ?kw.iter().map(|&s| &model.dictionary.entries[s as usize]).collect::<Vec<_>>(),
                "Generating reply"
            );
            let raw_reply = model.generate_reply(&word_list, &kw, &aux);
            words::capitalize(&raw_reply)
        };

        if let Err(e) = self.post_message(&channel, &reply, None).await {
            tracing::error!("Failed to post message: {}", e);
        }
    }

    /// Strip the bot mention prefix from a message.
    fn strip_mention(&self, text: &str) -> String {
        if let Some(ref bot_id) = self.bot_user_id {
            let mention = format!("<@{}>", bot_id);
            text.replace(&mention, "").trim().to_string()
        } else {
            text.to_string()
        }
    }

    /// Post a message to a Slack channel.
    async fn post_message(
        &self,
        channel: &str,
        text: &str,
        thread_ts: Option<&str>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let client = reqwest::Client::new();
        let mut body = serde_json::json!({
            "channel": channel,
            "text": text,
        });
        if let Some(ts) = thread_ts {
            body["thread_ts"] = serde_json::Value::String(ts.to_string());
        }

        let resp: serde_json::Value = client
            .post("https://slack.com/api/chat.postMessage")
            .bearer_auth(&self.bot_token)
            .json(&body)
            .send()
            .await?
            .json()
            .await?;

        if resp.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            tracing::error!("Slack API error: {:?}", resp.get("error"));
        }

        Ok(())
    }
}
