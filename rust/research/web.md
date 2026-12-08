# hypertext, OAuth, Anthropic, AES-GCM

## hypertext 0.12.1 (https://docs.rs/hypertext/latest/hypertext/)
- Text escapes `& < >`; attributes also escape `"`. templ escapes quotes too (check its runtime): expect `'` and `"` differences in text, which ADR-004 says to raise with the user.
- Enable features `htmx`, `alpine`, `axum`: htmx and Alpine attributes are in the prelude and type-checked. Quote only `x-transition.opacity`. SVG needs `define_elements!` (`path d=".." {}`).
- `name` alone renders a boolean attribute; `name[cond]` and `name=[option]` are conditional.

## OAuth: `oauth2` 5.0.0 (https://docs.rs/oauth2/latest/oauth2/)
- Disable redirects on the HTTP client. The Go app uses no PKCE and no offline access: keep the same authorization URL.

## Anthropic (https://platform.claude.com/docs/en/api/messages)
- No official Rust SDK: call `POST /v1/messages` with reqwest. Honor `ANTHROPIC_BASE_URL` as the Go SDK does (recording depends on it).
- Haiku accepts forced `tool_choice`. Copy the exact request the Go SDK sends from the recorded effects, headers included.

## AES-GCM: `aes-gcm` (https://docs.rs/aes-gcm/latest/aes_gcm/)
- Cookie is URL-safe base64 (padded) of 12-byte nonce, ciphertext, 16-byte tag. Test by decrypting a cookie made by Go.

## Fuzzy search
- Port `github.com/sahilm/fuzzy@v0.1.2` `fuzzy.go` itself (about 150 lines, read from the Go module cache) so ranking is identical. No crate.
