# Port map

Goal: a pure Rust app (Axum, hypertext, Firestore) that does what the Go app does.
Decisions: [DECISIONS.md](DECISIONS.md) ADR-001 to 008. Terms: [GLOSSARY.md](GLOSSARY.md).
Branches: `go-prep-for-rust` (Go fixes, for the user to merge), `rust-rewrite` (this port).

| Wave | Unit | State |
| ---: | --- | --- |
| 0 | `services/` | done 2026-12-08: gate passed, 3372/3372; `RecipeCache` moved to the `db/` unit; not wired (no routes of its own) |
| 1 | `db/` | done 2026-12-08 (with `RecipeCache`): `rust/db`, unit and emulator tests; not bridged, proved by `app replay` once wired |
| 1 | `views/` | done 2026-12-08: gate passed, 1685/1685 byte-identical; `rust/views` |
| 2 | `cmd/seed/` | done 2026-12-08: `rust/db/src/bin/seed.rs`, stores data identical to Go's |
| 2 | `handlers/` | done 2026-12-08: `rust/web`, replay 161/161, fallback 0% |
| 2 | `middlewares/` | done 2026-12-08: in `rust/web` |
| 3 | `main.go` | done 2026-12-08: `rust/web/src/main.rs` (binary `carrot`), Dockerfile, `devenv up`; replay 161/161 on the binary and in the container |

## Open questions
- None.

## After the port, in order
1. Switch to pure Rust (ADR-007).
2. Idiomatic Rust pass (ADR-010), with `nom` for the amount grammar (ADR-011).
3. Tracing compatible with Cloud Trace (ADR-012).
4. Smoothness work (ADR-008).

## Out of scope
- Database change, UI redesign, plan copying, `app.yaml`.
