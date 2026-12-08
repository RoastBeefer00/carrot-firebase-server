# Run these inside the devenv shell (direnv loads it).

crates := "text core views db web"

# List the commands.
default:
    @just --list

# Everything for local work: emulator, sample data, CSS and the app with reload.
dev:
    devenv up

# The app alone, reloading with bacon (needs the emulator).
run: _emulator-only
    bacon run

# Lint, or test, again on every change.
watch job="clippy":
    bacon {{job}}

# Every crate's tests.
test:
    for c in {{crates}}; do cargo test --manifest-path rust/$c/Cargo.toml || exit 1; done

# Formatting and clippy, with warnings as errors.
lint:
    for c in {{crates}}; do \
      cargo fmt --manifest-path rust/$c/Cargo.toml --check && \
      cargo clippy --manifest-path rust/$c/Cargo.toml --all-targets -- -D warnings || exit 1; \
    done

# Format the Rust code.
fmt:
    for c in {{crates}}; do cargo fmt --manifest-path rust/$c/Cargo.toml; done

# Load the sample recipes into the emulator.
seed: _emulator-only
    cargo run --manifest-path rust/db/Cargo.toml --bin seed

# Build the stylesheet once.
css:
    tailwindcss -i dist/main.css -o dist/tailwind.css

# Build the production image.
docker:
    docker build -t carrot .

# The emulator by itself, for `verify` (`just dev` already runs one).
emulator:
    rust/port/emulator.sh

# Compare with the Go original. Needs `just emulator` in another terminal.
verify:
    rust-anything gate rust/services-rs
    rust-anything gate rust/views-rs
    rust/port/replay.sh
    rust/port/db-test.sh
    rust/port/signin-test.sh rust/web/target/release/carrot
    rust/port/failure-test.sh

# Never let a local command reach the real database.
_emulator-only:
    @test -n "${FIRESTORE_EMULATOR_HOST:-}" || { echo "FIRESTORE_EMULATOR_HOST is not set: use the devenv shell"; exit 1; }
