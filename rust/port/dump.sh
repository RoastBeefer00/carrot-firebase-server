#!/usr/bin/env bash
# Prints every stored document, without the emulator's timestamps.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
. "$root/rust/port/env.sh"
base="http://$FIRESTORE_EMULATOR_HOST/v1/projects/$FIRESTORE_PROJECT_ID/databases/(default)/documents"
for c in users recipes ids; do
  curl -fsS -H 'Authorization: Bearer owner' "$base/$c?pageSize=300" |
    # By name, not document id: a new recipe's random id would move its line.
    jq -cS '.documents // [] | sort_by(.fields.Name.stringValue // .name) | .[] |
      {name, fields}'
done
