# Port map

Goal: a pure Rust app (Axum, hypertext, Firestore) that does what the Go app does.
Decisions: [DECISIONS.md](DECISIONS.md) ADR-001 to 008. Terms: [GLOSSARY.md](GLOSSARY.md).
Branches: `go-prep-for-rust` (Go fixes, for the user to merge), `rust-rewrite` (this port).

| Wave | Unit | State |
| ---: | --- | --- |
| 0 | `services/` | done 2026-12-08: gate passed, 3372/3372; `RecipeCache` moved to the `db/` unit; not wired (no routes of its own) |
| 1 | `db/` | open |
| 1 | `views/` | open |
| 2 | `cmd/seed/` | open |
| 2 | `handlers/` | open |
| 2 | `middlewares/` | open |
| 3 | `main.go` | open |

## Open questions
- Fix the time zone bug found in wave 0? The browser URL-encodes the `tz` cookie and Go never decodes it, so zones such as `America/Chicago` fall back to UTC. The port keeps this until the user decides.

## Out of scope
- Database change, UI redesign, plan copying, `app.yaml`, smoothness work (ADR-008).
