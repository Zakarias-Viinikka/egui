#!/usr/bin/env bash
set -euo pipefail

export RUSTFLAGS="-C link-arg=-fuse-ld=mold"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

cmd="${1:-}"
shift || true

case "$cmd" in
    b|build)
        exec "$ROOT/build_and_install.sh"
        ;;
    "")
        exec cargo run
        ;;
    *)
        exec cargo "$cmd" "$@"
        ;;
esac