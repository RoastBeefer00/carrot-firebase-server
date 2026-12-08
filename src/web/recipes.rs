//! Adding, removing and changing the recipes in a plan.

use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use rand::seq::{IndexedRandom, SliceRandom};
use serde::Serialize;

use crate::model::state::{Recipe, State};
use crate::views::{self, List, View, recipes_url};
use crate::web::error::{Error, Result};
use crate::web::extract::{CurrentUser, ViewCtx};
use crate::web::http::{self, Input, Page};
use crate::web::pages::{respond, save_and_respond};

fn missing() -> Error {
    Error::Status(StatusCode::NOT_FOUND)
}

/// On the recipes page, a newly listed recipe becomes the selected one.
fn select(ctx: &mut ViewCtx, id: &str) {
    if ctx.view == View::Recipes {
        ctx.list = List::Week;
        ctx.sel = id.into();
    }
}

/// Saves the recipes that aren't listed yet, unplanned, and re-renders.
async fn add_and_respond(
    user: &CurrentUser,
    mut ctx: ViewCtx,
    found: Vec<Recipe>,
    none: &str,
) -> Result {
    let mut state = user.state.clone();
    let unlisted = state.unlisted(found);
    let Some(first) = unlisted.first() else {
        return Ok(respond(user, &state, &ctx, none));
    };
    let toast = if unlisted.len() == 1 {
        format!("Added {} to Not planned", first.name)
    } else {
        format!("Added {} recipes to Not planned", unlisted.len())
    };
    select(&mut ctx, &first.id);
    state.add_recipes(unlisted);
    save_and_respond(user, &state, &ctx, &toast).await
}

/// The ids of recipes that aren't in the user's week.
async fn unlisted_ids(user: &CurrentUser, state: &State) -> Result<Vec<String>> {
    let mut ids = user.app.db.recipe_ids().await?;
    ids.retain(|id| !state.has_recipe(id));
    Ok(ids)
}

/// A recipe as the JSON listing names its fields.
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

pub(crate) async fn all(user: CurrentUser) -> Result<Response> {
    let recipes = user.app.cache.all();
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
    let body = serde_json::to_string(&json).map_err(Error::internal)?;
    // These are also escaped, as the app's clients have always had them.
    Ok(http::json(
        StatusCode::OK,
        body.replace('<', "\\u003c")
            .replace('>', "\\u003e")
            .replace('&', "\\u0026")
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029"),
    ))
}

fn matching(user: &CurrentUser, filter: &str, query: &str) -> Vec<Recipe> {
    if filter == "ingredients" {
        user.app.cache.search_by_ingredient(query)
    } else {
        user.app.cache.search_by_name(query)
    }
}

pub(crate) async fn search(user: CurrentUser, input: Input) -> Result {
    let query = input.form.get("search").trim();
    let filter = input.form.get("filter");
    tracing::info!(filter, query, "searching recipes");
    let ctx = ViewCtx::from_input(&input);
    if query.is_empty() {
        return Ok(respond(&user, &user.state, &ctx, ""));
    }
    let found = matching(&user, filter, query);
    if found.is_empty() {
        let toast = format!("No recipes match “{query}”");
        return Ok(respond(&user, &user.state, &ctx, &toast));
    }
    add_and_respond(&user, ctx, found, "Every match is already this week").await
}

pub(crate) async fn typeahead(user: CurrentUser, input: Input) -> Page {
    let query = input.query.get("search").trim();
    let mut found = if query.is_empty() {
        Vec::new()
    } else {
        matching(&user, input.query.get("filter"), query)
    };
    found.truncate(6);
    Page::new(views::typeahead(&found))
}

pub(crate) async fn pick(user: CurrentUser, Path(id): Path<String>, input: Input) -> Result {
    let mut state = user.state.clone();
    let mut ctx = ViewCtx::from_input(&input);
    let recipe = user.app.cache.get(&id).ok_or_else(missing)?;
    select(&mut ctx, &recipe.id);
    let toast = if state.has_recipe(&recipe.id) {
        // Picking a recipe that's already listed means it's needed again.
        state.include_in_groceries(&recipe.id);
        format!("{} is already this week", recipe.name)
    } else {
        let toast = format!("Added {} to Not planned", recipe.name);
        state.add_recipes([recipe]);
        toast
    };
    save_and_respond(&user, &state, &ctx, &toast).await
}

pub(crate) async fn toggle_groceries(
    user: CurrentUser,
    Path(id): Path<String>,
    input: Input,
) -> Result {
    let mut state = user.state.clone();
    state.toggle_groceries(&id).ok_or_else(missing)?;
    save_and_respond(&user, &state, &ViewCtx::from_input(&input), "").await
}

/// Adds a favorite to this week, or takes it back off.
pub(crate) async fn toggle_in_week(
    user: CurrentUser,
    Path(id): Path<String>,
    input: Input,
) -> Result {
    let mut state = user.state.clone();
    let recipe = user.app.cache.get(&id).ok_or_else(missing)?;
    let toast = if state.has_recipe(&recipe.id) {
        state.delete_recipe(&recipe.id);
        format!("Removed {} from this week", recipe.name)
    } else {
        let toast = format!("Added {} to this week", recipe.name);
        state.add_recipes([recipe]);
        toast
    };
    save_and_respond(&user, &state, &ViewCtx::from_input(&input), &toast).await
}

pub(crate) async fn replace(user: CurrentUser, Path(id): Path<String>, input: Input) -> Result {
    let mut state = user.state.clone();
    let mut ctx = ViewCtx::from_input(&input);
    let ids = unlisted_ids(&user, &state).await?;
    let Some(random) = ids.choose(&mut rand::rng()) else {
        let none = "There are no other recipes to swap in";
        return Ok(respond(&user, &state, &ctx, none));
    };
    let recipe = user.app.db.recipe(random).await?;
    if ctx.sel == id {
        ctx.sel = recipe.id.clone();
    }
    let toast = format!("Swapped in {}", recipe.name);
    state.replace_recipe(&id, recipe);
    save_and_respond(&user, &state, &ctx, &toast).await
}

pub(crate) async fn random(user: CurrentUser, input: Input) -> Result {
    const NONE_LEFT: &str = "Every recipe is already this week";
    let ctx = ViewCtx::from_input(&input);
    let amount = input
        .form
        .get("amount")
        .parse::<i64>()
        .ok()
        .and_then(|n| usize::try_from(n).ok())
        .map_or(1, |n| n.max(1));
    let mut ids = unlisted_ids(&user, &user.state).await?;
    if ids.is_empty() {
        return Ok(respond(&user, &user.state, &ctx, NONE_LEFT));
    }
    ids.shuffle(&mut rand::rng());
    ids.truncate(amount);
    let found = futures::future::try_join_all(ids.iter().map(|id| user.app.db.recipe(id))).await?;
    add_and_respond(&user, ctx, found, NONE_LEFT).await
}

pub(crate) async fn delete(user: CurrentUser, Path(id): Path<String>, input: Input) -> Result {
    let mut state = user.state.clone();
    let mut ctx = ViewCtx::from_input(&input);
    let Some(name) = state.find_recipe(&id).map(|r| r.name.clone()) else {
        return Ok(respond(&user, &state, &ctx, ""));
    };
    state.delete_recipe(&id);
    if ctx.sel == id {
        ctx.sel.clear();
    }
    save_and_respond(&user, &state, &ctx, &format!("Removed {name}")).await
}

pub(crate) async fn delete_all(user: CurrentUser, input: Input) -> Result {
    let mut state = user.state.clone();
    let mut ctx = ViewCtx::from_input(&input);
    state.recipes.clear();
    if ctx.list == List::Week {
        ctx.sel.clear();
    }
    save_and_respond(&user, &state, &ctx, "Cleared this week").await
}

/// Favorites live on the recipes page; this keeps old links working.
pub(crate) async fn favorites(_: CurrentUser) -> Response {
    http::redirect(StatusCode::FOUND, &recipes_url(List::Favorites, "", ""))
}

pub(crate) async fn toggle_favorite(
    user: CurrentUser,
    Path(id): Path<String>,
    input: Input,
) -> Result {
    let mut state = user.state.clone();
    if state.is_favorite(&id) {
        state.delete_favorite(&id);
    } else {
        state.add_favorite(&id);
    }
    save_and_respond(&user, &state, &ViewCtx::from_input(&input), "").await
}
