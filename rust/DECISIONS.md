# Decisions

## ADR-001: Axum with hypertext
Status: accepted (2026-12-08)
Context: Considered Leptos, Laravel Rust with Topcoat, and Axum with hypertext. The app uses htmx, Alpine, Tailwind and a small script (`dist/app.js`).
Decision: Axum for HTTP, hypertext for templates. htmx, Alpine, Tailwind and `dist/app.js` stay.
Consequences: The browser script remains JavaScript. The new HTML can be compared with the original's.

## ADR-002: Stay on Firestore
Status: accepted (2026-12-08)
Context: Supabase was an option. During the port, Rust and Go serve different routes of one app and must see the same data.
Decision: Keep Firestore and the existing document shapes. A database change would be its own project afterwards.
Consequences: Uses a community Rust crate for Firestore.

## ADR-003: Scope
Status: accepted (2026-12-08)
Context: The original also has an unused `app.yaml` and a feature that copies a partner's plan.
Decision: Port every feature, including admin, recipe upload and `cmd/seed`. Drop plan copying (removed from Go in commit 9a72851) and `app.yaml`.
Consequences: `/api/recipes/wife` no longer exists.

## ADR-004: Equivalence bar
Status: accepted (2026-12-08)
Context: templ and hypertext may format the same page differently.
Decision: Same routes, status codes, form fields, text and page structure. Ask the user before ignoring any formatting difference. Log wording may change.
Consequences: Recorded HTTP cases are the contract.

## ADR-005: Compatibility
Status: accepted (2026-12-08)
Context: There are live users, a deploy pipeline and an `order-groceries` skill that reads the HTML of `/api/groceries`.
Decision: Keep stored data, the session cookie format (AES-256-GCM), environment variable names, Cloud Run deployment and `devenv up`.
Consequences: Nobody is signed out by the switch.

## ADR-006: Security fixes before recording
Status: accepted (2026-12-08)
Context: Recipe upload had no access check and the admin page logged request headers.
Decision: Fixed in Go (commit 9a72851, branch `go-prep-for-rust`) before recording.
Consequences: Upload answers 403 to non-admins. The port keeps that.

## ADR-007: Checkpoints and cutover
Status: accepted (2026-12-08)
Context: Four waves in the plan.
Decision: Stop for approval after each wave. Try the Rust app locally against the emulator, then switch in one deploy that can be rolled back.
Consequences: The user decides the cutover.

## ADR-008: Smoothness work comes after
Status: accepted (2026-12-08)
Context: The user wants the app to feel smooth and fluid.
Decision: Port behavior as it is. Improve transitions, partial updates, optimistic feedback and refresh-on-return afterwards, one change at a time.
Consequences: A difference found during the port is a bug.

## ADR-009: Test-only hooks in the original
Status: accepted (2026-12-08)
Context: Pages depend on today's date, and the front door must run the original on another port.
Decision: Go reads `FAKE_TODAY` (only with a `demo-` project) and `PORT` (default 8080). The port keeps both. Recording runs the app in production mode (`APP_ENV=test`) against the emulator.
Consequences: Recordings are repeatable. Production behavior is unchanged. The dev-only login is not covered by recorded cases.

## ADR-010: An idiomatic Rust pass at the end
Status: accepted (2026-12-08)
Context: The port follows the Go code's structure so it can be compared with it.
Decision: After the switch to pure Rust, rework the code to be as idiomatic as possible: types instead of strings (view, list, day, session), error types, module layout, and merging crates that exist only for the port. Recorded cases must pass after each change.
Consequences: The port stays faithful until then. Resemblance to Go is not a goal afterwards.

## ADR-011: Improve ingredient parsing and the grocery list
Status: accepted (2026-12-08)
Context: The user asked for improvements. On 1047 real recipes, second amounts ("1/4 cup + 2 tbsp") were read as part of the name, so doubling under-bought; "or more", numbers typed against words and plurals after "in" were also wrong.
Decision: Fixed in Go (`go-prep-for-rust`) and Rust together: 46 of 4309 distinct real lines changed, all of the targeted shapes. "or" alternatives stay as written. `nom` suits the leading amount, unit and package-size grammar, not the word-level cleanup: use it for that part in the idiomatic pass.
Consequences: Grocery text differs from the version deployed until that branch is merged.

## ADR-012: Tracing that works with Cloud Trace
Status: accepted (2026-12-08)
Context: The user wants full tracing compatible with Google Cloud Trace, with spans where appropriate.
Decision: A step of its own after the switch to pure Rust, with the idiomatic pass (ADR-010): `tracing` spans for requests, Firestore calls, the recipe listener, Anthropic and Google calls, and rendering; exported so Cloud Trace shows them, joined to the incoming trace context, with logs carrying the trace id.
Consequences: No behavior change. Research the exporter and Cloud Run setup when the step starts.

## ADR-013: Templates use `rsx!`
Status: accepted (2026-12-08)
Context: The templates were first written with `maud!`; the user wants `rsx!`.
Decision: All hypertext templates use `rsx!`.
Consequences: Same output and type checks (1685/1685 comparisons unchanged).

## ADR-014: Waive 2 obligations
Status: accepted (2026-12-08)
Context: no recorded case exercises 2 obligations: `error:db/db.go#GetToken:return "", err`, `export:db/db.go#GetToken`
Decision: waived, because Dead code: nothing calls GetToken, so it was not ported.
Consequences: `app lift` no longer stops on them, and nothing proves the lifted program reproduces them; delete the entry from the decisions file to make them block again

## ADR-015: Waive 9 obligations
Status: accepted (2026-12-08)
Context: no recorded case exercises 9 obligations: `error:db/db.go#GetStateFromId:return dbuser, err`, `error:db/db.go#GetStateFromId:return state, err`, `error:db/db.go#GetStateFromId:return state, err~2`, `error:handlers/auth.go#HandleDevLogin:return err`, `error:handlers/auth.go#HandleDevLogin:return err~2`, `error:handlers/auth.go#HandleOAuth2Callback:return err`, `error:handlers/auth.go#HandleOAuth2Callback:return err~2`, `export:db/db.go#GetStateFromId`, `export:handlers/auth.go#HandleDevLogin`
Decision: waived, because Reached only through real Google sign-in or the dev-only login. Rust is covered by a stand-in Google test (rust/web/src/auth.rs) and rust/port/signin-test.sh.
Consequences: `app lift` no longer stops on them, and nothing proves the lifted program reproduces them; delete the entry from the decisions file to make them block again

## ADR-016: Waive 12 obligations
Status: accepted (2026-12-08)
Context: no recorded case exercises 12 obligations: `error:db/db.go#UpdateState:return err`, `error:handlers/recipe.go#AddRecipeToDatabase:return err`, `error:handlers/recipe.go#AddRecipeToDatabase:return err~2`, `error:handlers/recipe.go#AddRecipeToDatabase:return err~3`, `error:handlers/recipe.go#AddRecipeToDatabase:return err~4`, `error:handlers/recipe.go#AddRecipeToDatabase:return err~5`, `error:handlers/recipe.go#AddRecipeToDatabase:return err~6`, `error:handlers/recipe.go#AddRecipeToDatabase:return err~7`, `error:handlers/recipe.go#GetRandomRecipes:return err`, `error:handlers/recipe.go#ReplaceRecipe:return err` and 2 more, listed in rust/obligations-decisions.toml
Decision: waived, because Failing database calls cannot be recorded. In Rust, refused saves, reads, queries and creates are tested to answer 500 without damaging data (rust/web/tests/db_failures.rs); undecodable ids or recipe documents and form parse errors are not simulated.
Consequences: `app lift` no longer stops on them, and nothing proves the lifted program reproduces them; delete the entry from the decisions file to make them block again

## ADR-017: Waive 8 obligations
Status: accepted (2026-12-08)
Context: no recorded case exercises 8 obligations: `error:db/db.go#GetClient:return nil, ctx, err`, `error:db/db.go#GetClient:return nil, ctx, fmt.Errorf(`, `error:views/assets.go#LoadAssetVersions:return err`, `error:views/assets.go#LoadAssetVersions:return err~2`, `error:views/assets.go#LoadAssetVersions:return filepath.WalkDir(dir, func(path string, d fs.DirEntry`, `export:db/db.go#DevSandbox`, `export:services/cache.go#NewRecipeCache`, `export:views/assets.go#LoadAssetVersions`
Decision: waived, because Runs only while the server starts. Rust exits with an error there; the sandbox check is unit tested and replay checks the hashed asset links.
Consequences: `app lift` no longer stops on them, and nothing proves the lifted program reproduces them; delete the entry from the decisions file to make them block again

## ADR-018: Waive 3 obligations
Status: accepted (2026-12-08)
Context: no recorded case exercises 3 obligations: `error:views/portprobe.go#RenderView:return "", errors.New("bad input")`, `error:views/portprobe.go#RenderView:return "", fmt.Errorf("unknown view %q", p.View)`, `error:views/portprobe.go#RenderView:return b.String(), err`
Decision: waived, because The comparison probe added for the port; it is not part of the app.
Consequences: `app lift` no longer stops on them, and nothing proves the lifted program reproduces them; delete the entry from the decisions file to make them block again

## ADR-019: Waive 1 obligation
Status: accepted (2026-12-08)
Context: no recorded case exercises 1 obligation: `error:handlers/admin.go#ProcessRecipeFile:return err~2`
Decision: waived, because An uploaded file that cannot be opened cannot be produced by a request.
Consequences: `app lift` no longer stops on it, and nothing proves the lifted program reproduces it; delete the entry from the decisions file to make it block again

## ADR-020: Attest 1 family: command
Status: accepted (2026-12-08)
Context: the ledger cannot prove this family complete (`command`: unknown, 0 listed, 1 not listed)
Decision: attested by a person, because The original has two commands, the server (main.go) and cmd/seed, and both are ported.
Consequences: `app lift` accepts the family as it is listed today; the attestation stops holding as soon as the ledger of the family changes, and a new one is then needed

## ADR-021: Attest 1 family: flag
Status: accepted (2026-12-08)
Context: the ledger cannot prove this family complete (`flag`: unknown, 0 listed, 1 not listed)
Decision: attested by a person, because The Go code defines no command line flags.
Consequences: `app lift` accepts the family as it is listed today; the attestation stops holding as soon as the ledger of the family changes, and a new one is then needed

## ADR-022: Attest 1 family: route
Status: accepted (2026-12-08)
Context: the ledger cannot prove this family complete (`route`: unknown, 0 listed, 1 not listed)
Decision: attested by a person, because Every route registered in main.go is run by at least one recorded request.
Consequences: `app lift` accepts the family as it is listed today; the attestation stops holding as soon as the ledger of the family changes, and a new one is then needed

## ADR-023: Attest 1 family: env
Status: accepted (2026-12-08)
Context: the ledger cannot prove this family complete (`env`: unknown, 0 listed, 1 not listed)
Decision: attested by a person, because Rust reads every variable the Go code reads, and ANTHROPIC_BASE_URL, which the Go SDK read itself.
Consequences: `app lift` accepts the family as it is listed today; the attestation stops holding as soon as the ledger of the family changes, and a new one is then needed

## ADR-024: Attest 1 family: export
Status: accepted (2026-12-08)
Context: the ledger cannot prove this family complete (`export`: partial, 58 listed, 1 not listed)
Decision: attested by a person, because The unscanned file is the browser script dist/app.js, kept unchanged. Methods and types are covered through the functions and requests that use them.
Consequences: `app lift` accepts the family as it is listed today; the attestation stops holding as soon as the ledger of the family changes, and a new one is then needed

## ADR-025: Attest 1 family: error-path
Status: accepted (2026-12-08)
Context: the ledger cannot prove this family complete (`error-path`: partial, 55 listed, 1 not listed)
Decision: attested by a person, because The unscanned file is the browser script dist/app.js, kept unchanged.
Consequences: `app lift` accepts the family as it is listed today; the attestation stops holding as soon as the ledger of the family changes, and a new one is then needed

## ADR-020: Test on a separate Cloud Run service, then replace the live one
Status: accepted (2026-12-08)
Context: A no-traffic revision would pin the live service's traffic and let test settings leak into later deploys.
Decision: Deploy Rust as `magenta-carrot-rust` for testing and benchmarks, with the live service's limits and secrets. When everything is done, Rust is deployed to the real `magenta-carrot` service.
Consequences: The test service uses the real database. Remove it after the switch.

Test services (2026-12-08): `magenta-carrot-rust` (us-west1, `REDIRECT_URL` pointing at itself) and `magenta-carrot-rust-central` (us-central1, to measure the distance to Firestore in `nam5`). Delete both after the switch.

## ADR-021: Idiomatic pass before the switch
Status: accepted (2026-12-08), supersedes the timing in ADR-010
Context: The user is the only user and asked for the pass now.
Decision: Reshape first with responses unchanged, proved by the recorded requests and results; bring each visible change to the user separately.
Consequences: Porting tools that need bridge crates stop applying. The recorded cases and golden results remain the check.

## ADR-022: Drop the behaviors kept only to match Go
Status: accepted (2026-12-08), supersedes ADR-004 for these
Context: The pass kept some Go and Echo habits so responses could be compared.
Decision: Adding a recipe is a POST. No CORS. Only plain numbers are quantities. Unknown addresses are 404 and wrong methods 405, without a login redirect. hypertext escapes the pages. `GET /api/recipes/all` and the unused spinner are gone. Static files are revalidated by ETag.
Consequences: The recorded cases were taken again from Rust after checking that all 40 differing cases came from these changes and none changed stored data.

## ADR-023: Tracing with Cloud Trace
Status: accepted (2026-12-08), carries out ADR-012
Context: `opentelemetry-gcloud-trace` is deprecated; its successor `gcloud-observability` 0.32 uses the same `gcloud-sdk` as `firestore`.
Decision: On Cloud Run (`K_SERVICE` set), export spans through the Cloud Trace API, sample every request, join the incoming `traceparent`, and write Cloud Logging JSON linked to traces. Spans: request (named by route), authentication, each database method with Firestore's own call spans, rendering, grocery math, search, Google and Anthropic calls, startup. Queries stay out of spans. Static files are not traced.
Consequences: The service account needs `roles/cloudtrace.agent`. With request-based CPU billing, spans may arrive late; check on the test service.

## ADR-024: Random picks come from the recipe cache
Status: accepted (2026-12-08)
Context: Add random and swap read the id list and then each recipe from Firestore (as Go does), 340 of 601 ms in one production trace, though every recipe is already in memory.
Decision: Pick from the cache. An empty cache is an error. The `ids` document is still written when a recipe is added.
Consequences: No reads to pick. Any stored recipe can be picked, whether or not it is in `ids`.

## ADR-025: Smoothness (carries out ADR-008)
Status: accepted (2026-12-09)
Context: Every action saved, rendered the whole page and replaced `#page`, so the screen flashed, lost scroll and focus, and waited on the 160–190 ms write. The tabs were full page loads.
Decision: Keep the server rendering whole pages, and change how they are applied.
- Morphing: a page is merged into the one on screen with Alpine's morph (`hx-swap="alpine-morph"`, an htmx extension in `app.js`), so scroll, focus, typed text and Alpine state stay. Elements are keyed (`data-drag`, `data-key`) so a different recipe never inherits another's cooking state.
- Navigation: the tabs and plan tiles fetch `/api/view` and push the URL; the links still work without scripts.
- Transitions: htmx's View Transitions. Tiles carry `view-transition-name`, so they slide to where they went; moving between pages cross-fades for 140 ms. Reduced motion turns it off.
- Answering first (`data-optimistic`): toggles and day chips flip, a removed recipe leaves, a planned tile moves, and Random or a picked recipe shows placeholder tiles, all before the server answers. Toggles draw both states and let `aria-pressed` choose. The answer is what stays; when several are waiting only the last is applied, so nothing flickers back. A failed action says so and fetches the saved page.
- Returning to the tab fetches and morphs the page in place after 30 s away, not a reload. An ended session reloads to the sign-in.
Consequences: Page markup changed, so `tests/golden/views.jsonl` (`BLESS=1 cargo test --test golden_views`) and `app-cases/` were recorded again. `rust/port/ui-test.sh` drives a headless browser against a local app. Back and forward still reload the page (htmx's history cache is off). The server does not yet send only the part that changed.

## ADR-026: One meals page instead of Plan and Recipes
Status: accepted (2026-12-09)
Context: Adding recipes was on the Plan page, but swapping and removing were on the Recipes page, so planning meant going back and forth.
Decision: `/` is one page: your meals on the left, the recipe on the right (on a phone, the list, and a recipe opens over it). The Plan page and its seven-column board are gone; `/recipes` still opens the same page for old links. On the left: search, Random, the week and its arrows, and the meals with Not planned first, since that is where new ones land. Each row has Swap and Remove (always on a phone, on hover with a mouse) and can be dragged to a day. The recipe has the day choices, the grocery list and favorite buttons, and cooking. Favorites stay a tab of the same list. The bottom bar has Meals and Groceries. Adding with Random leaves the selection alone, so a phone stays on the list; picking one recipe from a search opens it.
Consequences: `plan_page`, `PlanData`, `plan_url`, the plan CSS and `View::Plan` are removed; any unknown `view` value means the meals page. `tests/golden/views.jsonl` lost the plan cases and everything else was recorded again. A week's days are listed one under another, not side by side, so the whole week is seen by scrolling.

## ADR-027: Alpine for instant feedback, and one address for a page and its part
Status: accepted (2026-12-09), replaces the `data-optimistic` handler of ADR-025
Context: The instant feedback of ADR-025 was a global click handler in `app.js`, driven by `data-optimistic` attributes: untyped, away from the buttons it changes, with its own count of unanswered requests. Moving between pages used `/api/view` and `hx-vals` to repeat what the address already said.
Decision:
- Each control says what it does in Alpine attributes (type-checked by hypertext). A toggle counts the taps the server hasn't answered, `taps`, and shows its server state (`data-on`) flipped when that is odd, so the answers of several quick taps can arrive in order without the control flickering. A group of day choices keeps `pick` until its answer. A row or the open recipe dims or leaves while its request is out. Random and a picked recipe add to a count, `adding`, that draws empty rows. The answer is morphed in and Alpine's `cloneNode` carries each control's state across, so a bound attribute is the same before and after.
- A control whose result is on screen has its own `hx-swap="alpine-morph"`, which has no transition; the body's default keeps `transition:true`.
- A page is its address. `/`, `/recipes` and `/groceries` answer a request with `HX-Request: true` with the contents of `#page` alone, and a browser with the document; both say `Vary: hx-request`. Links and buttons are `hx-get=(address) hx-push-url="true" hx-params="none"` (no `hx-vals`, and nothing from `hx-include` added to the address). `/api/view` is gone. Returning to the tab fetches `location`.
- What stays in `app.js` is what attributes can't say: the morph itself, moving a row when a day is chosen (a `move-recipe` event), dragging, the toast, failures, and the sign-in redirect.
Consequences: `app.js` is about 80 lines shorter. A request to `/api/view` is a 404. `make-fixtures.py` records `HX-Request` cases in its place.

## ADR-028: The Go app is removed
Status: accepted (2026-12-09)
Context: The Rust app has been live since 2026-12-09, and the app is for one person who prefers Rust.
Decision: Delete the Go code (`main.go`, `handlers/`, `services/`, `db/`, `middlewares/`, `cmd/`, the templ views, `go.mod`), its tooling (`.air.toml`, `app.yaml`, the Tailwind 3 `package.json` and config) and `rust/port/original.sh`. Go and templ leave `devenv.nix`. The scripts that loaded sample data with the Go seed tool use `cargo run --bin seed`. The path-traversal requests in the recorded cases ask for `Cargo.toml` instead of `go.mod`.
Consequences: The Go app can be read in git history before this commit, and the last Go revision stays on Cloud Run as `magenta-carrot-00027-9zb`. Comments such as "Port of `main.go`" in `src/` now point at files in history. The ignored recipe export moved from `services/testdata/` to `testdata/`.

## ADR-029: The live service moves to us-central1
Status: accepted (2026-12-09)
Context: Firestore is in `nam5`, and a benchmark showed 25 to 30 ms less server time per page from us-central1.
Decision: Create `magenta-carrot` in us-central1 with the same image and settings (1 CPU, 128 MB, one instance, the same service account and secrets), move the domain mapping for recipes.jacobjasmin.com to it, and deploy there from the workflow. The domain's CNAME (`ghs.googlehosted.com`) and the Google redirect address did not change.
Consequences: A domain mapping lives in one region, so it was deleted in us-west1 and created in us-central1. Google kept routing the domain to the old service for about 10 minutes, then Cloudflare answered 525 for about 12 minutes until the new certificate reached Google's servers. The Artifact Registry stays in us-west4. The old us-west1 service is kept, idle, as a rollback until it is deleted.
