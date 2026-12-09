# Run these inside the devenv shell (direnv loads it).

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

# Run the tests.
test:
    cargo test

# Formatting and clippy, with warnings as errors.
lint:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings

# Format the Rust code.
fmt:
    cargo fmt

# Load the sample recipes into the emulator.
seed: _emulator-only
    cargo run --bin seed

# Build the stylesheet once.
css:
    tailwindcss -i dist/main.css -o dist/tailwind.css

# Build the production image.
docker:
    docker build -t carrot .

# The emulator by itself, for `verify` (`just dev` already runs one).
emulator:
    rust/port/emulator.sh

# The tests that need an emulator. Run `just emulator` in another terminal.
verify:
    cargo test
    rust/port/replay.sh
    rust/port/db-test.sh
    cargo build --release --bin carrot
    rust/port/signin-test.sh target/release/carrot
    rust/port/failure-test.sh
    rust/port/trace-test.sh

# Never let a local command reach the real database.
_emulator-only:
    @test -n "${FIRESTORE_EMULATOR_HOST:-}" || { echo "FIRESTORE_EMULATOR_HOST is not set: use the devenv shell"; exit 1; }

# Drive a local app (APP_ENV=development PORT=8090, against the emulator) in a headless browser.
ui-test:
    rust/port/ui-test.sh
