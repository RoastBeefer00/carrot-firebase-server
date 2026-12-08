//! The pages, and the actions on days.

use axum::extract::Path;
use axum::http::StatusCode;
use hypertext::{Raw, prelude::*};

use crate::model::days::{Day, by_day};
use crate::model::state::{Recipe, State};
use crate::text::{GroceryItem, combine};
use crate::views::{self, List, PlanData, RecipesData, Shell, View, Week, day_long, recipes_url};
use crate::web::error::{Error, Result};
use crate::web::extract::{CurrentUser, ViewCtx};
use crate::web::http::{Input, Page};

fn listed_for_groceries(state: &State) -> impl Iterator<Item = &Recipe> {
    state.recipes.iter().filter(|r| !r.skip_groceries)
}

fn grocery_items(state: &State) -> Vec<GroceryItem> {
    let _span = tracing::info_span!("groceries").entered();
    let lines: Vec<&String> = listed_for_groceries(state)
        .flat_map(|r| &r.ingredients)
        .collect();
    combine(&lines)
}

pub(crate) fn shell(state: &State, active: Option<View>, toast: &str) -> Shell {
    Shell {
        user: state.user.clone(),
        active,
        grocery_count: grocery_items(state).len(),
        is_admin: state.user.is_admin(),
        toast: toast.into(),
    }
}

/// The user's favorites, using this week's copy of any that are planned.
fn favorite_recipes(user: &CurrentUser, state: &State) -> Vec<Recipe> {
    state
        .favorites
        .iter()
        .flatten()
        .filter_map(|id| {
            let listed = state.find_recipe(id).cloned();
            let in_week = listed.is_some();
            let mut r = listed.or_else(|| user.app.cache.get(id))?;
            r.favorite = true;
            r.in_week = in_week;
            Some(r)
        })
        .collect()
}

fn recipes_data(user: &CurrentUser, state: &State, ctx: &ViewCtx, week: Week) -> RecipesData {
    let mut meals = by_day(&state.recipes);
    for meal in &mut meals {
        meal.in_week = true;
    }
    let mut data = RecipesData {
        list: ctx.list,
        meals,
        favorites: favorite_recipes(user, state),
        selected: None,
        week,
        detail: false,
    };
    data.selected = data.shown().iter().rposition(|r| r.id == ctx.sel);
    data.detail = data.selected.is_some();
    // With nothing selected, the desktop layout shows the first recipe.
    if data.selected.is_none() && !data.shown().is_empty() {
        data.selected = Some(0);
    }
    data
}

/// The contents of `#page`, for `state`, which may differ from what was loaded.
fn content(user: &CurrentUser, state: &State, ctx: &ViewCtx, toast: &str) -> String {
    let _span = tracing::info_span!("render", view = ctx.view.as_str()).entered();
    // Recipes just added don't have `favorite` set yet.
    let mut state = state.clone();
    state.mark_favorites();
    let shell = shell(&state, Some(ctx.view), toast);
    let week = user.week(ctx);
    match ctx.view {
        View::Recipes => {
            let data = recipes_data(user, &state, ctx, week);
            views::recipes_page(&shell, &data).render().into_inner()
        }
        View::Groceries => {
            let items = grocery_items(&state);
            let meals = listed_for_groceries(&state).count();
            views::grocery_page(&shell, &items, meals)
                .render()
                .into_inner()
        }
        View::Plan => {
            let data = PlanData {
                recipes: state.recipes,
                week,
            };
            views::plan_page(&shell, &data).render().into_inner()
        }
    }
}

/// A rendered page inside the whole document.
pub(crate) fn document(page: String) -> Page {
    // XSS SAFETY: `page` is the output of the templates, which escape.
    let page = Raw::<String>::dangerously_create(page);
    Page::new(views::index(page))
}

fn full_page(user: &CurrentUser, ctx: ViewCtx) -> Page {
    document(content(user, &user.state, &ctx, ""))
}

/// Answers an action with the current page re-rendered and a toast. On the
/// recipes page the address follows the selection.
pub(crate) fn respond(user: &CurrentUser, state: &State, ctx: &ViewCtx, toast: &str) -> Page {
    let replace_url = (ctx.view == View::Recipes)
        .then(|| recipes_url(ctx.list, &ctx.sel, &user.week(ctx).param()));
    Page {
        body: content(user, state, ctx, toast),
        replace_url,
    }
}

/// Saves the state, then responds.
pub(crate) async fn save_and_respond(
    user: &CurrentUser,
    state: &State,
    ctx: &ViewCtx,
    toast: &str,
) -> Result {
    user.app.db.save_state(state).await?;
    Ok(respond(user, state, ctx, toast))
}

pub(crate) async fn index(user: CurrentUser, input: Input) -> Page {
    let ctx = ViewCtx {
        week: input.query.get("week").into(),
        ..ViewCtx::default()
    };
    full_page(&user, ctx)
}

pub(crate) async fn recipes_page(user: CurrentUser, input: Input) -> Page {
    let query = &input.query;
    let ctx = ViewCtx {
        view: View::Recipes,
        sel: query.get("id").into(),
        list: List::from_param(query.get("list")),
        week: query.get("week").into(),
    };
    full_page(&user, ctx)
}

pub(crate) async fn groceries_page(user: CurrentUser) -> Page {
    let ctx = ViewCtx {
        view: View::Groceries,
        ..ViewCtx::default()
    };
    full_page(&user, ctx)
}

/// Renders a page into `#page`, for moving around without a full load.
pub(crate) async fn view(user: CurrentUser, input: Input) -> Page {
    content(&user, &user.state, &ViewCtx::from_input(&input), "").into()
}

pub(crate) async fn grocery_drawer(user: CurrentUser) -> Page {
    let items = grocery_items(&user.state);
    let meals = listed_for_groceries(&user.state).count();
    Page::new(views::grocery_drawer(&items, meals))
}

/// Plans a recipe for a day, or unplans it when `day` is empty.
pub(crate) async fn set_day(user: CurrentUser, Path(id): Path<String>, input: Input) -> Result {
    let mut state = user.state.clone();
    let day = Day::parse(input.form.get("day")).ok_or(Error::Status(StatusCode::BAD_REQUEST))?;
    let recipe = state
        .set_day(&id, day.clone())
        .ok_or(Error::Status(StatusCode::NOT_FOUND))?;
    let toast = if day.is_unplanned() {
        format!("{} moved to Not planned", recipe.name)
    } else {
        format!("{} planned for {}", recipe.name, day_long(&day))
    };
    save_and_respond(&user, &state, &ViewCtx::from_input(&input), &toast).await
}

/// Trades the days of two recipes.
pub(crate) async fn swap_days(user: CurrentUser, Path(id): Path<String>, input: Input) -> Result {
    let mut state = user.state.clone();
    let (a, b) = state
        .swap_days(&id, input.form.get("with"))
        .ok_or(Error::Status(StatusCode::NOT_FOUND))?;
    let toast = format!("Swapped {} and {}", a.name, b.name);
    save_and_respond(&user, &state, &ViewCtx::from_input(&input), &toast).await
}
