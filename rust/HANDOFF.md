# Handoff (2026-12-08)

Load the `rust-anything` skill, then read [MAP.md](MAP.md), [DECISIONS.md](DECISIONS.md), [RULES.md](RULES.md) and [research/](research/).

## Where it stands
- Waves 0 to 2 done. Waiting for the user's go-ahead for wave 3 (ADR-007).
- Rust answers every recorded request: `port/replay.sh` 161/161, fallback 0%. Go replay 161/161.
- Wave 2 is not committed. The parsing fix is committed and merged.

## Layout
- `text/`, `core/`, `views/`, `db/` (with the `seed` binary), `web/` (the server).
- `services-rs/`, `views-rs/`: comparisons with Go. `app/`: front door; its glue is `src/units/services.rs` and refuses to run outside the emulator.
- Bridged crates can't depend on each other (same C symbols). `gate` rejects `#[path]` modules from outside a crate.

## Running checks
Start `port/emulator.sh`, then in `devenv shell`: `rust/port/replay.sh`, `rust-anything app replay .` (this one checks Go), `rust-anything gate rust/services-rs`, `rust-anything gate rust/views-rs`, `rust/port/db-test.sh`.

## Next: wave 3 (`main.go`)
- A real server binary: load `.env` as godotenv does, logging, listen on `PORT`, peer address for the rate limiter, graceful shutdown, no emulator guard.
- `devenv.nix` processes and the `Dockerfile` for Rust (static files from `dist/`, Tailwind step, CA roots are built in).
- Then `obligations --check` (106 blockers): record cases or take each to the user. Then `app lift`.
- Let the user try it locally in a browser before any deploy.

## Notes
- The front door's binary is named `original`; rename before the lift.
- Check Firestore credentials on Cloud Run.
- Kept from the original, worth raising: on sign-in, any error reading a user's document (not only "missing") overwrites it with an empty one.
- Not recorded: successful Google sign-in (tested against a local stand-in), dev login and rate limit (smoke tested and unit tested), random picks among several.
- Go's `portprobe.go` files and the `FAKE_TODAY` / `PORT` hooks exist for the port.
- An empty ingredient or step list is saved as null.
