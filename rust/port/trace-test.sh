#!/usr/bin/env bash
# The spans a request produces. Start rust/port/emulator.sh first, and run inside
# `devenv shell`.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
rust/port/reset.sh
cargo test --test tracing -- --ignored --nocapture
