#!/usr/bin/env bash
# Runs ui_test.py in a headless browser against a running local app (APP_URL,
# default http://127.0.0.1:8090). It resets the emulator's data first, so only
# ever point it at the emulator: EMULATOR_PORT says which one.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
rust/port/reset.sh >/dev/null
browsers=$(nix build --no-link --print-out-paths nixpkgs#playwright-driver.browsers)
PLAYWRIGHT_BROWSERS_PATH=$browsers PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS=true \
  nix shell --impure --expr 'with import <nixpkgs> {}; python3.withPackages (ps: [ps.playwright])' \
  -c python3 rust/port/ui_test.py
