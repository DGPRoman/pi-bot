#!/bin/bash
# Build for the host's CPU and install the bot:  scripts/deploy.sh user@host
set -euo pipefail
host="${1:?usage: scripts/deploy.sh user@host}"
root="$(cd "$(dirname "$0")/.." && pwd)"
case "$(ssh "$host" uname -m)" in
  aarch64)        t=aarch64-unknown-linux-gnu ;;
  armv7l|armv6l)  t=armv7-unknown-linux-gnueabihf ;;
  x86_64)         t=x86_64-unknown-linux-gnu ;;
  *) echo "unsupported CPU: $(ssh "$host" uname -m)" >&2; exit 1 ;;
esac
echo "building for $t"
"$root/scripts/cargo.sh" build --release --locked --target $t
scp "$root/target/$t/release/pi-bot" "$root/deploy/pi-bot.service" "$host:/tmp/"
ssh "$host" 'set -e
sudo install -m755 /tmp/pi-bot /usr/local/bin/pi-bot
sudo install -m644 /tmp/pi-bot.service /etc/systemd/system/
rm /tmp/pi-bot /tmp/pi-bot.service
sudo systemctl daemon-reload
if [ ! -f /etc/pi-bot.env ]; then
  echo "installed; create /etc/pi-bot.env (see deploy/pi-bot.env.example), then run this again"
  exit 0
fi
sudo systemctl enable pi-bot
sudo systemctl restart pi-bot
systemctl --no-pager -n 5 status pi-bot | tail -n 5'
