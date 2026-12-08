//! Echo's `Static("/dist", "dist")`.

use std::path::{Component, Path, PathBuf};

use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::web::http;

/// The file `rest` names inside `dist`, never outside it.
fn resolve(dist: &Path, rest: &str) -> Option<PathBuf> {
    let name = http::path_unescape(rest)?;
    let name = Path::new(name.trim_start_matches('/'));
    name.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        .then(|| dist.join(name))
}

fn http_date(time: std::time::SystemTime) -> Option<HeaderValue> {
    let time = jiff::Timestamp::try_from(time).ok()?;
    HeaderValue::from_str(&time.strftime("%a, %d %b %Y %H:%M:%S GMT").to_string()).ok()
}

/// `rest` follows `/dist` in `path`: the route matches any address starting so.
pub(crate) async fn serve(dist: &Path, rest: &str, path: &str, request: Request) -> Response {
    if request.method() != Method::GET {
        let mut response = http::error(StatusCode::METHOD_NOT_ALLOWED);
        response
            .headers_mut()
            .insert(header::ALLOW, HeaderValue::from_static("OPTIONS, GET"));
        return response;
    }
    let Some(file) = resolve(dist, rest) else {
        return http::error(StatusCode::NOT_FOUND);
    };
    let Ok(metadata) = tokio::fs::metadata(&file).await else {
        return http::error(StatusCode::NOT_FOUND);
    };
    if metadata.is_dir() {
        return http::redirect(StatusCode::MOVED_PERMANENTLY, &format!("{path}/"));
    }
    let content_type = match file.extension().and_then(|e| e.to_str()) {
        Some("js") => Some("text/javascript; charset=utf-8"),
        Some("css") => Some("text/css; charset=utf-8"),
        Some("ico") => Some("image/vnd.microsoft.icon"),
        _ => None,
    };
    match ServeFile::new(&file).oneshot(request).await {
        Ok(served) => {
            let mut response = served.into_response();
            // Go dates a "not modified" answer too.
            if response.status() == StatusCode::NOT_MODIFIED
                && let Some(modified) = metadata.modified().ok().and_then(http_date)
            {
                response
                    .headers_mut()
                    .insert(header::LAST_MODIFIED, modified);
            }
            if let Some(value) = content_type
                && response.status().is_success()
            {
                response
                    .headers_mut()
                    .insert(header::CONTENT_TYPE, HeaderValue::from_static(value));
            }
            response
        }
        Err(never) => match never {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_outside_dist() {
        let dist = Path::new("dist");
        assert_eq!(resolve(dist, "/app.js"), Some(dist.join("app.js")));
        for escape in [
            "/..%2Fgo.mod",
            "/%2e%2e/go.mod",
            "/../go.mod",
            "/a/%2E%2E/%2E%2E/x",
        ] {
            assert_eq!(resolve(dist, escape), None, "{escape}");
        }
    }
}
