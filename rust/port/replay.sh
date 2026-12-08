#!/usr/bin/env bash
# Replays the recorded requests against the Rust server, then against the front
# door (start rust/port/emulator.sh, and run inside `devenv shell`). Every
# setting the server reads comes from env.sh, which wins over `.env`.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
# Recorded pages link to the stylesheet by its hash, and `just dev` rebuilds it.
if ! git diff --quiet HEAD -- dist/tailwind.css; then
  echo "dist/tailwind.css differs from the committed file, so asset links won't match." >&2
  echo "Stop \`just dev\`, run: git checkout dist/tailwind.css" >&2
  exit 1
fi
cargo build --release --manifest-path rust/web/Cargo.toml
cargo build --release --manifest-path rust/app/Cargo.toml
echo "server:"
rust-anything app replay . --build rust/web/target/release/carrot "$@"
echo "front door:"
rust-anything app replay . --build rust/app/target/release/original "$@"
