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
