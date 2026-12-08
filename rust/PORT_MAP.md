# Port map: carrot-firebase-server

2 of 7 units have a Rust port; no original changed since it was recorded.

## Ports

| Unit | Crate | In Rust | Kept in the original | Cases | Last diff | Original | Last change |
| --- | --- | --- | --- | ---: | ---: | --- | --- |
| `services/` | `rust/services-rs` | `ValidDay`, `StepParts`, `CombinedLines`, `FuzzyRank`, `ParseQuantity`, `NormalizeIngredient`, `FormatDecimal`, `FormatFraction`, `FormatIngredient` | `NewRecipeCache`, `Today`, `WeekStart`, `WeekDays`, `ParseDay`, `ByDay`, `CombineIngredients` | 3522 | 3522/3522 | unchanged | 2026-12-08: wired to * |
| `views/` | `rust/views-rs` | `PlanURL`, `RecipesURL`, `DayLong`, `RenderView` | `LoadAssetVersions`, `Asset` | 1685 | 1685/1685 | unchanged | none |

## Whole app

| Glue | Runs |
| --- | --- |
| `rust/app/src/units/services.rs` | Rust only |

## Not ported yet

In the order `analyze` suggests.

| Unit | Status | Lines | Exports | Readiness |
| --- | --- | ---: | ---: | ---: |
| `cmd/seed/` | ready | 106 | 0 | 94 |
| `middlewares/` | caution | 51 | 2 | 84 |
| `db/` | caution | 135 | 6 | 49 |
| `main.go` | ready | 173 | 0 | 56 |
| `handlers/` | caution | 894 | 28 | 6 |

Regenerate with `rust-anything map --write`. Commit this file: when the original changes upstream, the next map marks every port whose recording it outdated.
