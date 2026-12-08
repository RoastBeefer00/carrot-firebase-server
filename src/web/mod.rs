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
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{delete, get, post};

pub use auth::Google;
use error::Error;
use extract::CurrentUser;
use http::Params;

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
    #[error("Failed to hash static files: {0}")]
    Assets(std::io::Error),
}

struct App {
    db: Db,
    cache: RecipeCache,
    sessions: Sessions,
    google: Google,
    anthropic: admin::Anthropic,
    secure_cookies: bool,
    dist: PathBuf,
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
    // Local development skips the versions: the CSS is rebuilt without a restart.
    if var("APP_ENV") != "development" {
        crate::views::load_asset_versions(&dist).map_err(StartError::Assets)?;
    }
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
        dist,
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

/// The routes. Those needing a signed-in user take [`CurrentUser`]; so does the
/// fallback, so an unknown address sends a signed-out visitor to the login page.
fn routes(app: Arc<App>) -> Router {
    let sandbox = crate::db::dev_sandbox();
    let router = Router::new()
        .route("/", get(pages::index))
        .route("/recipes", get(pages::recipes_page))
        .route("/groceries", get(pages::groceries_page))
        .route("/admin", get(admin::page))
        .route("/api/view", get(pages::view))
        .route("/api/groceries", get(pages::grocery_drawer))
        .route("/api/plan/day/{id}", post(pages::set_day))
        .route("/api/plan/swap/{id}", post(pages::swap_days))
        .route("/api/recipes/add", get(admin::add_recipe))
        .route(
            "/api/recipes/all",
            get(recipes::all).delete(recipes::delete_all),
        )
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
    let router = if sandbox {
        router.route("/login", get(auth::dev_login))
    } else {
        router
            .route("/login", get(auth::login))
            .route("/oauth2/callback", get(auth::callback))
    };
    router
        .fallback(not_found)
        .method_not_allowed_fallback(not_found)
        .with_state(app)
}

async fn not_found(_: CurrentUser) -> Error {
    Error::not_found()
}

/// What happens around every request, before it is routed: one trailing slash is
/// dropped, static files get their cache policy, then CORS and the rate limit.
async fn edge(State(app): State<Arc<App>>, mut request: Request, next: Next) -> Response {
    let started = std::time::Instant::now();
    let method = request.method().clone();
    let uri = request.uri().clone();

    let mut path = uri.path().to_string();
    if path.len() > 1 && path.ends_with('/') {
        path.pop();
        let target = match uri.query() {
            Some(query) => format!("{path}?{query}"),
            None => path.clone(),
        };
        if let Ok(trimmed) = target.parse() {
            *request.uri_mut() = trimmed;
        }
    }
    let cache_control = path.starts_with("/dist/").then(|| {
        let query = Params::parse(uri.query().unwrap_or_default());
        if query.get("v").is_empty() {
            "no-cache"
        } else {
            "public, max-age=31536000, immutable"
        }
    });
    let origin = request.headers().contains_key(header::ORIGIN)
        && !request.headers()[header::ORIGIN].is_empty();
    let static_route = path.starts_with("/dist");
    // Only GET is routed: HEAD gets the same answer as an unknown method.
    if method == Method::HEAD
        && let Ok(unrouted) = Method::from_bytes(b"X-HEAD")
    {
        *request.method_mut() = unrouted;
    }

    let mut response = if method == Method::OPTIONS {
        http::preflight(&request, static_route)
    } else {
        let mut response = if !app.limiter.allow(&http::client_address(&request)) {
            http::message(StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded")
        } else if let Some(file) = path.strip_prefix("/dist") {
            assets::serve(&app.dist, file, &path, request).await
        } else {
            let mut response = next.run(request).await;
            // The router names the allowed methods; this app answers "not found".
            response.headers_mut().remove(header::ALLOW);
            response
        };
        let headers = response.headers_mut();
        headers.insert(header::VARY, HeaderValue::from_static("Origin"));
        if origin {
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_static("*"),
            );
        }
        response
    };
    if let Some(value) = cache_control {
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
    }
    if method == Method::HEAD {
        *response.body_mut() = axum::body::Body::empty();
        if response.status().is_client_error() || response.status().is_server_error() {
            response.headers_mut().remove(header::CONTENT_TYPE);
        }
    }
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
