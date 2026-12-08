//! Google sign-in and the session cookie.

use std::sync::Arc;
use std::time::Duration;

use crate::model::state::{State, User};
use axum::extract::{RawQuery, State as AppState};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE;
use jiff::Timestamp;
use serde_json::Value;

use crate::web::App;
use crate::web::error::Error;
use crate::web::http::{self, Params};

pub(crate) const STATE_COOKIE: &str = "oauthstate";
const CALLBACK: &str = "/oauth2/callback";

/// Google's OAuth client, and where it is reached.
pub struct Google {
    client_id: String,
    client_secret: String,
    redirect_url: String,
    pub auth_url: String,
    pub token_url: String,
    pub userinfo_url: String,
}

impl Google {
    pub fn new(client_id: String, client_secret: String, redirect_url: String) -> Self {
        Self {
            client_id,
            client_secret,
            redirect_url,
            auth_url: "https://accounts.google.com/o/oauth2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            userinfo_url: "https://www.googleapis.com/oauth2/v3/userinfo".into(),
        }
    }

    pub(crate) fn is_configured(&self) -> bool {
        [&self.client_id, &self.client_secret, &self.redirect_url]
            .iter()
            .all(|v| !v.is_empty())
    }

    /// Where to send the browser, with the parameters in Go's sorted order.
    fn authorize(&self, state: &str) -> String {
        let query = |value: &str| {
            let mut out = String::new();
            for b in value.bytes() {
                match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                        out.push(char::from(b));
                    }
                    b' ' => out.push('+'),
                    b => out.push_str(&format!("%{b:02X}")),
                }
            }
            out
        };
        format!(
            "{}?client_id={}&redirect_uri={}&response_type=code&scope=openid+profile+email&state={}",
            self.auth_url,
            query(&self.client_id),
            query(&self.redirect_url),
            query(state)
        )
    }

    /// Exchanges the code for the signed-in user.
    #[tracing::instrument(name = "google.sign_in", skip_all, fields(otel.kind = "client"))]
    async fn user(&self, code: &str) -> Result<User, (StatusCode, String)> {
        let failed = |message: &str| (StatusCode::INTERNAL_SERVER_ERROR, message.to_string());
        let client = reqwest::Client::new();
        let token: Value = async {
            client
                .post(&self.token_url)
                .form(&[
                    ("client_id", self.client_id.as_str()),
                    ("client_secret", self.client_secret.as_str()),
                    ("code", code),
                    ("grant_type", "authorization_code"),
                    ("redirect_uri", self.redirect_url.as_str()),
                ])
                .send()
                .await?
                .error_for_status()?
                .json()
                .await
        }
        .await
        .map_err(|error: reqwest::Error| {
            tracing::error!(%error, "error exchanging code");
            failed("Failed to exchange code for token")
        })?;
        let access = token["access_token"]
            .as_str()
            .filter(|t| !t.is_empty())
            .ok_or_else(|| failed("Failed to exchange code for token"))?;

        let response = client
            .get(&self.userinfo_url)
            .bearer_auth(access)
            .send()
            .await
            .map_err(|_| failed("Failed to fetch user info"))?;
        if response.status() != reqwest::StatusCode::OK {
            let status = response.status().as_u16();
            return Err(failed(&format!(
                "Failed to fetch user info: status {status}"
            )));
        }
        let info: Value = response
            .json()
            .await
            .map_err(|_| failed("Failed to decode user info"))?;
        let claim = |name: &str, missing: &str| {
            info[name]
                .as_str()
                .filter(|v| !v.is_empty())
                .map(str::to_string)
                .ok_or_else(|| failed(missing))
        };
        Ok(User {
            uid: claim("sub", "User ID not found in user info")?,
            display_name: claim("name", "User name not found in user info")?,
            email: claim("email", "User email not found in user info")?,
        })
    }
}

/// A `Set-Cookie` line as `net/http` writes it.
fn set_cookie(
    name: &str,
    value: &str,
    path: &str,
    expires: Timestamp,
    secure: bool,
    lax: bool,
) -> String {
    let expires = expires.strftime("%a, %d %b %Y %H:%M:%S GMT");
    let mut line = format!("{name}={value}; Path={path}; Expires={expires}; HttpOnly");
    if secure {
        line.push_str("; Secure");
    }
    if lax {
        line.push_str("; SameSite=Lax");
    }
    line
}

fn after(duration: Duration) -> Timestamp {
    Timestamp::now()
        .checked_add(duration)
        .unwrap_or(Timestamp::MAX)
}

fn with_cookie(mut response: Response, cookie: &str) -> Response {
    if let Ok(value) = HeaderValue::from_str(cookie) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
    response
}

pub(crate) async fn login(AppState(app): AppState<Arc<App>>) -> Response {
    let state = URL_SAFE.encode(rand::random::<[u8; 32]>());
    let cookie = set_cookie(
        STATE_COOKIE,
        &state,
        CALLBACK,
        after(Duration::from_secs(5 * 60)),
        app.secure_cookies,
        true,
    );
    let response = http::redirect(
        StatusCode::TEMPORARY_REDIRECT,
        &app.google.authorize(&state),
    );
    with_cookie(response, &cookie)
}

pub(crate) async fn callback(
    AppState(app): AppState<Arc<App>>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let query = Params::parse(query.as_deref().unwrap_or_default());
    let state_cookie = http::cookie(&headers, STATE_COOKIE);
    let reject = |status, message: &str| http::message(status, message);
    let state = query.get("state");
    if state.is_empty() {
        return reject(
            StatusCode::BAD_REQUEST,
            "State parameter missing in callback",
        );
    }
    let Some(expected) = state_cookie else {
        return reject(StatusCode::BAD_REQUEST, "State cookie not found");
    };
    if state != expected {
        return reject(StatusCode::UNAUTHORIZED, "Invalid state parameter");
    }
    // Whatever happens next, the state cookie has been used.
    let clear = set_cookie(
        STATE_COOKIE,
        "",
        CALLBACK,
        Timestamp::UNIX_EPOCH,
        app.secure_cookies,
        false,
    );
    let code = query.get("code");
    let response = if code.is_empty() {
        http::message(
            StatusCode::BAD_REQUEST,
            "Code parameter missing in callback",
        )
    } else {
        match app.google.user(code).await {
            Ok(user) => sign_in(&app, user).await,
            Err((status, message)) => http::message(status, &message),
        }
    };
    // The state cookie is cleared first, as Go sets it first.
    let session: Vec<_> = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .cloned()
        .collect();
    let mut response = response;
    response.headers_mut().remove(header::SET_COOKIE);
    let mut response = with_cookie(response, &clear);
    for cookie in session {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
    response
}

/// Creates the user's document the first time they sign in, then signs them in.
///
/// Only a missing document means a new user: after any other failure to read it,
/// writing one would erase their plan and favorites.
async fn sign_in(app: &App, user: User) -> Response {
    let failed = |message| http::message(StatusCode::INTERNAL_SERVER_ERROR, message);
    match app.db.state(&user.uid).await {
        Ok(_) => {}
        Err(crate::db::Error::NotFound(_)) => {
            tracing::info!(uid = user.uid, "adding a new user");
            let state = State {
                user: user.clone(),
                ..State::default()
            };
            if let Err(error) = app.db.save_state(&state).await {
                tracing::error!(%error, "unable to update state");
                return failed("Error: Unable to update state");
            }
        }
        Err(error) => {
            tracing::error!(%error, uid = user.uid, "error fetching user state");
            return failed("Error: Unable to read state");
        }
    }
    session(app, &user.uid)
}

/// Sets the session cookie and goes to the plan.
fn session(app: &App, uid: &str) -> Response {
    let value = match app.sessions.seal(uid) {
        Ok(value) => value,
        Err(error) => return Error::internal(error).into_response(),
    };
    let cookie = set_cookie(
        crate::db::session::COOKIE_NAME,
        &value,
        "/",
        after(Duration::from_secs(7 * 24 * 60 * 60)),
        app.secure_cookies,
        true,
    );
    with_cookie(http::redirect(StatusCode::FOUND, "/"), &cookie)
}

/// Signs in as a local user without Google. Only routed in the dev sandbox.
pub(crate) async fn dev_login(AppState(app): AppState<Arc<App>>) -> Response {
    let mut email = std::env::var("DEV_LOGIN_EMAIL").unwrap_or_default();
    if email.is_empty() {
        email = "dev@example.com".into();
    }
    let user = User {
        uid: format!("dev-{email}"),
        display_name: "Dev User".into(),
        email,
    };
    sign_in(&app, user).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::{get, post};

    #[test]
    fn cookies_read_as_go_writes_them() {
        assert_eq!(
            set_cookie("a", "", "/p", Timestamp::UNIX_EPOCH, true, false),
            "a=; Path=/p; Expires=Thu, 01 Jan 1970 00:00:00 GMT; HttpOnly; Secure"
        );
    }

    /// Google can't be reached in tests, so a local stand-in answers for it.
    #[tokio::test]
    async fn a_code_becomes_a_user() {
        let router = axum::Router::new()
            .route(
                "/token",
                post(|body: String| async move {
                    assert!(
                        body.contains("grant_type=authorization_code")
                            && body.contains("code=good")
                    );
                    axum::Json(serde_json::json!({"access_token": "t", "token_type": "Bearer"}))
                }),
            )
            .route(
                "/userinfo",
                get(|headers: axum::http::HeaderMap| async move {
                    assert_eq!(headers["authorization"], "Bearer t");
                    axum::Json(serde_json::json!({"sub": "1", "name": "N", "email": "e@x.y"}))
                }),
            )
            .route(
                "/partial",
                get(|| async { axum::Json(serde_json::json!({"sub": "1"})) }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let base = format!("http://{}", listener.local_addr().expect("an address"));
        tokio::spawn(async move { axum::serve(listener, router).await });

        let mut google = Google::new("id".into(), "secret".into(), "http://x/cb".into());
        google.token_url = format!("{base}/token");
        google.userinfo_url = format!("{base}/userinfo");
        let user = google.user("good").await.expect("a user");
        assert_eq!((user.uid.as_str(), user.email.as_str()), ("1", "e@x.y"));

        google.userinfo_url = format!("{base}/partial");
        let missing = google.user("good").await.map_err(|(_, m)| m);
        assert_eq!(missing, Err("User name not found in user info".into()));
    }
}
