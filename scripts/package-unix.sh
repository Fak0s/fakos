#!/bin/sh
set -eu

target="${1:?target triple required}"
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
bin="$root/target/$target/release/fakos"
stage="$root/dist/stage/fakos-$target"

if [ ! -f "$bin" ]; then
  echo "Missing release binary: $bin" >&2
  exit 1
fi

rm -rf "$stage"
mkdir -p "$stage" "$root/dist"
cp "$bin" "$root/LICENSE" "$root/README.md" "$stage/"
tar -C "$root/dist/stage" -czf "$root/dist/fakos-$target.tar.gz" "fakos-$target"
