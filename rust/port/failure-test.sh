#!/usr/bin/env bash
# Database failures, injected by a proxy in front of the emulator. Start
# rust/port/emulator.sh first, and run inside `devenv shell`.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
rust/port/reset.sh
export UPSTREAM_EMULATOR=$FIRESTORE_EMULATOR_HOST FIRESTORE_EMULATOR_HOST=127.0.0.1:8190
cargo test --manifest-path rust/web/Cargo.toml --test db_failures -- --ignored
