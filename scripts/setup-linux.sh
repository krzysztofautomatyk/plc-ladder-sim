#!/usr/bin/env bash
# Once per Linux machine or WSL distribution: what a build needs. Asks for the
# password of sudo.
set -euo pipefail
sudo apt-get update
sudo apt-get install -y build-essential curl wget file libssl-dev libxdo-dev rpm patchelf \
  libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev
command -v "$HOME/.cargo/bin/cargo" >/dev/null || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
echo "Ready. Node.js 20 or newer is needed too: $(node -v 2>/dev/null || echo 'not installed')"
