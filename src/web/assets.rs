//! The static files in `dist/`. In production they are read once and served from
//! memory; in development they are read each time, since the CSS is rebuilt
//! while the app runs.

use std::collections::HashMap;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path as UrlPath, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};

use crate::web::App;
use crate::web::http::Params;

#[derive(Clone)]
pub(crate) struct Asset {
    body: Bytes,
    etag: HeaderValue,
    content_type: &'static str,
}

impl Asset {
    fn new(path: &str, body: Vec<u8>) -> Self {
        let hash: String = Sha256::digest(&body)
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect();
        let content_type = match Path::new(path).extension().and_then(|e| e.to_str()) {
            Some("js") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("ico") => "image/vnd.microsoft.icon",
            _ => "application/octet-stream",
        };
        Asset {
            body: body.into(),
            // INFALLIBLE: hexadecimal digits and quotes are a valid header.
            etag: HeaderValue::from_str(&format!("\"{hash}\""))
                .unwrap_or_else(|_| HeaderValue::from_static("\"\"")),
            content_type,
        }
    }
}

pub(crate) enum Assets {
    Memory(HashMap<String, Asset>),
    Disk(PathBuf),
}

/// Whether a requested path stays inside the folder.
fn inside(path: &str) -> bool {
    Path::new(path)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
}

fn read_dir(dir: &Path, prefix: &str, files: &mut HashMap<String, Asset>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            read_dir(&entry.path(), &format!("{name}/"), files)?;
        } else {
            let asset = Asset::new(&name, std::fs::read(entry.path())?);
            files.insert(name, asset);
        }
    }
    Ok(())
}

impl Assets {
    pub(crate) fn load(dir: PathBuf, in_memory: bool) -> io::Result<Self> {
        if !in_memory {
            return Ok(Assets::Disk(dir));
        }
        let mut files = HashMap::new();
        read_dir(&dir, "", &mut files)?;
        Ok(Assets::Memory(files))
    }

    async fn get(&self, path: &str) -> Option<Asset> {
        match self {
            Assets::Memory(files) => files.get(path).cloned(),
            Assets::Disk(dir) if inside(path) => {
                let body = tokio::fs::read(dir.join(path)).await.ok()?;
                Some(Asset::new(path, body))
            }
            Assets::Disk(_) => None,
        }
    }
}

/// `GET /dist/...`. An address naming a version never changes what it holds, so
/// it is cached for good; anything else is checked with the server each time.
pub(crate) async fn serve(
    State(app): State<Arc<App>>,
    UrlPath(path): UrlPath<String>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let Some(asset) = app.assets.get(&path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let versioned = !Params::parse(query.as_deref().unwrap_or_default())
        .get("v")
        .is_empty();
    let cache = if versioned {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let caching = [
        (header::CACHE_CONTROL, HeaderValue::from_static(cache)),
        (header::ETAG, asset.etag.clone()),
    ];
    if headers.get(header::IF_NONE_MATCH) == Some(&asset.etag) {
        return (StatusCode::NOT_MODIFIED, caching).into_response();
    }
    let content_type = [(header::CONTENT_TYPE, asset.content_type)];
    (caching, content_type, asset.body).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn serves_only_what_is_inside_the_folder() {
        let dist = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/dist"));
        for in_memory in [true, false] {
            let assets = Assets::load(dist.clone(), in_memory).expect("dist");
            let script = assets.get("app.js").await.expect("the script");
            assert_eq!(script.content_type, "text/javascript; charset=utf-8");
            for outside in [
                "../Cargo.toml",
                "/etc/passwd",
                "a/../../Cargo.toml",
                "missing",
            ] {
                assert!(assets.get(outside).await.is_none(), "{outside}");
            }
        }
    }
}
