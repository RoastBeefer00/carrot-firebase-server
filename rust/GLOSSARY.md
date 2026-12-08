# Glossary

| Original | Meaning | Rust |
| --- | --- | --- |
| `services.State` | A user's saved document in `users/{uid}`: profile, listed recipes, favorite ids | `State` |
| `services.User` | Email, Google `sub` id, display name | `User` |
| `services.Recipe` | A recipe; `Favorite` and `InWeek` are not stored | `Recipe` |
| week / plan | The listed recipes, each with an optional date (`Day`) | `Recipe::day` |
| Not planned | A listed recipe with an empty `Day` | |
| `viewCtx` | Which page, selection, list and week a request came from | `ViewCtx` |
| `RecipeCache` | In-memory copy of `recipes`, kept current by a Firestore listener | `RecipeCache` |
