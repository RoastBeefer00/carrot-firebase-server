#!/usr/bin/env bash
# The Rust database layer against the emulator (start rust/port/emulator.sh).
# Run inside `devenv shell`.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
rust/port/reset.sh
users() { rust/port/dump.sh | grep '/users/test-'; }
before=$(users)
cargo test --manifest-path rust/db/Cargo.toml --test emulator -- --ignored rewrites_go_documents_unchanged
# The one expected change: a null recipe list is saved as [], as the Go app does
# too, because loading a user (DedupeRecipes) always leaves a list.
diff <(echo "$before" | sed 's/"Recipes":{"nullValue":null}/"Recipes":{"arrayValue":{}}/') <(users)
echo "user documents unchanged"
rust/port/reset.sh
cargo test --manifest-path rust/db/Cargo.toml --test emulator -- --ignored reads_adds_and_hears_about_recipes
rust/port/dump.sh | grep 'new-user'
