//! Port of `main.go`: configuration, logging and the server.

#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::serve::ListenerExt;

use tracing_subscriber::EnvFilter;

async fn shutdown() {
    use tokio::signal::unix::{SignalKind, signal};
    // Cloud Run stops a container with SIGTERM.
    let terminate = async {
        match signal(SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(error) => {
                tracing::warn!(%error, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        () = terminate => {}
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let app = carrot_web::app(PathBuf::from("dist")).await?;
    if carrot_db::dev_sandbox() {
        tracing::info!("dev sandbox: Firestore emulator and local login, Google OAuth disabled");
    }
    let port = std::env::var("PORT")
        .ok()
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "8080".into());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await?
        // Without this a response written in two pieces, as files are, waits
        // about 40ms for the client to acknowledge the first.
        .tap_io(|stream| {
            if let Err(error) = stream.set_nodelay(true) {
                tracing::debug!(%error, "cannot set TCP_NODELAY");
            }
        });
    tracing::info!("listening on port {port}");
    axum::serve(
        listener,
        // The rate limiter falls back to the peer's address.
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    // As godotenv does: read `.env` if there is one, never replacing what is set.
    let dotenv = dotenvy::dotenv();
    let development = std::env::var("APP_ENV").is_ok_and(|v| v == "development");
    let level = if development { "debug" } else { "info" };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        // Other crates stay quiet even in development.
        EnvFilter::new(format!(
            "warn,carrot={level},carrot_web={level},carrot_db={level}"
        ))
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(development)
        .init();
    if dotenv.is_err() {
        tracing::info!("no .env file, using the environment");
    }
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "cannot run");
            std::process::ExitCode::FAILURE
        }
    }
}
