#!/usr/bin/env bash
# Replays the recorded requests against the Rust server (start
# rust/port/emulator.sh, and run inside `devenv shell`). Every setting the server
# reads comes from env.sh, which wins over `.env`.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
cargo build --release --bin carrot
# Recorded pages link to the stylesheet by its hash, and `just dev` rebuilds that
# file, so replay in a copy that has the committed one.
copy=$(mktemp -d)
trap 'rm -rf "$copy"' EXIT
git ls-files -co --exclude-standard -z | while IFS= read -rd '' f; do [ -e "$f" ] && printf '%s\0' "$f"; done |
  tar --null -T - -cf - | tar -xf - -C "$copy"
git show HEAD:dist/tailwind.css >"$copy/dist/tailwind.css"
mkdir -p "$copy/tmp"
rust-anything app replay "$copy" --build "$root/target/release/carrot" "$@" || {
  cp "$copy/rust/app-cases/replay-report.md" "$root/rust/app-cases/replay-report.md"
  exit 1
}
