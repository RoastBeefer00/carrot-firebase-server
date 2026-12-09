#!/usr/bin/env bash
# Empties the emulator, then loads the sample recipes and the test users.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
base="http://$FIRESTORE_EMULATOR_HOST"
docs="projects/$FIRESTORE_PROJECT_ID/databases/(default)/documents"
curl -fsS -X DELETE "$base/emulator/v1/$docs" >/dev/null
APP_ENV=development cargo run --quiet --bin seed >&2
for f in rust/port/fixtures/users/*.json; do
  curl -fsS -X PATCH -H 'Authorization: Bearer owner' -H 'Content-Type: application/json' \
    --data-binary @"$f" "$base/v1/$docs/users/$(basename "$f" .json)" >/dev/null
done
