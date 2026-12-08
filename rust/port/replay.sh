#!/usr/bin/env bash
# Replays the recorded requests against the Rust front door (start
# rust/port/emulator.sh, and run inside `devenv shell`).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
cargo build --release --manifest-path rust/app/Cargo.toml
rust-anything app replay . --build rust/app/target/release/original "$@"
