# Port map: carrot-firebase-server

1 of 7 units have a Rust port; no original changed since it was recorded.

## Ports

| Unit | Crate | In Rust | Kept in the original | Cases | Last diff | Original | Last change |
| --- | --- | --- | --- | ---: | ---: | --- | --- |
| `services/` | `rust/services-rs` | `ValidDay`, `StepParts`, `CombinedLines`, `FuzzyRank`, `ParseQuantity`, `NormalizeIngredient`, `FormatDecimal`, `FormatFraction`, `FormatIngredient` | `NewRecipeCache`, `Today`, `WeekStart`, `WeekDays`, `ParseDay`, `ByDay`, `CombineIngredients` | 3372 | 3372/3372 | unchanged | none |

## Not ported yet

In the order `analyze` suggests.

| Unit | Status | Lines | Exports | Readiness |
| --- | --- | ---: | ---: | ---: |
| `views/` | ready | 215 | 5 | 73 |
| `cmd/seed/` | ready | 106 | 0 | 94 |
| `middlewares/` | caution | 43 | 2 | 85 |
| `db/` | caution | 138 | 6 | 49 |
| `main.go` | ready | 173 | 0 | 56 |
| `handlers/` | caution | 896 | 28 | 6 |

Regenerate with `rust-anything map --write`. Commit this file: when the original changes upstream, the next map marks every port whose recording it outdated.
