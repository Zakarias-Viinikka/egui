#!/usr/bin/env bash
# The `c` shell function hands its first word here: `c t`, `c c`, `c b`, or
# `c run`. `t` means the whole workspace's tests. `b` builds release,
# installs, and restarts the running app, with or without `r` after it, and
# rebuilds the fading_popup bin when it is out of date. Everything else is a
# plain cargo call — a check checks.
export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[ $# -eq 0 ] && set -- run

# fading_popup is spawned, not linked, so a stale one sits next to the app
# unnoticed. Rebuild it when any of its inputs is newer than the binary.
build_popup_if_stale() {
    local name out srcs f stale
    name="$(basename "$HERE")"
    out="$HERE/target/release/fading_popup"
    srcs=(
        "$HERE/app/src/bin/fading_popup.rs"
        "$HERE/app/src/fonts/Ubuntu-Light.ttf"
        "$HERE/Cargo.toml"
        "$HERE/app/Cargo.toml"
        "$HERE/Cargo.lock"
    )
    if [ -f "$out" ]; then
        stale=0
        for f in "${srcs[@]}"; do
            if [ "$f" -nt "$out" ]; then
                stale=1
                break
            fi
        done
        if [ "$stale" -eq 0 ]; then
            return 0
        fi
    fi
    cargo build --release --bin fading_popup || {
        echo "fading_popup build failed" >&2
        exit 1
    }
    install -m 755 "$out" "$HOME/.local/bin/${name}_popup"
    echo "installed $HOME/.local/bin/${name}_popup"
}

case "$1" in
    t|test)
        shift
        exec cargo test --workspace "$@"
        ;;
    b|build)
        # `c b` and `c b r` both mean the same thing here: rebuild release,
        # install, restart. Extra args are dropped, since the install script
        # takes none and a half-built binary that never restarted is worse
        # than an ignored argument. The popup is built first, so a failure
        # there leaves the running app alone.
        build_popup_if_stale
        exec "$HERE/build_and_install.sh"
        ;;
    *)
        exec cargo "$@"
        ;;
esac