# `firestore` crate (0.67.0), community maintained
Sources: https://docs.rs/firestore/latest/firestore/ , https://github.com/abdolence/firestore-rs , https://firestore-rust.abdolence.dev/ (getting-started, listening-changes, emulator, auth, null-serialization)

- `FIRESTORE_EMULATOR_HOST` works with no credentials. On Google Cloud, credentials come from the metadata server (Cloud Run not named in the docs: check at cutover).
- Listeners deliver per-document changes, NOT Go's full snapshot: keep a map by document id and rebuild the list, ordered by document id as Go's query returns it.
- `Option` fields serialize as absent by default.
- `update().fields(..)` writes only the listed fields. Go's `Set` overwrites the whole document: confirm the call that overwrites.

## To verify against the emulator before porting `db`
- serde rename/default: Go stores `Name`, `Time`, `Ingredients`, `Steps`, `Id`, `SkipGroceries`, `Day`; `Favorite` and `InWeek` are never stored; `SkipGroceries` and `Day` are omitted when empty.
- Missing fields, null arrays (Go nil slice) and empty arrays on read and write.
- Full-overwrite write, and add with an auto-generated id.
