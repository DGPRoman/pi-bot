//! The two Telegram Bot API calls the bot needs, over blocking HTTPS.
use serde_json::{json, Value};
use std::time::Duration;

/// Long-poll timeout. The read timeout must be longer.
pub const POLL_SECS: u64 = 50;

pub struct Api {
    agent: ureq::Agent,
    token: String,
    base: String,
}

/// A text message from a chat.
pub struct Message {
    pub chat: i64,
    pub text: String,
}

impl Api {
    pub fn new(token: String) -> Self {
        Api {
            agent: ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(10))
                .timeout_read(Duration::from_secs(POLL_SECS + 20))
                .build(),
            base: format!("https://api.telegram.org/bot{token}"),
            token,
        }
    }

    /// ureq errors contain the URL, and the URL contains the token.
    fn scrub(&self, e: impl std::fmt::Display) -> String {
        e.to_string().replace(&self.token, "<token>")
    }

    fn call(&self, method: &str, body: Value) -> Result<Value, String> {
        let resp = self
            .agent
            .post(&format!("{}/{method}", self.base))
            .send_json(body);
        // Telegram answers errors with JSON too; read it for the description.
        let v: Value = match resp {
            Ok(r) => r.into_json().map_err(|e| self.scrub(e))?,
            Err(ureq::Error::Status(_, r)) => r.into_json().map_err(|e| self.scrub(e))?,
            Err(e) => return Err(self.scrub(e)),
        };
        if v["ok"].as_bool() == Some(true) {
            Ok(v["result"].clone())
        } else {
            Err(format!("{method}: {}", v["description"]))
        }
    }

    /// Wait up to [`POLL_SECS`] for new messages after `offset`.
    /// Returns the messages and the next offset.
    pub fn poll(&self, offset: i64) -> Result<(Vec<Message>, i64), String> {
        let updates = self.call(
            "getUpdates",
            json!({ "offset": offset, "timeout": POLL_SECS, "allowed_updates": ["message"] }),
        )?;
        Ok(parse_updates(&updates, offset))
    }

    pub fn send(&self, chat: i64, text: &str) -> Result<(), String> {
        self.call("sendMessage", json!({ "chat_id": chat, "text": text }))
            .map(drop)
    }
}

fn parse_updates(updates: &Value, mut offset: i64) -> (Vec<Message>, i64) {
    let mut out = Vec::new();
    for u in updates.as_array().into_iter().flatten() {
        if let Some(id) = u["update_id"].as_i64() {
            offset = offset.max(id + 1);
        }
        let m = &u["message"];
        if let (Some(chat), Some(text)) = (m["chat"]["id"].as_i64(), m["text"].as_str()) {
            out.push(Message {
                chat,
                text: text.to_string(),
            });
        }
    }
    (out, offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_hides_token() {
        let api = Api::new("123:abc".into());
        assert_eq!(
            api.scrub("https://api.telegram.org/bot123:abc/getUpdates: boom"),
            "https://api.telegram.org/bot<token>/getUpdates: boom"
        );
    }

    #[test]
    fn updates_advance_offset_and_skip_non_text() {
        let u = json!([
            { "update_id": 7, "message": { "chat": { "id": 42 }, "text": "/now" } },
            { "update_id": 8, "message": { "chat": { "id": 42 }, "sticker": {} } }
        ]);
        let (msgs, off) = parse_updates(&u, 0);
        assert_eq!(off, 9);
        assert_eq!(msgs.len(), 1);
        assert_eq!((msgs[0].chat, msgs[0].text.as_str()), (42, "/now"));
    }
}
