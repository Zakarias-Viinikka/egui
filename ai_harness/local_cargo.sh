#!/usr/bin/env bash
export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
[ $# -eq 0 ] && set -- run
case "$1" in
    check|build)
        cargo "$@" || exit $?
        exec cargo test --workspace
        ;;
    test|t)
        sub="$1"
        shift
        exec cargo "$sub" --workspace "$@"
        ;;
    *)
        exec cargo "$@"
        ;;
esac