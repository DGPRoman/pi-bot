//! pi-bot: small Telegram bot for a home Linux box (a Raspberry Pi or any
//! other). System status everywhere; radio control when mpd is there.
//!
//! Long polling, so the Pi needs no public address. Only chats listed in
//! `ALLOWED_CHAT_IDS` get answers; other chats are logged with their id, which
//! is how you find yours.
#[allow(dead_code)] // shared with pi-radio; not every helper is used here
mod mpd;
mod player;
mod radio;
mod system;
mod telegram;

use log::{error, info, warn};
use std::time::Duration;

struct Config {
    token: String,
    allowed: Vec<i64>,
    /// mpd to control: `Some(None)` is the local one, `None` turns radio off.
    radio: Option<Option<String>>,
}

fn config() -> Result<Config, String> {
    let token = std::env::var("BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return Err("BOT_TOKEN is not set (see deploy/pi-bot.env.example)".into());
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
    let radio = match std::env::var("RADIO_MPD").unwrap_or_default().trim() {
        "" => Some(None),
        "off" => None,
        addr => Some(Some(addr.to_string())),
    };
    Ok(Config {
        token,
        allowed,
        radio,
    })
}

fn help(cfg: &Config) -> String {
    let mut h = system::HELP.to_string();
    if cfg.radio.is_some() {
        h = format!("{}\n\n{h}", radio::HELP);
    }
    h
}

fn reply(cfg: &Config, text: &str) -> String {
    let word = text.split_whitespace().next().unwrap_or("");
    let word = word.split('@').next().unwrap_or(word);
    if system::handles(word) {
        return system::status();
    }
    let (Some(addr), Some(cmd)) = (&cfg.radio, radio::parse(text)) else {
        return help(cfg);
    };
    let cmd = match cmd {
        Ok(c) => c,
        Err(hint) => return hint,
    };
    match mpd::MpdPlayer::try_connect_at(addr.as_deref()).and_then(|mut p| radio::run(cmd, &mut p))
    {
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
        return println!("pi-bot {}", env!("CARGO_PKG_VERSION"));
    }
    let cfg = config().unwrap_or_else(|e| {
        error!("{e}");
        std::process::exit(2);
    });
    info!(
        "radio: {}",
        match &cfg.radio {
            None => "off".to_string(),
            Some(a) => a.clone().unwrap_or_else(|| "local mpd".into()),
        }
    );
    if cfg.allowed.is_empty() {
        warn!("ALLOWED_CHAT_IDS is empty: every message is ignored, its chat id is logged");
    }
    let api = telegram::Api::new(cfg.token.clone());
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
            if let Err(e) = api.send(m.chat, &reply(&cfg, &m.text)) {
                warn!("sendMessage: {e}");
            }
        }
    }
}
