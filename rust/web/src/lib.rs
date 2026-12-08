//! The server: Go's `main.go`, `handlers/` and `middlewares/`.
//!
//! Requests are dispatched by hand, because the original's behavior around its
//! routes (see [`serve`]) is Echo's, not any router's.

#![forbid(unsafe_code)]

mod admin;
mod assets;
mod auth;
mod echo;
mod limit;
mod pages;
mod recipes;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use carrot_core::state::State as UserState;
use carrot_db::session::Sessions;
use carrot_db::{Db, RecipeCache};
use jiff::civil::Date;

pub use auth::Google;
use echo::{Params, Reply};

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(
        "Missing required environment variables (GOOGLE_CLIENT_ID, GOOGLE_CLIENT_SECRET, REDIRECT_URL, ENCRYPTION_KEY_BASE64)"
    )]
    MissingGoogle,
    #[error("Missing required environment variable: ANTHROPIC_API_KEY")]
    MissingAnthropic,
    #[error(transparent)]
    Key(#[from] carrot_db::session::Error),
    #[error(transparent)]
    Db(#[from] carrot_db::Error),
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
        carrot_views::load_asset_versions(&dist).map_err(StartError::Assets)?;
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
    Ok(Router::new()
        .fallback(handle)
        .layer(tower_http::catch_panic::CatchPanicLayer::custom(|_| {
            echo::error(StatusCode::INTERNAL_SERVER_ERROR)
        }))
        .with_state(app))
}

async fn handle(State(app): State<Arc<App>>, request: Request) -> Response {
    let started = std::time::Instant::now();
    let method = request.method().clone();
    let uri = request.uri().clone();
    let head = method == Method::HEAD;
    let mut response = serve(app, request).await;
    // Echo reports an error to HEAD with the status alone.
    if head {
        *response.body_mut() = axum::body::Body::empty();
        if response.status().is_client_error() || response.status().is_server_error() {
            response.headers_mut().remove(header::CONTENT_TYPE);
        }
    }
    tracing::info!(%method, %uri, status = response.status().as_u16(), latency = ?started.elapsed(), "req");
    response
}

/// Echo's order: the trailing slash goes, static files get their cache policy,
/// then CORS, then the rate limit, then the route.
async fn serve(app: Arc<App>, request: Request) -> Response {
    let mut path = request.uri().path().to_string();
    if path.len() > 1 && path.ends_with('/') {
        path.pop();
    }
    let cache_control = path.starts_with("/dist/").then(|| {
        let versioned = Params::parse(request.uri().query().unwrap_or_default());
        if versioned.get("v").is_empty() {
            "no-cache"
        } else {
            "public, max-age=31536000, immutable"
        }
    });
    let origin = request.headers().get(header::ORIGIN).cloned();
    let static_route = path.starts_with("/dist");

    let mut response = if request.method() == Method::OPTIONS {
        echo::preflight(&request, static_route)
    } else {
        let mut response = if app.limiter.allow(&echo::client_address(&request)) {
            route(app, path, request).await
        } else {
            echo::message(StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded")
        };
        let headers = response.headers_mut();
        headers.insert(header::VARY, HeaderValue::from_static("Origin"));
        if origin.is_some_and(|o| !o.is_empty()) {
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
    response
}

async fn route(app: Arc<App>, path: String, request: Request) -> Response {
    if let Some(file) = path.strip_prefix("/dist") {
        return assets::serve(&app.dist, file, &path, request).await;
    }
    let get = request.method() == Method::GET;
    let sandbox = carrot_db::dev_sandbox();
    if get && path == "/login" {
        return if sandbox {
            auth::dev_login(&app).await.into_response()
        } else {
            auth::login(&app).into_response()
        };
    }
    if get && path == "/oauth2/callback" && !sandbox {
        // Taken out of the request first: a request can't be borrowed across an await.
        let query = request.uri().query().unwrap_or_default().to_string();
        let state_cookie = echo::cookie(&request, auth::STATE_COOKIE);
        return auth::callback(&app, &query, state_cookie)
            .await
            .into_response();
    }
    // Everything else, routes that don't exist included, needs a signed-in user.
    match signed_in(&app, request, path).await {
        Ok((context, route)) => route_signed_in(context, route).await.into_response(),
        Err(redirect) => redirect,
    }
}

/// A request from a signed-in user.
struct Context {
    app: Arc<App>,
    state: UserState,
    today: Date,
    request: echo::Parts,
}

/// Loads the user's state, or redirects to the login page.
async fn signed_in(
    app: &Arc<App>,
    request: Request,
    path: String,
) -> Result<(Context, (Method, String)), Response> {
    let login = || echo::redirect(StatusCode::TEMPORARY_REDIRECT, "/login");
    let uid = echo::cookie(&request, carrot_db::session::COOKIE_NAME)
        .and_then(|value| app.sessions.open(&value).ok())
        .ok_or_else(login)?;
    let mut state = app.db.state(&uid).await.map_err(|error| {
        tracing::info!(%error, "no state for the session");
        login()
    })?;
    state.dedupe_recipes();
    for i in 0..state.recipes.len() {
        state.recipes[i].favorite = state.is_favorite(&state.recipes[i].id);
    }

    // The browser writes its time zone URL-encoded.
    let zone = echo::cookie(&request, "tz")
        .and_then(|v| echo::path_unescape(&v))
        .unwrap_or_default();
    let today = carrot_core::days::today(&zone);
    // Plans saved before days had dates are moved onto this week, once.
    if state.migrate_legacy_days(carrot_core::days::week_start(today))
        && let Err(error) = app.db.save_state(&state).await
    {
        tracing::warn!(%error, email = state.user.email, "failed to save migrated days");
    }

    let method = request.method().clone();
    let request = echo::Parts::read(request).await;
    let context = Context {
        app: app.clone(),
        state,
        today,
        request,
    };
    Ok((context, (method, path)))
}

async fn route_signed_in(context: Context, (method, path): (Method, String)) -> Reply {
    let decoded = echo::path_unescape(&path).unwrap_or_else(|| path.clone());
    let segments: Vec<&str> = decoded.split('/').skip(1).collect();
    match (method.as_str(), segments.as_slice()) {
        ("GET", [""]) => pages::index(context),
        ("GET", ["recipes"]) => pages::recipes_page(context),
        ("GET", ["groceries"]) => pages::groceries_page(context),
        ("GET", ["admin"]) => admin::page(context),
        ("GET", ["api", "view"]) => pages::view(context),
        ("GET", ["api", "groceries"]) => pages::grocery_drawer(context),
        ("POST", ["api", "plan", "day", id]) => pages::set_day(context, id).await,
        ("POST", ["api", "plan", "swap", id]) => pages::swap_days(context, id).await,
        ("GET", ["api", "recipes", "add"]) => admin::add_recipe(context).await,
        ("GET", ["api", "recipes", "all"]) => recipes::all(context),
        ("GET", ["api", "recipes", "favorites"]) => recipes::favorites(),
        ("GET", ["api", "recipes", "typeahead"]) => recipes::typeahead(context),
        ("POST", ["api", "recipes", "random"]) => recipes::random(context).await,
        ("POST", ["api", "recipes", "search"]) => recipes::search(context).await,
        ("POST", ["api", "recipes", "file"]) => admin::process_file(context).await,
        ("DELETE", ["api", "recipes", "all"]) => recipes::delete_all(context).await,
        ("DELETE", ["api", "recipes", id]) if !id.is_empty() => recipes::delete(context, id).await,
        ("POST", ["api", "recipes", action, id]) if !id.is_empty() => match *action {
            "replace" => recipes::replace(context, id).await,
            "favorites" => recipes::toggle_favorite(context, id).await,
            "pick" => recipes::pick(context, id).await,
            "groceries" => recipes::toggle_groceries(context, id).await,
            "week" => recipes::toggle_in_week(context, id).await,
            _ => Reply::Status(StatusCode::NOT_FOUND).into_error(),
        },
        _ => Reply::Status(StatusCode::NOT_FOUND).into_error(),
    }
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
