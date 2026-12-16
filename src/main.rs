//! Telegram bot for pi-radio: long polling, whitelisted chats, talks to mpd.
mod mpd;

use serde_json::{json, Value};
use std::time::Duration;

const HELP: &str = "/now - що грає\n/list - станції\n/play N - грати станцію N (або просто N)\n/play - продовжити\n/stop - стоп\n/next, /prev\n/vol [0-100] - гучність";

struct Bot {
    agent: ureq::Agent,
    token: String,
    base: String,
}

impl Bot {
    /// Errors from ureq contain the URL, and the URL contains the token.
    fn scrub(&self, e: impl std::fmt::Display) -> String {
        e.to_string().replace(&self.token, "<token>")
    }

    fn call(&self, method: &str, body: Value) -> Result<Value, String> {
        let r = self
            .agent
            .post(&format!("{}/{method}", self.base))
            .send_json(body)
            .map_err(|e| self.scrub(e))?;
        let v: Value = r.into_json().map_err(|e| self.scrub(e))?;
        if v["ok"].as_bool() == Some(true) {
            Ok(v["result"].clone())
        } else {
            Err(format!("{method}: {}", v["description"]))
        }
    }

    fn send(&self, chat: i64, text: &str) {
        if let Err(e) = self.call("sendMessage", json!({ "chat_id": chat, "text": text })) {
            eprintln!("send: {e}");
        }
    }
}

fn mpd_conn() -> Result<mpd::Mpd, String> {
    mpd::Mpd::connect().map_err(|e| format!("mpd недоступний: {e}"))
}

fn now(m: &mut mpd::Mpd) -> Result<String, String> {
    let s = m.status().map_err(|e| e.to_string())?;
    let names = m.stations().unwrap_or_default();
    let station = s
        .pos
        .and_then(|p| names.get(p).cloned())
        .unwrap_or_else(|| if s.name.is_empty() { "?".into() } else { s.name.clone() });
    let state = if s.playing { "▶" } else { "■" };
    let mut out = format!("{state} {station}\n🔊 {}%", s.volume.max(0));
    if !s.title.is_empty() {
        out = format!("{state} {station}\n🎵 {}\n🔊 {}%", s.title, s.volume.max(0));
    }
    if let Some(e) = s.error {
        out.push_str(&format!("\n⚠ {e}"));
    }
    Ok(out)
}

fn handle(text: &str) -> Result<String, String> {
    let text = text.trim();
    let (cmd, arg) = text.split_once(' ').map_or((text, ""), |(c, a)| (c, a.trim()));
    // "/play@MyBot 3" -> "/play"
    let cmd = cmd.split('@').next().unwrap_or(cmd);
    let mut m = mpd_conn()?;
    let run = |m: &mut mpd::Mpd, c: &str| m.cmd(c).map(|_| ()).map_err(|e| e.to_string());
    match cmd {
        "/start" | "/help" => Ok(HELP.into()),
        "/now" => now(&mut m),
        "/list" => {
            let names = m.stations().map_err(|e| e.to_string())?;
            let cur = m.status().ok().and_then(|s| s.pos);
            Ok(names
                .iter()
                .enumerate()
                .map(|(i, n)| format!("{}{} {n}", if Some(i) == cur { "▶ " } else { "" }, i + 1))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "/play" if arg.is_empty() => { run(&mut m, "play")?; now(&mut m) }
        "/play" => play_n(&mut m, arg),
        n if n.parse::<usize>().is_ok() => play_n(&mut m, n),
        "/stop" => { run(&mut m, "stop")?; Ok("■ стоп".into()) }
        "/next" | "/prev" => {
            let s = m.status().map_err(|e| e.to_string())?;
            let n = m.stations().map_err(|e| e.to_string())?.len().max(1) as i64;
            let d = if cmd == "/next" { 1 } else { -1 };
            let p = (s.pos.unwrap_or(0) as i64 + d).rem_euclid(n);
            run(&mut m, &format!("play {p}"))?;
            now(&mut m)
        }
        "/vol" if arg.is_empty() => Ok(format!("🔊 {}%", m.status().map_err(|e| e.to_string())?.volume)),
        "/vol" => {
            let v: i32 = arg.trim_end_matches('%').parse().map_err(|_| "гучність 0-100".to_string())?;
            run(&mut m, &format!("setvol {}", v.clamp(0, 100)))?;
            Ok(format!("🔊 {}%", v.clamp(0, 100)))
        }
        _ => Ok(HELP.into()),
    }
}

fn play_n(m: &mut mpd::Mpd, arg: &str) -> Result<String, String> {
    let n: usize = arg.parse().map_err(|_| "номер станції, напр. /play 2".to_string())?;
    let total = m.stations().map_err(|e| e.to_string())?.len();
    if n == 0 || n > total {
        return Err(format!("є станції 1-{total}"));
    }
    m.cmd(&format!("play {}", n - 1)).map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(800)); // let the stream name arrive
    now(m)
}

fn main() {
    let token = std::env::var("BOT_TOKEN").unwrap_or_default();
    if token.is_empty() {
        eprintln!("BOT_TOKEN is not set (see /etc/pi-radio-bot.env)");
        std::process::exit(2);
    }
    let allowed: Vec<i64> = std::env::var("ALLOWED_CHAT_IDS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    if allowed.is_empty() {
        eprintln!("ALLOWED_CHAT_IDS is empty: every message is ignored; its chat id is logged");
    }
    let bot = Bot {
        agent: ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(70))
            .build(),
        base: format!("https://api.telegram.org/bot{token}"),
        token,
    };
    let mut offset: i64 = 0;
    let mut wait = Duration::from_secs(1);
    eprintln!("pi-radio-bot: polling");
    loop {
        let updates = match bot.call("getUpdates", json!({ "offset": offset, "timeout": 50, "allowed_updates": ["message"] })) {
            Ok(v) => { wait = Duration::from_secs(1); v }
            Err(e) => {
                eprintln!("getUpdates: {e}; retry in {wait:?}");
                std::thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_secs(60));
                continue;
            }
        };
        for u in updates.as_array().into_iter().flatten() {
            offset = offset.max(u["update_id"].as_i64().unwrap_or(0) + 1);
            let msg = &u["message"];
            let (Some(chat), Some(text)) = (msg["chat"]["id"].as_i64(), msg["text"].as_str()) else { continue };
            if !allowed.contains(&chat) {
                eprintln!("ignored message from chat {chat}");
                continue;
            }
            let reply = handle(text).unwrap_or_else(|e| format!("⚠ {e}"));
            bot.send(chat, &reply);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scrub_hides_token() {
        let b = super::Bot {
            agent: ureq::agent(),
            token: "123:abc".into(),
            base: String::new(),
        };
        assert_eq!(b.scrub("https://api.telegram.org/bot123:abc/getUpdates: boom"), "https://api.telegram.org/bot<token>/getUpdates: boom");
    }
}
