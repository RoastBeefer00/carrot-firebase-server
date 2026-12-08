# Handoff (2026-12-08)

Load the `rust-anything` skill, then read [MAP.md](MAP.md), [DECISIONS.md](DECISIONS.md) and [research/](research/).

## Where it stands
- Wave 0 (`services/`) done. Waiting for the user's go-ahead for wave 1 (ADR-007).
- `app replay`: 117/117 through the front door. Fallback rate 100%: Go still answers every request.
- `obligations --check`: 106 block `app lift`.
- Nothing committed on `rust-rewrite`.

## Layout
- `services-rs/`: text handling and fuzzy search, compared with Go. App code calls `port::shared`.
- `core/`: saved state and dates (`carrot-core`), covered by translated Go tests only.
- `app/`: front door. `port/`: recording harness.

## Running checks
Start `port/emulator.sh`, then in `devenv shell`: `rust-anything app replay .` and `rust-anything gate rust/services-rs`.

## Next: wave 1 (`db/`, `views/`)
- Firestore round-trip tests first (research/firestore.md): field names, omitted fields, null against empty arrays (`Favorites`, `Ingredients`, `Steps`), full overwrite.
- `RecipeCache` and its listener.
- hypertext templates; check how templ escapes quotes before writing them.
- These exports take request contexts and can't be bridged; they are proved by `app replay` once routes are wired.

## Notes for later
- The front door's binary is named `original`; rename before the lift.
- `Dockerfile` copies the whole repo; update it at cutover.
- `services/portprobe.go` and the `FAKE_TODAY` / `PORT` hooks exist for the port.
