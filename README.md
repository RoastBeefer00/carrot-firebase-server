# carrot-firebase-server

## Local development

Local dev runs against an in-memory Firestore emulator, never the real database.

```sh
just dev     # same as `devenv up`
```

This starts the emulator, loads sample recipes (`rust/db/src/bin/seed.rs`), builds the CSS, and runs the app with [bacon](https://dystroy.org/bacon/), which rebuilds and restarts it when the Rust source changes. Open <http://localhost:8080> and refresh after a change. You're signed in automatically as a local user, without Google.

Stopping `devenv up` discards all data, and the next run starts again from the sample recipes.

- **Admin pages:** the local user is `dev@example.com`, which isn't an admin. To test admin pages, set `env.DEV_LOGIN_EMAIL` to an address in `ADMINS` (`rust/core/src/state.rs`) in `devenv.local.nix`.
- **Recipe file upload:** this calls the Anthropic API, so it fails with the placeholder key. Set `env.ANTHROPIC_API_KEY` in `devenv.local.nix` to use it.
- **Safety check:** with `APP_ENV=development`, the app won't open Firestore unless `FIRESTORE_EMULATOR_HOST` is set and `FIRESTORE_PROJECT_ID` starts with `demo-`. `just run` runs the app by itself, with the emulator already up.

## Commands

Run `just` to list them: `just test`, `just lint`, `just fmt`, `just watch` (lint on every change; `just watch test` for tests), `just seed`, `just css`, `just docker`, and `just verify` (compare with the Go original).

## Layout

The app is Rust: `rust/web` (server), `rust/db` (Firestore), `rust/views` (hypertext templates), `rust/core` (saved state and dates) and `rust/text` (ingredient parsing and search).

The Go app it was ported from is still here while the port is being proved. See `rust/MAP.md` and `rust/HANDOFF.md`.
