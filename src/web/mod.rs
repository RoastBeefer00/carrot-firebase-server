//! The server: routes, and what surrounds every request.

mod admin;
mod assets;
mod auth;
mod error;
mod extract;
mod http;
mod limit;
mod pages;
mod recipes;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::db::session::Sessions;
use crate::db::{Db, RecipeCache};
use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{delete, get, post};

pub use auth::Google;

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(
        "Missing required environment variables (GOOGLE_CLIENT_ID, GOOGLE_CLIENT_SECRET, REDIRECT_URL, ENCRYPTION_KEY_BASE64)"
    )]
    MissingGoogle,
    #[error("Missing required environment variable: ANTHROPIC_API_KEY")]
    MissingAnthropic,
    #[error(transparent)]
    Key(#[from] crate::db::session::Error),
    #[error(transparent)]
    Db(#[from] crate::db::Error),
    #[error("Failed to read static files: {0}")]
    Assets(std::io::Error),
}

struct App {
    db: Db,
    cache: RecipeCache,
    sessions: Sessions,
    google: Google,
    anthropic: admin::Anthropic,
    secure_cookies: bool,
    assets: assets::Assets,
    limiter: limit::RateLimiter,
    /// Keeps the recipe listener running.
    _listener: Box<dyn Send + Sync>,
}

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// Chooses the TLS crypto library. Dependencies bring in two, so rustls cannot
/// pick one by itself and would panic on the first HTTPS connection.
pub fn install_crypto_provider() {
    // Fails only if one is already installed, which is as good.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// The application, configured from the environment. `dist` holds the static
/// files.
pub async fn app(dist: PathBuf) -> Result<Router, StartError> {
    install_crypto_provider();
    let google = Google::new(
        var("GOOGLE_CLIENT_ID"),
        var("GOOGLE_CLIENT_SECRET"),
        var("REDIRECT_URL"),
    );
    let key = var("ENCRYPTION_KEY_BASE64");
    if !google.is_configured() || key.is_empty() {
        return Err(StartError::MissingGoogle);
    }
    let api_key = var("ANTHROPIC_API_KEY");
    if api_key.is_empty() {
        return Err(StartError::MissingAnthropic);
    }
    let sessions = Sessions::new(&key)?;
    // Local development reads files as they change and links them unversioned.
    let production = var("APP_ENV") != "development";
    if production {
        crate::views::load_asset_versions(&dist).map_err(StartError::Assets)?;
    }
    let assets = assets::Assets::load(dist, production).map_err(StartError::Assets)?;
    let db = Db::connect().await?;
    let (cache, listener) = RecipeCache::start(&db).await?;
    if !cache.wait_ready(Duration::from_secs(10)).await {
        tracing::warn!("recipe cache not ready after 10s; serving with empty cache");
    }
    let listener = std::sync::Mutex::new(listener);
    let app = Arc::new(App {
        db,
        cache,
        sessions,
        google,
        anthropic: admin::Anthropic::new(api_key, var("ANTHROPIC_BASE_URL")),
        secure_cookies: var("INSECURE_COOKIES") != "true",
        assets,
        limiter: limit::RateLimiter::new(20.0, 20.0),
        _listener: Box::new(listener),
    });
    // The edge wraps the router, so it runs before a path is matched.
    Ok(Router::new()
        .fallback_service(routes(app.clone()))
        .layer(middleware::from_fn_with_state(app, edge))
        .layer(tower_http::catch_panic::CatchPanicLayer::custom(|_| {
            http::error(StatusCode::INTERNAL_SERVER_ERROR)
        })))
}

/// The routes. Those needing a signed-in user take [`CurrentUser`].
fn routes(app: Arc<App>) -> Router {
    let router = Router::new()
        .route("/", get(pages::index))
        .route("/recipes", get(pages::recipes_page))
        .route("/groceries", get(pages::groceries_page))
        .route("/admin", get(admin::page))
        .route("/dist/{*path}", get(assets::serve))
        .route("/api/view", get(pages::view))
        .route("/api/groceries", get(pages::grocery_drawer))
        .route("/api/plan/day/{id}", post(pages::set_day))
        .route("/api/plan/swap/{id}", post(pages::swap_days))
        .route("/api/recipes/add", post(admin::add_recipe))
        .route("/api/recipes/all", delete(recipes::delete_all))
        .route("/api/recipes/favorites", get(recipes::favorites))
        .route("/api/recipes/typeahead", get(recipes::typeahead))
        .route("/api/recipes/random", post(recipes::random))
        .route("/api/recipes/search", post(recipes::search))
        .route("/api/recipes/file", post(admin::process_file))
        .route("/api/recipes/{id}", delete(recipes::delete))
        .route("/api/recipes/replace/{id}", post(recipes::replace))
        .route(
            "/api/recipes/favorites/{id}",
            post(recipes::toggle_favorite),
        )
        .route("/api/recipes/pick/{id}", post(recipes::pick))
        .route(
            "/api/recipes/groceries/{id}",
            post(recipes::toggle_groceries),
        )
        .route("/api/recipes/week/{id}", post(recipes::toggle_in_week));
    // The sandbox signs in a local user; everywhere else, Google does.
    let router = if crate::db::dev_sandbox() {
        router.route("/login", get(auth::dev_login))
    } else {
        router
            .route("/login", get(auth::login))
            .route("/oauth2/callback", get(auth::callback))
    };
    router.with_state(app)
}

/// What happens around every request, before it is routed: one trailing slash is
/// dropped, then the rate limit applies.
async fn edge(State(app): State<Arc<App>>, mut request: Request, next: Next) -> Response {
    let started = std::time::Instant::now();
    let method = request.method().clone();
    let uri = request.uri().clone();

    if let Some(path) = uri.path().strip_suffix('/').filter(|p| !p.is_empty()) {
        let target = match uri.query() {
            Some(query) => format!("{path}?{query}"),
            None => path.to_string(),
        };
        if let Ok(trimmed) = target.parse() {
            *request.uri_mut() = trimmed;
        }
    }
    let response = if app.limiter.allow(&http::client_address(&request)) {
        next.run(request).await
    } else {
        http::message(StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded")
    };
    tracing::info!(%method, %uri, status = response.status().as_u16(), latency = ?started.elapsed(), "req");
    response
}

#[cfg(test)]
mod tls_tests {
    /// Real HTTPS to the two APIs the app calls, with no credentials: both must
    /// answer "unauthorized", which they can only do after a TLS handshake.
    #[tokio::test]
    #[ignore = "needs the network"]
    async fn https_works() {
        super::install_crypto_provider();
        let client = reqwest::Client::new();
        for url in [
            "https://www.googleapis.com/oauth2/v3/userinfo",
            "https://api.anthropic.com/v1/models",
        ] {
            let status = client.get(url).send().await.expect(url).status();
            assert_eq!(status.as_u16(), 401, "{url}");
        }
    }
}
