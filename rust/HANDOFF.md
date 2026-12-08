# Handoff (2026-12-08)

Load the `rust-anything` skill, then read [MAP.md](MAP.md), [DECISIONS.md](DECISIONS.md), [RULES.md](RULES.md) and [research/](research/).

## Where it stands
- Waves 0 and 1 done. Waiting for the user's go-ahead for wave 2 (ADR-007).
- `app replay`: 117/117 through the front door. Fallback rate 100%: Go still answers every request.
- Wave 1 is not committed.

## Layout
- `text/`: quantities, groceries, mentions, fuzzy search. `services-rs/` compares it with Go.
- `core/`: saved state and dates; re-exports `text`.
- `views/`: hypertext templates. `views-rs/` compares them byte for byte through `views/portprobe.go`.
- `db/`: Firestore documents, recipe cache, session cookie.
- `app/`: front door. `port/`: recording harness and `db-test.sh`.
- Bridged crates can't depend on each other (same C symbols): shared code goes in a plain crate. `gate` rejects `#[path]` modules from outside a crate.

## Running checks
Start `port/emulator.sh`, then in `devenv shell`: `rust-anything app replay .`, `rust-anything gate rust/services-rs`, `rust-anything gate rust/views-rs`, `rust/port/db-test.sh`.

## Next: wave 2 (`handlers/`, `middlewares/`, `cmd/seed/`)
- Decode the `tz` cookie before `days::today` (Go's `zoneName`, `middlewares/state.go`).
- `Context`: dedupe recipes, set `favorite`, migrate legacy days after loading a state.
- `/api/recipes/all` is JSON with Go field names; an empty list inside it is `null` or `[]` as stored.
- Anthropic call: copy the request in `app-cases/http/input-114*.effects`; honor `ANTHROPIC_BASE_URL`.
- Echo's behaviors to reproduce are in the recorded cases: trailing slash removal, CORS, 404/405 bodies, error JSON, rate limit (20/s).

## Notes for later
- The front door's binary is named `original`; rename before the lift.
- `Dockerfile` copies the whole repo; update it at cutover. Check Firestore credentials on Cloud Run.
- Go's `portprobe.go` files and the `FAKE_TODAY` / `PORT` hooks exist for the port.
- An empty ingredient or step list is saved as null.
