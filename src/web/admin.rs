//! The admin page: adding recipes, and reading them from an uploaded file.

use crate::model::state::Recipe;
use crate::text::normalize_ingredient;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hypertext::prelude::*;
use serde_json::{Value, json};

use crate::views;
use crate::web::error::{Error, Result};
use crate::web::extract::CurrentUser;
use crate::web::http::{self, Input, Page};
use crate::web::pages::{document, shell};

const MODEL: &str = "claude-haiku-4-5";
const PROMPT: &str = "Extract the recipe from this file. Return each ingredient and each step as a separate array element. Use the submit_recipe tool.";
/// The Go SDK's retries.
const RETRIES: u32 = 2;

pub(crate) struct Anthropic {
    client: reqwest::Client,
    key: String,
    url: String,
}

impl Anthropic {
    pub(crate) fn new(key: String, base: String) -> Self {
        let base = if base.is_empty() {
            "https://api.anthropic.com".to_string()
        } else {
            base
        };
        Self {
            client: reqwest::Client::new(),
            key,
            url: format!("{}/v1/messages", base.trim_end_matches('/')),
        }
    }

    #[tracing::instrument(name = "anthropic.messages", skip_all, fields(otel.kind = "client"))]
    async fn messages(&self, request: &Value) -> std::result::Result<Value, reqwest::Error> {
        let mut attempt = 0;
        loop {
            let sent = self
                .client
                .post(&self.url)
                .header("x-api-key", &self.key)
                .header("anthropic-version", "2023-06-01")
                .json(request)
                .send()
                .await;
            let retry = match &sent {
                Ok(r) => {
                    matches!(r.status().as_u16(), 408 | 409 | 429) || r.status().is_server_error()
                }
                Err(_) => true,
            };
            if !retry || attempt == RETRIES {
                return sent?.error_for_status()?.json().await;
            }
            attempt += 1;
            tokio::time::sleep(std::time::Duration::from_millis(500 << attempt)).await;
        }
    }
}

/// The request for the recipe in an uploaded file.
fn extraction(media_type: &str, data: &[u8]) -> Value {
    let data = STANDARD.encode(data);
    let file = match media_type {
        "image/jpeg" | "image/png" | "image/gif" | "image/webp" => json!({
            "source": {"data": data, "media_type": media_type, "type": "base64"},
            "type": "image",
        }),
        _ => json!({
            "source": {"data": data, "media_type": "application/pdf", "type": "base64"},
            "type": "document",
        }),
    };
    let strings = json!({"items": {"type": "string"}, "type": "array"});
    json!({
        "max_tokens": 4096,
        "messages": [{"content": [file, {"text": PROMPT, "type": "text"}], "role": "user"}],
        "model": MODEL,
        "tool_choice": {"name": "submit_recipe", "type": "tool"},
        "tools": [{
            "input_schema": {
                "properties": {
                    "ingredients": strings,
                    "name": {"description": "Recipe name", "type": "string"},
                    "steps": strings,
                    "time": {"description": "Total cooking time, e.g. '30 min'", "type": "string"},
                },
                "required": ["name", "time", "ingredients", "steps"],
                "type": "object",
            },
            "name": "submit_recipe",
            "description": "Submit the extracted recipe fields.",
        }],
    })
}

/// The recipe in the first tool call of a response; empty without one.
fn extracted(response: &Value) -> Option<Recipe> {
    let call = response["content"]
        .as_array()
        .and_then(|blocks| blocks.iter().find(|b| b["type"] == "tool_use"));
    let mut recipe = Recipe::default();
    let Some(call) = call else {
        return Some(recipe);
    };
    // Go matches field names whatever their case, and rejects other types.
    for (key, value) in call["input"].as_object()? {
        if value.is_null() {
            continue;
        }
        let text = || value.as_str().map(str::to_string);
        let list = || serde_json::from_value::<Vec<String>>(value.clone()).ok();
        match key.to_lowercase().as_str() {
            "name" => recipe.name = text()?,
            "time" => recipe.time = text()?,
            "ingredients" => recipe.ingredients = list()?,
            "steps" => recipe.steps = list()?,
            _ => {}
        }
    }
    Some(recipe)
}

/// The image types `http.DetectContentType` would recognize.
fn sniff(data: &[u8]) -> &'static str {
    match data {
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', ..] => "image/png",
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => "image/gif",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            b'V',
            b'P',
            ..,
        ] => "image/webp",
        _ => "application/octet-stream",
    }
}

/// Recipe uploads cost money and recipes are shared, so both are for admins.
fn require_admin(user: &CurrentUser) -> Result<()> {
    if user.state.user.is_admin() {
        Ok(())
    } else {
        Err(Error::Status(StatusCode::FORBIDDEN))
    }
}

pub(crate) async fn page(user: CurrentUser) -> Result {
    require_admin(&user)?;
    let shell = shell(&user.state, None, "");
    Ok(document(views::admin_page(&shell).render().into_inner()))
}

pub(crate) async fn process_file(user: CurrentUser, input: Input) -> Result<Response> {
    require_admin(&user)?;
    let file = input
        .file
        .as_ref()
        .ok_or_else(|| Error::internal("no file in the upload"))?;
    let media_type = if file.content_type.is_empty() {
        sniff(&file.data)
    } else {
        &file.content_type
    };
    let request = extraction(media_type, &file.data);
    let failed = |message| http::plain(StatusCode::INTERNAL_SERVER_ERROR, message);
    let response = match user.app.anthropic.messages(&request).await {
        Ok(response) => response,
        Err(error) => {
            tracing::error!(%error, "Anthropic API error");
            return Ok(failed("Failed to extract recipe"));
        }
    };
    Ok(match extracted(&response) {
        Some(recipe) => Page::new(views::add_recipe_form(&recipe)).into_response(),
        None => failed("Failed to parse extracted recipe"),
    })
}

pub(crate) async fn add_recipe(user: CurrentUser, input: Input) -> Result {
    // Anyone else gets an empty success, as the form has always had.
    if !user.state.user.is_admin() {
        return Err(Error::Status(StatusCode::OK));
    }
    let form = &input.form;
    let filled = |value: &&str| !value.trim().is_empty();
    let recipe = Recipe {
        name: form.get("name").into(),
        time: form.get("time").into(),
        ingredients: form
            .all("ingredient[]")
            .filter(filled)
            .map(normalize_ingredient)
            .collect(),
        steps: form
            .all("step[]")
            .filter(filled)
            .map(str::to_string)
            .collect(),
        ..Recipe::default()
    };
    tracing::info!(
        email = user.state.user.email,
        name = recipe.name,
        "adding recipe"
    );
    let id = user.app.db.add_recipe(recipe).await?;
    tracing::info!(id, "added recipe");
    Ok(Page::new(views::admin_panel()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_and_documents_are_sent_as_such() {
        assert_eq!(sniff(b"GIF89a..."), "image/gif");
        assert_eq!(sniff(b"%PDF-1.7"), "application/octet-stream");
        let block = |media| extraction(media, b"x")["messages"][0]["content"][0]["type"].clone();
        assert_eq!(block("image/png"), "image");
        assert_eq!(block("text/plain"), "document");
    }

    #[test]
    fn reads_the_tool_call_or_nothing() {
        let call = |input| json!({"content": [{"type": "tool_use", "input": input}]});
        let r = extracted(&call(json!({"Name": "Soup", "steps": ["Boil."]}))).expect("a recipe");
        assert_eq!((r.name.as_str(), r.steps.len()), ("Soup", 1));
        assert_eq!(extracted(&call(json!({"name": 3}))), None);
        assert_eq!(extracted(&json!({"content": []})), Some(Recipe::default()));
    }
}
