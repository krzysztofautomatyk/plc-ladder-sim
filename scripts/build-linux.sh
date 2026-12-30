#!/usr/bin/env bash
# Linux installers, built in WSL or on a Linux machine. Started from the
# repository; the build runs in a copy on the Linux disk, which is much faster
# than /mnt/c, and the files come back into release-assets/.
set -euo pipefail
source "$HOME/.cargo/env" 2>/dev/null || true

repo=$(git rev-parse --show-toplevel)
work="$HOME/plc-release-build"
key=${TAURI_SIGNING_PRIVATE_KEY:-}
# release.ps1 hands it over from Windows. Without one it is empty, or Tauri would ask.
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD=${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}

# In WSL the key of the Windows account is used.
if [ -z "$key" ] && command -v wslpath >/dev/null; then
  windows_home=$(wslpath "$(cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')")
  key=$(cat "$windows_home/.tauri/plc-ladder-sim.key")
fi

mkdir -p "$work"
# What is committed, and nothing else.
git -C "$repo" -c safe.directory="$repo" archive HEAD | tar -x -C "$work"
cd "$work"
rm -rf release-assets
# The commit was checked by the computer that starts this; the tests of Rust run here as well.
TAURI_SIGNING_PRIVATE_KEY="$key" node scripts/release.mjs build --checked

mkdir -p "$repo/release-assets"
cp release-assets/* "$repo/release-assets/"
