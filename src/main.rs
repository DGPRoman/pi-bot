//! pi-radio-bot: Telegram bot that controls the pi-radio mpd player.
//!
//! Long polling, so the Pi needs no public address. Only chats listed in
//! `ALLOWED_CHAT_IDS` get answers; other chats are logged with their id, which
//! is how you find yours.
mod commands;
#[allow(dead_code)] // shared with pi-radio; not every helper is used here
mod mpd;
mod player;
mod telegram;

use log::{error, info, warn};
use std::time::Duration;

struct Config {
    token: String,
    allowed: Vec<i64>,
}

fn config() -> Result<Config, String> {
    let token = std::env::var("BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return Err("BOT_TOKEN is not set (see deploy/pi-radio-bot.env.example)".into());
    }
    let allowed = std::env::var("ALLOWED_CHAT_IDS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse()
                .map_err(|_| format!("ALLOWED_CHAT_IDS: bad chat id {s:?}"))
        })
        .collect::<Result<Vec<i64>, _>>()?;
    Ok(Config { token, allowed })
}

fn reply(text: &str) -> String {
    let cmd = match commands::parse(text) {
        Ok(c) => c,
        Err(hint) => return hint,
    };
    match mpd::MpdPlayer::try_connect().and_then(|mut p| commands::run(cmd, &mut p)) {
        Ok(r) => r,
        Err(e) => {
            warn!("mpd: {e}");
            format!("⚠ player unavailable: {e}")
        }
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp(None) // journald adds its own
        .init();
    if std::env::args().nth(1).as_deref() == Some("--version") {
        return println!("pi-radio-bot {}", env!("CARGO_PKG_VERSION"));
    }
    let cfg = config().unwrap_or_else(|e| {
        error!("{e}");
        std::process::exit(2);
    });
    if cfg.allowed.is_empty() {
        warn!("ALLOWED_CHAT_IDS is empty: every message is ignored, its chat id is logged");
    }
    let api = telegram::Api::new(cfg.token);
    let mut offset = 0;
    let mut wait = Duration::from_secs(1);
    info!("polling");
    loop {
        let msgs = match api.poll(offset) {
            Ok((msgs, next)) => {
                offset = next;
                wait = Duration::from_secs(1);
                msgs
            }
            Err(e) => {
                warn!("getUpdates: {e}; retry in {wait:?}");
                std::thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_secs(60));
                continue;
            }
        };
        for m in msgs {
            if !cfg.allowed.contains(&m.chat) {
                info!("ignored a message from chat {}", m.chat);
                continue;
            }
            if let Err(e) = api.send(m.chat, &reply(&m.text)) {
                warn!("sendMessage: {e}");
            }
        }
    }
}
