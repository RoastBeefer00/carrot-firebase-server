#!/usr/bin/env bash
# Signing in must not overwrite a document that can't be read, and must still
# create a missing one. Takes the server binary; uses the dev sandbox login.
# Start rust/port/emulator.sh first.
set -euo pipefail
bin=$(realpath "$1")
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
. rust/port/env.sh
rust/port/reset.sh 2>/dev/null
export APP_ENV=development PORT=8098 DEV_LOGIN_EMAIL=broken@example.com
base="http://$FIRESTORE_EMULATOR_HOST/v1/projects/$FIRESTORE_PROJECT_ID/databases/(default)/documents/users"
get() { curl -fsS -H 'Authorization: Bearer owner' "$base/$1" | jq -cS .fields; }
# A recipe list that is a string cannot be decoded.
curl -fsS -X PATCH -H 'Authorization: Bearer owner' -H 'Content-Type: application/json' \
  -d '{"fields":{"Recipes":{"stringValue":"precious"}}}' "$base/dev-broken@example.com" >/dev/null
before=$(get dev-broken@example.com)
run() {
  "$bin" >/dev/null 2>&1 &
  app=$!
  for _ in $(seq 200); do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break; read -rt 0.1 <> <(:) || true; done
  code=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/login")
  kill $app
  wait $app 2>/dev/null || true
}
run
echo "unreadable document: sign-in answered $code, document $([ "$(get dev-broken@example.com)" = "$before" ] && echo kept || echo OVERWRITTEN)"
export DEV_LOGIN_EMAIL=new@example.com
run
echo "new user: sign-in answered $code, document $(get dev-new@example.com)"
