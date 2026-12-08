#!/usr/bin/env bash
# Runs the built image as the server under test: `app replay --build` starts it.
# The repo's dist/ is mounted so asset hashes match the recording.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
. "$root/rust/port/env.sh"
docker rm -f carrot-replay >/dev/null 2>&1 || true
args=()
for name in FIRESTORE_EMULATOR_HOST FIRESTORE_PROJECT_ID APP_ENV FAKE_TODAY INSECURE_COOKIES \
  GOOGLE_CLIENT_ID GOOGLE_CLIENT_SECRET REDIRECT_URL ENCRYPTION_KEY_BASE64 ANTHROPIC_API_KEY \
  ANTHROPIC_BASE_URL PORT NO_PROXY no_proxy; do
  if [ -n "${!name:-}" ]; then args+=(-e "$name=${!name}"); fi
done
exec docker run --rm --init --name carrot-replay --network host \
  -v "$root/dist:/app/dist:ro" "${args[@]}" carrot:port
