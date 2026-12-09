# Handoff (2026-12-08)

Read [DECISIONS.md](DECISIONS.md) and [RULES.md](RULES.md). `MAP.md` and `research/` describe the port as it was done, with the old multi-crate layout.

## Where it stands
- The app is one crate at the repo root (`src/`, `tests/`). The porting scaffolding (front door, bridge crates, Go probes) is gone, so `rust-anything` gates, `app lift` and `obligations` no longer apply.
- Idiomatic pass done (2026-12-08): layout; Axum router, extractors and one error type; `View`, `List` and `Day` types; `nom` amount grammar; hypertext's own escaping; assets served from memory in production; Go-only behaviors removed (ADR-022).
- The Go app is still in the repo and still live. Rust test services: `magenta-carrot-rust` (us-west1, built from 2cae296, before this pass) and `magenta-carrot-rust-central`.

## Checks
`just lint`, `just test`, and `just verify` with `just emulator` running (`EMULATOR_PORT=8201` for a second one). `verify` replays 162 requests recorded from the Rust app (`app-cases/`, via `port/server.sh`), and runs the database, sign-in and failure tests. `tests/golden/` holds expected text and page results, first recorded from Go. `rust/port/original.sh` and the Go app no longer match these recordings.

## After that
1. Deploy Rust to the live `magenta-carrot` service (ADR-020), delete the test services, remove the Go code.
2. Move to us-central1, near Firestore (`nam5`): measured about 25-30 ms less server time per page.
3. Cloud Trace works (ADR-023); random picks use the cache (ADR-024); smoothness is built (ADR-025); the Plan and Recipes pages are one (ADR-026), with its instant feedback in Alpine and pages by address (ADR-027). Test with `just ui-test`. Not yet tried on a real device.
