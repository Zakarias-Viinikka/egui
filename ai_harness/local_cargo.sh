#!/usr/bin/env bash
# The `c` shell function hands its first word here: `c t`, `c c`, `c b`, or
# `c run`. `t` means the whole workspace's tests. `b` builds release,
# installs, and restarts the running app, with or without `r` after it.
# Everything else is a plain cargo call — a check checks.
export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[ $# -eq 0 ] && set -- run
case "$1" in
    t|test)
        shift
        exec cargo test --workspace "$@"
        ;;
    b|build)
        # `c b` and `c b r` both mean the same thing here: rebuild release,
        # install, restart. Extra args are dropped, since the install script
        # takes none and a half-built binary that never restarted is worse
        # than an ignored argument.
        exec "$HERE/build_and_install.sh"
        ;;
    *)
        exec cargo "$@"
        ;;
esac