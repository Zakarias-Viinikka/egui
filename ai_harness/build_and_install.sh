#!/usr/bin/env bash
# Builds the app in release, installs it to ~/.local/bin, then closes any
# running copy and starts the new one. The running process keeps the old
# binary in memory, so closing it first is what makes the restart mean
# anything.
set -euo pipefail

cd "$(dirname "$0")"

NAME="$(basename "$PWD")"

export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
cargo build --release -p app
install -m 755 "target/release/app" "$HOME/.local/bin/$NAME"
echo "installed $HOME/.local/bin/$NAME"

pkill -x "$NAME" 2>/dev/null || true
# Detached, so the shell that ran this gets its prompt back and closing that
# shell doesn't take the app down with it.
setsid "$HOME/.local/bin/$NAME" >/dev/null 2>&1 < /dev/null &
echo "restarted $NAME"