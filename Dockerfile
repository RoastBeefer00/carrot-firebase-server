######################################
# STAGE 1: Tailwind CSS
######################################
FROM debian:12-slim AS css
WORKDIR /app

RUN apt-get update && apt-get install -y curl ca-certificates && rm -rf /var/lib/apt/lists/*

# The standalone CLI, at the version `devenv.nix` provides. Kept outside /app,
# which Tailwind scans for class names: scanning its own binary bloats the CSS.
ARG TARGETARCH
ARG TAILWIND_VERSION=v4.2.4
RUN arch=$([ "$TARGETARCH" = arm64 ] && echo arm64 || echo x64) && \
    curl -fsSLo /usr/local/bin/tailwindcss "https://github.com/tailwindlabs/tailwindcss/releases/download/${TAILWIND_VERSION}/tailwindcss-linux-${arch}" && \
    chmod +x /usr/local/bin/tailwindcss

# Tailwind finds class names by scanning the templates.
COPY dist/main.css ./dist/
COPY rust/views/src ./rust/views/src
RUN tailwindcss -i ./dist/main.css -o ./dist/tailwind.css --minify

######################################
# STAGE 2: Rust build
######################################
FROM rust:1.94-bookworm AS build
WORKDIR /app

COPY rust/text ./rust/text
COPY rust/core ./rust/core
COPY rust/views ./rust/views
COPY rust/db ./rust/db
COPY rust/web ./rust/web
RUN cargo build --release --locked --manifest-path rust/web/Cargo.toml --bin carrot

######################################
# STAGE 3: Runtime
######################################
FROM gcr.io/distroless/cc-debian12
WORKDIR /app

COPY --from=build /app/rust/web/target/release/carrot ./carrot
COPY dist ./dist
COPY --from=css /app/dist/tailwind.css ./dist/tailwind.css

EXPOSE 8080
CMD ["/app/carrot"]
