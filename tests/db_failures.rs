//! What the app does when Firestore fails partway through a request: it must
//! answer with an error, and must not report success or damage stored data.
//!
//! A proxy sits between the app and the emulator and refuses chosen calls, so
//! the app under test is exactly the production one. Run with
//! `rust/port/failure-test.sh`, which points `FIRESTORE_EMULATOR_HOST` at the
//! proxy and `UPSTREAM_EMULATOR` at the emulator.

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Empty, Full};
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tower::ServiceExt;

type ProxyBody = BoxBody<Bytes, hyper::Error>;

/// Refuses calls whose method and document path both match, and counts them.
#[derive(Default)]
struct Rule {
    method: &'static str,
    path: &'static str,
    refused: usize,
}

type Rules = Arc<Mutex<Rule>>;

fn full(bytes: Bytes) -> ProxyBody {
    Full::new(bytes).map_err(|never| match never {}).boxed()
}

async fn forward(
    request: Request<Incoming>,
    upstream: String,
    rules: Rules,
) -> Result<Response<ProxyBody>, Box<dyn std::error::Error + Send + Sync>> {
    let method = request
        .uri()
        .path()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string();
    let (mut parts, body) = request.into_parts();
    // The listener's stream never ends, so only single calls are read in full.
    let body = if method == "Listen" {
        body.boxed()
    } else {
        let bytes = body.collect().await?.to_bytes();
        let mut rule = rules.lock().expect("rules");
        let matches = !rule.method.is_empty()
            && method == rule.method
            && bytes
                .windows(rule.path.len())
                .any(|w| w == rule.path.as_bytes());
        if matches {
            rule.refused += 1;
            // gRPC status 13, INTERNAL, which the client does not retry.
            return Ok(Response::builder()
                .header("content-type", "application/grpc")
                .header("grpc-status", "13")
                .header("grpc-message", "refused by the test")
                .body(Empty::new().map_err(|never| match never {}).boxed())?);
        }
        full(bytes)
    };
    let stream = tokio::net::TcpStream::connect(&upstream).await?;
    let (mut sender, connection) =
        hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(stream)).await?;
    tokio::spawn(connection);
    let path = parts.uri.path_and_query().map_or("/", |p| p.as_str());
    parts.uri = format!("http://{upstream}{path}").parse()?;
    let response = sender
        .send_request(Request::from_parts(parts, body))
        .await?;
    Ok(response.map(BodyExt::boxed))
}

async fn proxy(listen: String, upstream: String, rules: Rules) {
    let listener = tokio::net::TcpListener::bind(&listen)
        .await
        .expect("the proxy port");
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.expect("a connection");
            let (upstream, rules) = (upstream.clone(), rules.clone());
            let service = hyper::service::service_fn(move |request| {
                let (upstream, rules) = (upstream.clone(), rules.clone());
                async move {
                    Ok::<_, Infallible>(forward(request, upstream, rules).await.unwrap_or_else(
                        |error| {
                            let mut response = Response::new(full(Bytes::from(error.to_string())));
                            *response.status_mut() = StatusCode::BAD_GATEWAY;
                            response
                        },
                    ))
                }
            });
            tokio::spawn(
                hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                    .serve_connection(TokioIo::new(stream), service),
            );
        }
    });
}

struct Harness {
    app: Router,
    db: carrot::db::Db,
    rules: Rules,
    user: String,
    admin: String,
}

impl Harness {
    async fn send(&self, cookie: &str, method: Method, path: &str) -> (StatusCode, String) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("cookie", format!("userid={cookie}"))
            .body(Body::empty())
            .expect("a request");
        let response = self.app.clone().oneshot(request).await.expect("a response");
        let status = response.status();
        let body = response
            .into_body()
            .collect()
            .await
            .expect("a body")
            .to_bytes();
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    /// Sends a request while one kind of call fails, and says whether it did.
    async fn failing(
        &self,
        (method, path): (&'static str, &'static str),
        cookie: &str,
        verb: Method,
        url: &str,
    ) -> (StatusCode, String, usize) {
        *self.rules.lock().expect("rules") = Rule {
            method,
            path,
            refused: 0,
        };
        let (status, body) = self.send(cookie, verb, url).await;
        let refused = std::mem::take(&mut *self.rules.lock().expect("rules")).refused;
        (status, body, refused)
    }
}

const ERROR: &str = "{\"message\":\"Internal Server Error\"}\n";

fn cookie(name: &str) -> String {
    let all: serde_json::Value =
        serde_json::from_str(include_str!("../rust/port/fixtures/cookies.json")).expect("cookies");
    all[name].as_str().expect(name).to_string()
}

async fn harness() -> Harness {
    let var = |name| std::env::var(name).unwrap_or_default();
    assert!(
        var("FIRESTORE_PROJECT_ID").starts_with("demo-"),
        "only a demo- project"
    );
    let rules = Rules::default();
    proxy(
        var("FIRESTORE_EMULATOR_HOST"),
        var("UPSTREAM_EMULATOR"),
        rules.clone(),
    )
    .await;
    let dist = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/dist"));
    Harness {
        app: carrot::web::app(dist).await.expect("the app"),
        db: carrot::db::Db::connect().await.expect("the emulator"),
        rules,
        user: cookie("user"),
        admin: cookie("admin"),
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the emulator; run rust/port/failure-test.sh"]
async fn database_failures_are_errors_and_change_nothing() {
    let h = harness().await;
    let (user, admin) = (h.user.as_str(), h.admin.as_str());
    let stored = || async { h.db.state("test-user").await.expect("the user") };

    // Something to act on.
    let (status, _) = h
        .send(user, Method::POST, "/api/recipes/pick/seed-tomato-soup")
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = h
        .send(
            user,
            Method::POST,
            "/api/recipes/favorites/seed-tomato-soup",
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let before = stored().await;

    // Every action that saves: the save fails.
    for (verb, url) in [
        (Method::POST, "/api/recipes/pick/seed-short-ribs"),
        (Method::POST, "/api/recipes/random"),
        (Method::POST, "/api/recipes/replace/seed-tomato-soup"),
        (Method::POST, "/api/recipes/week/seed-tomato-soup"),
        (Method::POST, "/api/recipes/groceries/seed-tomato-soup"),
        (Method::POST, "/api/recipes/favorites/seed-tomato-soup"),
        (Method::POST, "/api/recipes/search?search=pancake"),
        (
            Method::POST,
            "/api/plan/day/seed-tomato-soup?day=2026-12-10",
        ),
        (Method::DELETE, "/api/recipes/seed-tomato-soup"),
        (Method::DELETE, "/api/recipes/all"),
    ] {
        let (status, body, refused) = h
            .failing(("UpdateDocument", "/users/test-user"), user, verb, url)
            .await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::INTERNAL_SERVER_ERROR, ERROR),
            "{url}"
        );
        assert!(refused > 0, "{url}: the save was not attempted");
        assert_eq!(stored().await, before, "{url}");
    }

    // Picking another recipe: the list of ids, or the recipe itself, can't be read.
    for url in [
        "/api/recipes/random",
        "/api/recipes/replace/seed-tomato-soup",
    ] {
        for call in [("RunQuery", "ids"), ("GetDocument", "/recipes/")] {
            let (status, body, refused) = h.failing(call, user, Method::POST, url).await;
            assert_eq!(
                (status, body.as_str()),
                (StatusCode::INTERNAL_SERVER_ERROR, ERROR),
                "{url} {call:?}"
            );
            assert!(refused > 0, "{url} {call:?}: not attempted");
            assert_eq!(stored().await, before, "{url} {call:?}");
        }
    }

    // Reading the signed-in user fails: back to the login page, nothing written.
    let (status, _, refused) = h
        .failing(("GetDocument", "/users/test-user"), user, Method::GET, "/")
        .await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    assert!(refused > 0);
    assert_eq!(stored().await, before);

    // Adding a recipe is four calls, and each can fail.
    let add = "/api/recipes/add?name=Failing&time=1&ingredient%5B%5D=salt&step%5B%5D=Stir.";
    let ids = h.db.recipe_ids().await.expect("ids");
    for call in [
        ("CreateDocument", "recipes"),
        ("UpdateDocument", "/recipes/"),
        ("GetDocument", "/ids/"),
        ("UpdateDocument", "/ids/"),
    ] {
        let (status, body, refused) = h.failing(call, admin, Method::POST, add).await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::INTERNAL_SERVER_ERROR, ERROR),
            "{call:?}"
        );
        assert!(refused > 0, "{call:?}: not attempted");
        // A recipe may be left behind, as in the original, but is never listed.
        assert_eq!(h.db.recipe_ids().await.expect("ids"), ids, "{call:?}");
    }

    // With nothing refused, the same requests work again.
    let (status, _) = h
        .send(
            user,
            Method::POST,
            "/api/recipes/groceries/seed-tomato-soup",
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(stored().await, before);
    let (status, _) = h.send(admin, Method::POST, add).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(h.db.recipe_ids().await.expect("ids").len(), ids.len() + 1);
}
