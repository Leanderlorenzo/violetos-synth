#!/bin/sh
# zig as a C compiler for build.sh: it does not know the target by the name that Rust gives it.
for argument in "$@"; do
  shift
  case "$argument" in
    --target=*) ;;
    *) set -- "$@" "$argument" ;;
  esac
done
exec zig cc -target aarch64-linux-musl "$@"
