# Settings for recording and replaying. Only ever the local emulator and a demo-
# project, which cannot reach real data. Everything here is a placeholder.
# EMULATOR_PORT picks a second emulator, leaving the one `just dev` runs alone.
export FIRESTORE_EMULATOR_HOST=127.0.0.1:${EMULATOR_PORT:-8200}
export FIRESTORE_PROJECT_ID=demo-carrot
export APP_ENV=test
export FAKE_TODAY=2026-12-09
export INSECURE_COOKIES=true
export GOOGLE_CLIENT_ID=test-client-id GOOGLE_CLIENT_SECRET=placeholder-client-secret
export REDIRECT_URL=http://localhost:8080/oauth2/callback
export ENCRYPTION_KEY_BASE64=bG9jYWwtZGV2LW9ubHktbm90LWEtcmVhbC1zZWNyZXQ=
export ANTHROPIC_API_KEY=placeholder-api-key
export NO_PROXY=127.0.0.1,localhost no_proxy=127.0.0.1,localhost
