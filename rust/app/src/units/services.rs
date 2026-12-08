//! Glue from the front door to the Rust app (`carrot-web`), which answers every
//! route. `services-rs` is only the unit these routes are wired under.

use std::collections::HashMap;
use std::path::Path;

use axum::Router;
use axum::extract::Request;
use axum::response::Response;
use tokio::sync::OnceCell;
use tower::ServiceExt;

static APP: OnceCell<Router> = OnceCell::const_new();

/// While the port is under way this build only ever touches the emulator.
fn require_emulator() {
    let emulator = std::env::var("FIRESTORE_EMULATOR_HOST").unwrap_or_default();
    let project = std::env::var("FIRESTORE_PROJECT_ID").unwrap_or_default();
    assert!(
        !emulator.is_empty() && project.starts_with("demo-"),
        "refusing to start: set FIRESTORE_EMULATOR_HOST and a demo- FIRESTORE_PROJECT_ID (rust/port/env.sh)"
    );
}

async fn start() -> Router {
    require_emulator();
    let dist = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../dist"));
    carrot_web::app(dist.to_path_buf())
        .await
        .expect("starting the app")
}

/// `route` is the route as wired (`*`), `_params` its path parameters.
pub async fn handle(_route: &str, _params: HashMap<String, String>, req: Request) -> Response {
    let app = APP.get_or_init(start).await.clone();
    match app.oneshot(req).await {
        Ok(response) => response,
        Err(never) => match never {},
    }
}
