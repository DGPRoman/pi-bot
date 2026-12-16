# pi-radio-bot

Telegram bot that controls [pi-radio](../pi-radio) through mpd. Long
polling (no public address needed), only whitelisted chats.

Commands: `/now`, `/list`, `/play N` (or just `N`), `/play`, `/stop`,
`/next`, `/prev`, `/vol [0-100]`.

## Install

1. Create a bot with @BotFather.
2. On the Pi: create `/etc/pi-radio-bot.env` from
   `deploy/pi-radio-bot.env.example` (`chmod 600`).
3. From the desktop: `scripts/deploy.sh pi-radio.local` (cross-builds in
   Docker, installs the binary and the systemd unit).
4. Message the bot, read your chat id from `journalctl -u pi-radio-bot`,
   add it to `ALLOWED_CHAT_IDS`, `sudo systemctl restart pi-radio-bot`.

The unit runs with `DynamicUser`, low CPU/IO weight and `MemoryMax=64M`, so
it never competes with audio.
