# pi-bot

Small Telegram bot for a home Linux box: a Raspberry Pi, or any other
machine. It reports system status, and controls an mpd radio such as
[pi-radio](https://github.com/DGPRoman/pi-radio) when there is one.

- Long polling: the box needs no public address, open port or TLS certificate.
- Answers only the chats in `ALLOWED_CHAT_IDS`.
- Blocking HTTPS (ureq + rustls), no async runtime: ~2 MB of RAM.
- Runs sandboxed (`DynamicUser`, read-only system) with low CPU/IO weight.
- Prebuilt for 64-bit ARM, 32-bit ARM (armv7) and x86_64 Linux (glibc 2.36+).

## Commands

| Command | |
|---|---|
| `/status` | host, uptime, load, memory, disk, temperature |
| `/now` | what is playing |
| `/list` | stations |
| `/play N` or just `N` | play station N |
| `/play`, `/stop` | resume, stop |
| `/next`, `/prev` | next / previous station |
| `/vol [0-100]` | show or set the volume |

The radio commands need mpd (local by default, see `RADIO_MPD`). With
`RADIO_MPD=off` they are hidden. Anything else gets the help text.

## Install

1. Create a bot with [@BotFather](https://t.me/BotFather) and copy the token.
2. On the box, create the config. It holds the token, so only root can read it:

   ```bash
   sudo install -m600 /dev/null /etc/pi-bot.env
   sudo nano /etc/pi-bot.env    # contents: deploy/pi-bot.env.example
   ```

3. From this repo on your computer (needs Docker and SSH access with sudo).
   It builds for the box's CPU and installs the systemd service:

   ```bash
   scripts/deploy.sh user@host
   ```

4. Send the bot any message, then find your chat id in the log and allow it:

   ```bash
   journalctl -u pi-bot | grep 'ignored a message'
   sudo nano /etc/pi-bot.env    # ALLOWED_CHAT_IDS=<your id>
   sudo systemctl restart pi-bot
   ```

### Configuration (`/etc/pi-bot.env`)

| Variable | |
|---|---|
| `BOT_TOKEN` | from @BotFather (required) |
| `ALLOWED_CHAT_IDS` | comma-separated chat ids that may use the bot |
| `RADIO_MPD` | empty: local mpd; `host:port` or a socket path; `off` |
| `RUST_LOG` | log level, default `info` |

## Code

- `src/main.rs`: config, the polling loop, routing a message to a module.
- `src/system.rs`: `/status`, read from `/proc` and `/sys`.
- `src/radio.rs`: radio commands, run against a `Player`. Unit-tested with a
  fake player.
- `src/telegram.rs`: `getUpdates` / `sendMessage`. The token is scrubbed from
  error messages, because HTTP errors include the URL.
- `src/mpd.rs`, `src/player.rs`: copied from pi-radio (~200 lines). A copy
  keeps the repos independent; keep the two in sync.

Build and test in Docker, with no Rust toolchain on the host:

```bash
scripts/cargo.sh test
scripts/cargo.sh build --release --target armv7-unknown-linux-gnueabihf
```

## License

MIT
