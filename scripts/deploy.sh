#!/bin/bash
# Build for the Pi and install the bot:  scripts/deploy.sh [host]
set -euo pipefail
host="${1:-pi-radio.local}"
root="$(cd "$(dirname "$0")/.." && pwd)"
t=aarch64-unknown-linux-gnu
"$root/scripts/cargo.sh" build --release --target $t
scp "$root/target/$t/release/pi-radio-bot" "$root/deploy/pi-radio-bot.service" "$host:/tmp/"
ssh "$host" 'set -e
sudo install -m755 /tmp/pi-radio-bot /usr/local/bin/pi-radio-bot
sudo install -m644 /tmp/pi-radio-bot.service /etc/systemd/system/
sudo systemctl daemon-reload
if [ ! -f /etc/pi-radio-bot.env ]; then
  echo "create /etc/pi-radio-bot.env first (see deploy/pi-radio-bot.env.example)"; exit 0
fi
sudo systemctl enable pi-radio-bot
sudo systemctl restart pi-radio-bot
systemctl --no-pager -n 5 status pi-radio-bot | tail -n 5'
