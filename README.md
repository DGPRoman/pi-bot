# pi-radio-bot

Telegram bot that controls [pi-radio](https://github.com/DGPRoman/pi-radio)
(an internet radio on a Raspberry Pi Zero 2 W) through mpd.

- Long polling: the Pi needs no public address, port or TLS certificate.
- Answers only the chats in `ALLOWED_CHAT_IDS`.
- Blocking HTTPS (ureq + rustls), no async runtime: ~2 MB of RAM.
- Runs sandboxed (`DynamicUser`, read-only system) with low CPU/IO weight,
  so it never competes with audio.

| Command | |
|---|---|
| `/now` | what is playing |
| `/list` | stations |
| `/play N` or just `N` | play station N |
| `/play`, `/stop` | resume, stop |
| `/next`, `/prev` | next / previous station |
| `/vol [0-100]` | show or set the volume |

## Install

The Pi must already run pi-radio (see its `docs/SETUP.md`).

1. Create a bot with [@BotFather](https://t.me/BotFather) and copy the token.
2. On the Pi, create the config (root-only, it holds the token):

   ```bash
   sudo install -m600 /dev/null /etc/pi-radio-bot.env
   sudo nano /etc/pi-radio-bot.env    # contents: deploy/pi-radio-bot.env.example
   ```

3. From this repo on the desktop:

   ```bash
   scripts/deploy.sh pi@pi-radio.local
   ```

4. Send the bot any message, then find your chat id in the log and allow it:

   ```bash
   journalctl -u pi-radio-bot | grep 'ignored a message'
   sudo nano /etc/pi-radio-bot.env    # ALLOWED_CHAT_IDS=<your id>
   sudo systemctl restart pi-radio-bot
   ```

## Code

- `src/commands.rs`: parse a message, run it against a `Player`, build the
  reply. Unit-tested with a fake player.
- `src/telegram.rs`: `getUpdates` / `sendMessage`. The token is scrubbed from
  error messages, because HTTP errors include the URL.
- `src/mpd.rs`, `src/player.rs`: copied from pi-radio (~200 lines). Keeping a
  copy keeps the two repos independent; keep them in sync.

Build and test without a Rust toolchain on the host (Docker):

```bash
scripts/cargo.sh test
scripts/cargo.sh build --release --target aarch64-unknown-linux-gnu
```

## License

MIT
