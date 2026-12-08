#!/usr/bin/env bash
# Runs the Go app. Start the emulator first (rust/port/emulator.sh).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
go tool templ generate >&2
mkdir -p tmp
go build -o tmp/original . >&2
exec tmp/original
