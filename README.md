# carrot-firebase-server

## Local development

Local dev runs against an in-memory Firestore emulator, never the real database.

```sh
just dev     # same as `devenv up`
```

This starts the emulator, loads sample recipes (`src/bin/seed.rs`), builds the CSS, and runs the app with [bacon](https://dystroy.org/bacon/), which rebuilds and restarts it when the Rust source changes. Open <http://localhost:8080> and refresh after a change. You're signed in automatically as a local user, without Google.

Stopping `devenv up` discards all data, and the next run starts again from the sample recipes.

- **Admin pages:** the local user is `dev@example.com`, which isn't an admin. To test admin pages, set `env.DEV_LOGIN_EMAIL` to an address in `ADMINS` (`src/model/state.rs`) in `devenv.local.nix`.
- **Recipe file upload:** this calls the Anthropic API, so it fails with the placeholder key. Set `env.ANTHROPIC_API_KEY` in `devenv.local.nix` to use it.
- **Safety check:** with `APP_ENV=development`, the app won't open Firestore unless `FIRESTORE_EMULATOR_HOST` is set and `FIRESTORE_PROJECT_ID` starts with `demo-`. `just run` runs the app by itself, with the emulator already up.

## Commands

Run `just` to list them: `just test`, `just lint`, `just fmt`, `just watch` (lint on every change; `just watch test` for tests), `just seed`, `just css`, `just docker`, and `just verify` (the tests that need an emulator).

## Layout

One Rust crate:

- `src/web`: the server and request handlers
- `src/db`: Firestore, the recipe cache and the session cookie
- `src/views`: hypertext templates
- `src/model`: the saved plan, recipes and dates
- `src/text`: ingredient quantities, the grocery list, mentions in steps, and search
- `tests`: expected pages and text, plus tests against the emulator

The app began as a Go app, which was ported and then removed; it is in git history before the commit "Remove the Go app". See `rust/HANDOFF.md`.
