//! Port of `handlers/recipe.go` and `handlers/favorites.go`.

use axum::http::StatusCode;
use carrot_core::state::{Recipe, State};
use carrot_views::recipes_url;
use hypertext::prelude::*;
use rand::seq::{IndexedRandom, SliceRandom};
use serde::Serialize;

use crate::Context;
use crate::echo::{self, Reply, failure};
use crate::pages::{ViewCtx, respond, save_and_respond};

/// Saves the recipes that aren't listed yet, unplanned, and re-renders. On the
/// recipes page the first new one is selected.
async fn add_and_respond(context: &Context, found: Vec<Recipe>, none: &str) -> Reply {
    let mut state = context.state.clone();
    let mut v = ViewCtx::from(&context.request.form);
    let unlisted = state.unlisted(found);
    let Some(first) = unlisted.first() else {
        return respond(context, &state, &v, none);
    };
    let toast = if unlisted.len() == 1 {
        format!("Added {} to Not planned", first.name)
    } else {
        format!("Added {} recipes to Not planned", unlisted.len())
    };
    if v.view == "recipes" {
        v.list = "week".into();
        v.sel = first.id.clone();
    }
    state.add_recipes(unlisted);
    save_and_respond(context, &state, &v, &toast).await
}

/// The ids of recipes that aren't in the user's week.
async fn unlisted_ids(context: &Context, state: &State) -> carrot_db::Result<Vec<String>> {
    let mut ids = context.app.db.recipe_ids().await?;
    ids.retain(|id| !state.has_recipe(id));
    Ok(ids)
}

/// A recipe as `encoding/json` writes the Go struct.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct RecipeJson<'a> {
    name: &'a str,
    time: &'a str,
    ingredients: Option<&'a [String]>,
    steps: Option<&'a [String]>,
    id: &'a str,
    favorite: bool,
    skip_groceries: bool,
    day: &'a str,
    in_week: bool,
}

pub(crate) fn all(context: Context) -> Reply {
    let recipes = context.app.cache.all();
    let list = |l: &'_ [String]| (!l.is_empty()).then_some(());
    let json: Vec<RecipeJson> = recipes
        .iter()
        .map(|r| RecipeJson {
            name: &r.name,
            time: &r.time,
            ingredients: list(&r.ingredients).map(|()| r.ingredients.as_slice()),
            steps: list(&r.steps).map(|()| r.steps.as_slice()),
            id: &r.id,
            favorite: r.favorite,
            skip_groceries: r.skip_groceries,
            day: &r.day,
            in_week: r.in_week,
        })
        .collect();
    match serde_json::to_string(&json) {
        // Go's encoder also escapes these.
        Ok(body) => Reply::full(echo::json(
            StatusCode::OK,
            body.replace('<', "\\u003c")
                .replace('>', "\\u003e")
                .replace('&', "\\u0026")
                .replace('\u{2028}', "\\u2028")
                .replace('\u{2029}', "\\u2029"),
        )),
        Err(error) => failure(error),
    }
}

fn matching(context: &Context, filter: &str, query: &str) -> Vec<Recipe> {
    if filter == "ingredients" {
        context.app.cache.search_by_ingredient(query)
    } else {
        context.app.cache.search_by_name(query)
    }
}

pub(crate) async fn search(context: Context) -> Reply {
    let query = context.request.form.get("search").trim();
    let filter = context.request.form.get("filter");
    tracing::info!(filter, query, "searching recipes");
    let v = ViewCtx::from(&context.request.form);
    if query.is_empty() {
        return respond(&context, &context.state, &v, "");
    }
    let found = matching(&context, filter, query);
    if found.is_empty() {
        let toast = format!("No recipes match “{query}”");
        return respond(&context, &context.state, &v, &toast);
    }
    add_and_respond(&context, found, "Every match is already this week").await
}

pub(crate) fn typeahead(context: Context) -> Reply {
    let query = context.request.query.get("search").trim();
    let mut found = if query.is_empty() {
        Vec::new()
    } else {
        matching(&context, context.request.query.get("filter"), query)
    };
    found.truncate(6);
    Reply::Html(carrot_views::typeahead(&found).render().into_inner())
}

pub(crate) async fn pick(context: Context, id: &str) -> Reply {
    let mut state = context.state.clone();
    let mut v = ViewCtx::from(&context.request.form);
    let Some(recipe) = context.app.cache.get(id) else {
        return Reply::Status(StatusCode::NOT_FOUND);
    };
    if v.view == "recipes" {
        v.list = "week".into();
        v.sel = recipe.id.clone();
    }
    let toast = if state.has_recipe(&recipe.id) {
        // Picking a recipe that's already listed means it's needed again.
        state.include_in_groceries(&recipe.id);
        format!("{} is already this week", recipe.name)
    } else {
        let toast = format!("Added {} to Not planned", recipe.name);
        state.add_recipes([recipe]);
        toast
    };
    save_and_respond(&context, &state, &v, &toast).await
}

pub(crate) async fn toggle_groceries(context: Context, id: &str) -> Reply {
    let mut state = context.state.clone();
    if state.toggle_groceries(id).is_none() {
        return Reply::Status(StatusCode::NOT_FOUND);
    }
    let v = ViewCtx::from(&context.request.form);
    save_and_respond(&context, &state, &v, "").await
}

/// Adds a favorite to this week, or takes it back off.
pub(crate) async fn toggle_in_week(context: Context, id: &str) -> Reply {
    let mut state = context.state.clone();
    let Some(recipe) = context.app.cache.get(id) else {
        return Reply::Status(StatusCode::NOT_FOUND);
    };
    let toast = if state.has_recipe(&recipe.id) {
        state.delete_recipe(&recipe.id);
        format!("Removed {} from this week", recipe.name)
    } else {
        let toast = format!("Added {} to this week", recipe.name);
        state.add_recipes([recipe]);
        toast
    };
    let v = ViewCtx::from(&context.request.form);
    save_and_respond(&context, &state, &v, &toast).await
}

pub(crate) async fn replace(context: Context, id: &str) -> Reply {
    let mut state = context.state.clone();
    let mut v = ViewCtx::from(&context.request.form);
    let ids = match unlisted_ids(&context, &state).await {
        Ok(ids) => ids,
        Err(error) => return failure(error),
    };
    let Some(random) = ids.choose(&mut rand::rng()) else {
        return respond(
            &context,
            &state,
            &v,
            "There are no other recipes to swap in",
        );
    };
    let recipe = match context.app.db.recipe(random).await {
        Ok(recipe) => recipe,
        Err(error) => return failure(error),
    };
    if v.sel == id {
        v.sel = recipe.id.clone();
    }
    let toast = format!("Swapped in {}", recipe.name);
    state.replace_recipe(id, recipe);
    save_and_respond(&context, &state, &v, &toast).await
}

pub(crate) async fn random(context: Context) -> Reply {
    let amount = context
        .request
        .form
        .get("amount")
        .parse::<i64>()
        .ok()
        .and_then(|n| usize::try_from(n).ok())
        .map_or(1, |n| n.max(1));
    let mut ids = match unlisted_ids(&context, &context.state).await {
        Ok(ids) => ids,
        Err(error) => return failure(error),
    };
    if ids.is_empty() {
        let v = ViewCtx::from(&context.request.form);
        return respond(
            &context,
            &context.state,
            &v,
            "Every recipe is already this week",
        );
    }
    ids.shuffle(&mut rand::rng());
    ids.truncate(amount);
    let fetched = futures::future::try_join_all(ids.iter().map(|id| context.app.db.recipe(id)));
    match fetched.await {
        Ok(found) => add_and_respond(&context, found, "Every recipe is already this week").await,
        Err(error) => failure(error),
    }
}

pub(crate) async fn delete(context: Context, id: &str) -> Reply {
    let mut state = context.state.clone();
    let mut v = ViewCtx::from(&context.request.form);
    let Some(name) = state.find_recipe(id).map(|r| r.name.clone()) else {
        return respond(&context, &state, &v, "");
    };
    state.delete_recipe(id);
    if v.sel == id {
        v.sel.clear();
    }
    save_and_respond(&context, &state, &v, &format!("Removed {name}")).await
}

pub(crate) async fn delete_all(context: Context) -> Reply {
    let mut state = context.state.clone();
    let mut v = ViewCtx::from(&context.request.form);
    state.recipes.clear();
    if v.list == "week" {
        v.sel.clear();
    }
    save_and_respond(&context, &state, &v, "Cleared this week").await
}

/// Favorites live on the recipes page; this keeps old links working.
pub(crate) fn favorites() -> Reply {
    Reply::full(echo::redirect(
        StatusCode::FOUND,
        &recipes_url("fav", "", ""),
    ))
}

pub(crate) async fn toggle_favorite(context: Context, id: &str) -> Reply {
    let mut state = context.state.clone();
    if state.is_favorite(id) {
        state.delete_favorite(id);
    } else {
        state.add_favorite(id);
    }
    let v = ViewCtx::from(&context.request.form);
    save_and_respond(&context, &state, &v, "").await
}
