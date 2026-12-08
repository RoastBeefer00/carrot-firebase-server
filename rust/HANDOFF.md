# Handoff (2026-12-08)

Load the `rust-anything` skill, then read [MAP.md](MAP.md), [DECISIONS.md](DECISIONS.md), [RULES.md](RULES.md) and [research/](research/).

## Where it stands
- All four waves are ported. Waiting for the user to try the app in a browser (`devenv up`, ADR-007).
- Wave 3 (and the `rsx!` conversion) is not committed. Nothing is pushed.
- Merging `rust-rewrite` into `main` deploys Rust (the Dockerfile builds it). Merging `go-prep-for-rust` deploys Go with the fixes.

## Layout
- `text/`, `core/`, `views/`, `db/` (with `seed`), `web/` (server binary `carrot`).
- `services-rs/`, `views-rs/`: comparisons with Go. `app/`: front door, emulator only.

## Running checks
`just lint`, `just test`, `just verify` (needs the committed `dist/tailwind.css`; `EMULATOR_PORT=8201` uses a second emulator beside `just dev`). Reload and commands: `bacon.toml`, `justfile`. In detail:
Start `port/emulator.sh`, then in `devenv shell`: `rust/port/replay.sh`, `rust-anything app replay .` (Go), `rust-anything gate rust/services-rs`, `rust-anything gate rust/views-rs`, `rust/port/db-test.sh`, `rust/port/signin-test.sh rust/web/target/release/carrot`, `cargo test -- --ignored https_works` in `web/` (network). Container: `docker build -t carrot:port .`, then `rust-anything app replay . --build rust/port/docker-server.sh` with `port/env.sh` sourced.

## Next
1. The user's browser test.
2. Done 2026-12-08: `obligations --check` is clear. 65 bindings and 35 waivers (ADR-014 to 019), 6 families attested, all approved by the user. Database failures are tested by `port/failure-test.sh`. A re-recording that renumbers cases breaks the bindings: append new requests at the end.
3. `app lift`. Decide the final layout: the production binary is `web`'s `carrot`, while the lift builds `app/` (binary `original`, with an emulator guard in its glue) which must not ship as it is.
4. Before traffic: deploy a Cloud Run revision with no traffic and check Firestore credentials and TLS, Google sign-in and recipe upload.
5. Then MAP.md's list: idiomatic pass, Cloud Trace, smoothness.

## Notes
- Not covered by recorded cases: successful Google sign-in (local stand-in test), dev login, rate limit, random picks among several.
- CI now compiles Rust from scratch on every push; add build caching if too slow.
- `.air.toml`, `tailwind.config.js` and the Go code are unused by `devenv up` but still present.
- Go's `portprobe.go` files and the `FAKE_TODAY` / `PORT` hooks exist for the port.
- An empty ingredient or step list is saved as null.
