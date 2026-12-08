# Port map

Goal: a pure Rust app (Axum, hypertext, Firestore) that does what the Go app does.
Decisions: [DECISIONS.md](DECISIONS.md) ADR-001 to 008. Terms: [GLOSSARY.md](GLOSSARY.md).
Branches: `go-prep-for-rust` (Go fixes, for the user to merge), `rust-rewrite` (this port).

| Wave | Unit | State |
| ---: | --- | --- |
| 0 | `services/` | done 2026-12-08: gate passed, 3372/3372; `RecipeCache` moved to the `db/` unit; not wired (no routes of its own) |
| 1 | `db/` | done 2026-12-08 (with `RecipeCache`): `rust/db`, unit and emulator tests; not bridged, proved by `app replay` once wired |
| 1 | `views/` | done 2026-12-08: gate passed, 1685/1685 byte-identical; `rust/views` |
| 2 | `cmd/seed/` | open |
| 2 | `handlers/` | open |
| 2 | `middlewares/` | open |
| 3 | `main.go` | open |

## Open questions
- None.

## Out of scope
- Database change, UI redesign, plan copying, `app.yaml`, smoothness work (ADR-008).
