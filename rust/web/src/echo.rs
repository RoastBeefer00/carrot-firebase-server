//! The behaviors of Echo and Go's `net/http` the app's clients see.

use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};

/// The largest request body read, well above any recipe photo.
const BODY_LIMIT: usize = 32 << 20;

/// What a handler answers.
pub(crate) enum Reply {
    Html(String),
    /// Rendered HTML plus the address the browser should show.
    HtmlAt(String, String),
    /// A status with no body.
    Status(StatusCode),
    Full(Box<Response>),
}

impl Reply {
    /// A status as Echo reports it: `{"message": ...}`.
    pub(crate) fn into_error(self) -> Self {
        match self {
            Reply::Status(status) => Reply::Full(Box::new(error(status))),
            other => other,
        }
    }

    pub(crate) fn full(response: Response) -> Self {
        Reply::Full(Box::new(response))
    }

    pub(crate) fn into_response(self) -> Response {
        match self {
            Reply::Html(body) => with_type(StatusCode::OK, "text/html", body),
            Reply::HtmlAt(body, url) => {
                let mut response = with_type(StatusCode::OK, "text/html", body);
                if let Ok(url) = HeaderValue::from_str(&url) {
                    response.headers_mut().insert("hx-replace-url", url);
                }
                response
            }
            Reply::Status(status) => status.into_response(),
            Reply::Full(response) => *response,
        }
    }
}

/// An unexpected failure, which Echo answers with a bare 500.
pub(crate) fn failure(error: impl std::fmt::Display) -> Reply {
    tracing::error!(%error, "request failed");
    Reply::Status(StatusCode::INTERNAL_SERVER_ERROR).into_error()
}

fn with_type(status: StatusCode, content_type: &'static str, body: String) -> Response {
    (status, [(header::CONTENT_TYPE, content_type)], body).into_response()
}

pub(crate) fn json(status: StatusCode, mut body: String) -> Response {
    body.push('\n');
    with_type(status, "application/json; charset=UTF-8", body)
}

pub(crate) fn plain(status: StatusCode, body: &'static str) -> Response {
    with_type(status, "text/plain; charset=UTF-8", body.to_string())
}

pub(crate) fn message(status: StatusCode, message: &str) -> Response {
    json(
        status,
        serde_json::json!({ "message": message }).to_string(),
    )
}

pub(crate) fn error(status: StatusCode) -> Response {
    message(status, status.canonical_reason().unwrap_or_default())
}

pub(crate) fn redirect(status: StatusCode, location: &str) -> Response {
    let mut response = status.into_response();
    if let Ok(location) = HeaderValue::from_str(location) {
        response.headers_mut().insert(header::LOCATION, location);
    }
    response
}

/// Echo answers every OPTIONS request itself, before routing.
pub(crate) fn preflight(request: &Request, static_route: bool) -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    let headers = response.headers_mut();
    // Routes that only allow GET say so.
    if static_route {
        headers.insert(header::ALLOW, HeaderValue::from_static("OPTIONS, GET"));
    }
    let cross_origin = request
        .headers()
        .get(header::ORIGIN)
        .is_some_and(|o| !o.is_empty());
    if !cross_origin {
        headers.insert(header::VARY, HeaderValue::from_static("Origin"));
        return response;
    }
    for name in [
        "Origin",
        "Access-Control-Request-Method",
        "Access-Control-Request-Headers",
    ] {
        headers.append(header::VARY, HeaderValue::from_static(name));
    }
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    let methods = if static_route {
        "OPTIONS, GET"
    } else {
        "GET,HEAD,PUT,PATCH,POST,DELETE"
    };
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static(methods),
    );
    if let Some(wanted) = request
        .headers()
        .get(header::ACCESS_CONTROL_REQUEST_HEADERS)
    {
        headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, wanted.clone());
    }
    response
}

/// A visitor's identity for rate limiting: the last address in
/// `X-Forwarded-For`, which the proxy in front added itself, or else the
/// connection's. Anything earlier is whatever the visitor sent.
pub(crate) fn client_address(request: &Request) -> String {
    let forwarded = request
        .headers()
        .get_all("x-forwarded-for")
        .iter()
        .next_back()
        .and_then(|line| line.to_str().ok())
        .and_then(|line| line.rsplit(',').next())
        .map(str::trim)
        .filter(|address| !address.is_empty());
    if let Some(address) = forwarded {
        return address.into();
    }
    request
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|peer| peer.0.ip().to_string())
        .unwrap_or_default()
}

/// The first cookie of that name, as `net/http` reads it.
pub(crate) fn cookie(request: &Request, name: &str) -> Option<String> {
    request
        .headers()
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| {
            value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value)
                .to_string()
        })
}

/// `url.PathUnescape`: `None` for a malformed escape.
pub(crate) fn path_unescape(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut from = 0;
    while let Some(at) = s[from..].find('%') {
        let at = from + at;
        let hex = bytes.get(at + 1..at + 3)?;
        if !hex.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        from = at + 3;
    }
    Some(
        percent_encoding::percent_decode_str(s)
            .decode_utf8_lossy()
            .into_owned(),
    )
}

/// Form or query values, in order.
#[derive(Default)]
pub(crate) struct Params(Vec<(String, String)>);

impl Params {
    /// `url.ParseQuery`, which drops a pair it cannot read.
    pub(crate) fn parse(encoded: &str) -> Self {
        let unescape = |s: &str| path_unescape(&s.replace('+', " "));
        Params(
            encoded
                .split('&')
                .filter(|pair| !pair.is_empty() && !pair.contains(';'))
                .filter_map(|pair| {
                    let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                    Some((unescape(key)?, unescape(value)?))
                })
                .collect(),
        )
    }

    /// The first value, or "".
    pub(crate) fn get<'a>(&'a self, key: &str) -> &'a str {
        self.0.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v)
    }

    pub(crate) fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
        self.0
            .iter()
            .filter(move |(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

pub(crate) struct Upload {
    pub content_type: String,
    pub data: Bytes,
}

/// The parts of a request the handlers read.
#[derive(Default)]
pub(crate) struct Parts {
    /// The query alone.
    pub query: Params,
    /// Body values, then query values, as `r.FormValue` orders them.
    pub form: Params,
    /// The uploaded `file` field.
    pub file: Option<Upload>,
}

impl Parts {
    pub(crate) async fn read(request: Request) -> Self {
        let query = request.uri().query().unwrap_or_default().to_string();
        // Go only reads a body for these methods.
        let has_body = matches!(
            *request.method(),
            Method::POST | Method::PUT | Method::PATCH
        );
        let headers: HeaderMap = request.headers().clone();
        let content_type = headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        let mut form = Params::default();
        let mut file = None;
        if has_body {
            let body: Body = request.into_body();
            let data = axum::body::to_bytes(body, BODY_LIMIT)
                .await
                .unwrap_or_default();
            if content_type.starts_with("application/x-www-form-urlencoded") {
                form = Params::parse(&String::from_utf8_lossy(&data));
            } else if let Ok(boundary) = multer::parse_boundary(content_type) {
                read_multipart(data, boundary, &mut form, &mut file).await;
            }
        }
        form.0.extend(Params::parse(&query).0);
        Parts {
            query: Params::parse(&query),
            form,
            file,
        }
    }
}

async fn read_multipart(
    data: Bytes,
    boundary: String,
    form: &mut Params,
    file: &mut Option<Upload>,
) {
    let stream = futures::stream::once(async move { Ok::<_, std::io::Error>(data) });
    let mut multipart = multer::Multipart::new(stream, boundary);
    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or_default().to_string();
        if field.file_name().is_some() {
            let content_type = field
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_string();
            if let Ok(data) = field.bytes().await
                && name == "file"
                && file.is_none()
            {
                *file = Some(Upload { content_type, data });
            }
        } else if let Ok(value) = field.text().await {
            form.0.push((name, value));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_pairs_are_dropped_and_the_first_value_wins() {
        let p = Params::parse("a=1&b=%zz&a=2&c=x+y%21&d;=1&e");
        assert_eq!((p.get("a"), p.get("b"), p.get("c")), ("1", "", "x y!"));
        assert_eq!(p.all("a").collect::<Vec<_>>(), ["1", "2"]);
        assert_eq!(p.get("d;"), "");
        assert_eq!(
            path_unescape("America%2FChicago").as_deref(),
            Some("America/Chicago")
        );
        assert_eq!(path_unescape("bad%2"), None);
    }

    #[test]
    fn cookies_and_addresses() {
        let request = Request::builder()
            .header("cookie", "tz=UTC; userid=\"abc=\"; userid=second")
            .header("x-forwarded-for", "1.2.3.4")
            .header("x-forwarded-for", "10.0.0.1, 10.0.0.2")
            .header("x-real-ip", "6.6.6.6")
            .body(Body::empty())
            .expect("a request");
        assert_eq!(cookie(&request, "userid").as_deref(), Some("abc="));
        assert_eq!(cookie(&request, "missing"), None);
        assert_eq!(client_address(&request), "10.0.0.2");
    }
}
