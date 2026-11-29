#!/usr/bin/env bash
# The `c` shell function hands its first word here: `c t`, `c c`, `c b`, or
# `c run`. `t` means the whole workspace's tests. `b r` builds release,
# installs, and restarts the running app. Everything else is a plain cargo
# call — a build builds, a check checks.
export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[ $# -eq 0 ] && set -- run
case "$1" in
    t|test)
        shift
        exec cargo test --workspace "$@"
        ;;
    b|build)
        if [ "${2:-}" = "--release" ]; then
            shift 2
            exec "$HERE/build_and_install.sh" "$@"
        fi
        exec cargo "$@"
        ;;
    *)
        exec cargo "$@"
        ;;
esac