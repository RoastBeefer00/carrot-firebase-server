# Handoff (2026-12-09)

Read [DECISIONS.md](DECISIONS.md) and [RULES.md](RULES.md). `MAP.md` and `research/` describe the port as it was done, with the old multi-crate layout.

## Where it stands
- The app is one crate at the repo root (`src/`, `tests/`). The porting scaffolding (front door, bridge crates, Go probes) is gone, so `rust-anything` gates, `app lift` and `obligations` no longer apply.
- Idiomatic pass done (2026-12-08): layout; Axum router, extractors and one error type; `View`, `List` and `Day` types; `nom` amount grammar; hypertext's own escaping; assets served from memory in production; Go-only behaviors removed (ADR-022).
- The live site is `magenta-carrot` in us-central1 (ADR-029), running the Rust app since 2026-12-09, deployed by the GitHub workflow. The Go app is removed (ADR-028). The old `magenta-carrot` in us-west1 is idle (no domain, no traffic) and still holds the last Go revision, `00027-9zb`; delete it when you no longer want that rollback. The Rust test services are deleted.

## Checks
`just lint`, `just test`, and `just verify` with `just emulator` running (`EMULATOR_PORT=8201` for a second one). `verify` replays 162 requests recorded from the Rust app (`app-cases/`, via `port/server.sh`), and runs the database, sign-in and failure tests. `tests/golden/` holds expected text and page results, first recorded from Go, now re-recorded from the Rust app (`BLESS=1 cargo test --test golden_views`).

## After that
1. Cloud Trace works (ADR-023); random picks use the cache (ADR-024); smoothness is built (ADR-025); the Plan and Recipes pages are one (ADR-026), with its instant feedback in Alpine and pages by address (ADR-027). Test with `just ui-test`. Not yet tried on a real device.
