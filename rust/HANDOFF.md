# Handoff (2026-12-08)

Read [DECISIONS.md](DECISIONS.md) and [RULES.md](RULES.md). `MAP.md` and `research/` describe the port as it was done, with the old multi-crate layout.

## Where it stands
- The app is one crate at the repo root (`src/`, `tests/`). The porting scaffolding (front door, bridge crates, Go probes) is gone, so `rust-anything` gates, `app lift` and `obligations` no longer apply.
- Idiomatic pass, stages 1 to 3 done: layout; Axum router, extractors, error type, `View` and `List` enums; text split by topic with a `nom` grammar for amounts. Not committed.
- The Go app is still in the repo and still live. Rust test services: `magenta-carrot-rust` (us-west1, built from 2cae296, before this pass) and `magenta-carrot-rust-central`.

## Checks
`just lint`, `just test`, and `just verify` with `just emulator` running (`EMULATOR_PORT=8201` for a second one). `verify` replays 162 requests recorded from Go (`app-cases/`), and runs the database, sign-in and failure tests. `tests/golden/` holds results recorded from Go for text handling and templates.

## Remaining in the idiomatic pass
- `Recipe::day` is still a `String` (stored data has legacy values).
- Static files are read from disk on each request; search copies every match before keeping six.
- Behaviors kept only to match Go, awaiting the user's decision (changing them changes recorded responses).

## After that
1. Deploy Rust to the live `magenta-carrot` service (ADR-020), delete the test services, remove the Go code.
2. Move to us-central1, near Firestore (`nam5`): measured about 25-30 ms less server time per page.
3. Cloud Trace (ADR-012), then smoothness (ADR-008).
