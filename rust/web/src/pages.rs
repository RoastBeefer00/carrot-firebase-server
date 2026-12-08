//! Port of `handlers/pages.go` and `handlers/groceries.go`.

use axum::http::StatusCode;
use carrot_core::days::{by_day, parse_day, week_start};
use carrot_core::state::{Recipe, State};
use carrot_core::text::shared::{GroceryItem, combine};
use carrot_views::{PlanData, RecipesData, Shell, Week, day_long, recipes_url};
use hypertext::{Raw, prelude::*};

use crate::Context;
use crate::echo::{Params, Reply, failure};

/// Which page is showing. Every request from inside `#page` sends it.
#[derive(Default)]
pub(crate) struct ViewCtx {
    /// "plan", "recipes" or "groceries".
    pub view: String,
    /// The selected recipe on the recipes page.
    pub sel: String,
    /// "week" or "fav" on the recipes page.
    pub list: String,
    /// The Monday of the week shown, or empty for the current week.
    pub week: String,
}

impl ViewCtx {
    fn new(view: &str, sel: &str, list: &str, week: &str) -> Self {
        let view = match view {
            "recipes" | "groceries" => view,
            _ => "plan",
        };
        let list = if list == "fav" { "fav" } else { "week" };
        ViewCtx {
            view: view.into(),
            sel: sel.into(),
            list: list.into(),
            week: week.into(),
        }
    }

    pub(crate) fn from(form: &Params) -> Self {
        ViewCtx::new(
            form.get("view"),
            form.get("sel"),
            form.get("list"),
            form.get("week"),
        )
    }
}

/// The week a request is for, defaulting to the current one.
fn week(context: &Context, v: &ViewCtx) -> Week {
    let today = context.today;
    let start = week_start(parse_day(&v.week).unwrap_or(today));
    Week { start, today }
}

fn listed_for_groceries(state: &State) -> impl Iterator<Item = &Recipe> {
    state.recipes.iter().filter(|r| !r.skip_groceries)
}

fn grocery_items(state: &State) -> Vec<GroceryItem> {
    let lines: Vec<&String> = listed_for_groceries(state)
        .flat_map(|r| &r.ingredients)
        .collect();
    combine(&lines)
}

pub(crate) fn shell(state: &State, active: &str, toast: &str) -> Shell {
    Shell {
        user: state.user.clone(),
        active: active.into(),
        grocery_count: grocery_items(state).len(),
        is_admin: state.user.is_admin(),
        toast: toast.into(),
    }
}

/// The user's favorites, using this week's copy of any that are planned.
fn favorite_recipes(context: &Context, state: &State) -> Vec<Recipe> {
    state
        .favorites
        .iter()
        .flatten()
        .filter_map(|id| {
            let listed = state.find_recipe(id).cloned();
            let in_week = listed.is_some();
            let mut r = listed.or_else(|| context.app.cache.get(id))?;
            r.favorite = true;
            r.in_week = in_week;
            Some(r)
        })
        .collect()
}

fn recipes_data(context: &Context, state: &State, v: &ViewCtx) -> RecipesData {
    let mut meals = by_day(&state.recipes);
    for meal in &mut meals {
        meal.in_week = true;
    }
    let mut data = RecipesData {
        list: v.list.clone(),
        meals,
        favorites: favorite_recipes(context, state),
        selected: None,
        week: week(context, v),
        detail: false,
    };
    data.selected = data.shown().iter().rposition(|r| r.id == v.sel);
    data.detail = data.selected.is_some();
    // With nothing selected, the desktop layout shows the first recipe.
    if data.selected.is_none() && !data.shown().is_empty() {
        data.selected = Some(0);
    }
    data
}

/// The contents of `#page`.
fn page_content(context: &Context, state: &State, v: &ViewCtx, toast: &str) -> String {
    // Favorite isn't saved with the recipe, and recipes just added don't have it.
    let mut state = state.clone();
    for i in 0..state.recipes.len() {
        state.recipes[i].favorite = state.is_favorite(&state.recipes[i].id);
    }
    let shell = shell(&state, &v.view, toast);
    match v.view.as_str() {
        "recipes" => {
            let data = recipes_data(context, &state, v);
            carrot_views::recipes_page(&shell, &data)
                .render()
                .into_inner()
        }
        "groceries" => {
            let items = grocery_items(&state);
            let meals = listed_for_groceries(&state).count();
            carrot_views::grocery_page(&shell, &items, meals)
                .render()
                .into_inner()
        }
        _ => {
            let data = PlanData {
                recipes: state.recipes.clone(),
                week: week(context, v),
            };
            carrot_views::plan_page(&shell, &data).render().into_inner()
        }
    }
}

/// A rendered page inside the whole document.
pub(crate) fn document(page: String) -> Reply {
    // XSS SAFETY: `page` is the output of the templates, which escape.
    let page = Raw::<String>::dangerously_create(page);
    Reply::Html(carrot_views::index(page).render().into_inner())
}

fn render_full(context: &Context, v: &ViewCtx) -> Reply {
    document(page_content(context, &context.state, v, ""))
}

/// Answers an action with the current page re-rendered and a toast. On the
/// recipes page the address follows the selection.
pub(crate) fn respond(context: &Context, state: &State, v: &ViewCtx, toast: &str) -> Reply {
    let body = page_content(context, state, v, toast);
    if v.view == "recipes" {
        let url = recipes_url(&v.list, &v.sel, &week(context, v).param());
        Reply::HtmlAt(body, url)
    } else {
        Reply::Html(body)
    }
}

/// Saves the state, then responds.
pub(crate) async fn save_and_respond(
    context: &Context,
    state: &State,
    v: &ViewCtx,
    toast: &str,
) -> Reply {
    match context.app.db.save_state(state).await {
        Ok(()) => respond(context, state, v, toast),
        Err(error) => failure(error),
    }
}

pub(crate) fn index(context: Context) -> Reply {
    let week = context.request.query.get("week");
    render_full(&context, &ViewCtx::new("plan", "", "", week))
}

pub(crate) fn recipes_page(context: Context) -> Reply {
    let q = &context.request.query;
    let v = ViewCtx::new("recipes", q.get("id"), q.get("list"), q.get("week"));
    render_full(&context, &v)
}

pub(crate) fn groceries_page(context: Context) -> Reply {
    render_full(&context, &ViewCtx::new("groceries", "", "", ""))
}

/// Renders a page into `#page`, for moving around without a full load.
pub(crate) fn view(context: Context) -> Reply {
    let v = ViewCtx::from(&context.request.form);
    Reply::Html(page_content(&context, &context.state, &v, ""))
}

pub(crate) fn grocery_drawer(context: Context) -> Reply {
    let items = grocery_items(&context.state);
    let meals = listed_for_groceries(&context.state).count();
    Reply::Html(
        carrot_views::grocery_drawer(&items, meals)
            .render()
            .into_inner(),
    )
}

/// Plans a recipe for a day, or unplans it when `day` is empty.
pub(crate) async fn set_day(context: Context, id: &str) -> Reply {
    let mut state = context.state.clone();
    let day = context.request.form.get("day");
    if !carrot_core::days::valid_day(day) {
        return Reply::Status(StatusCode::BAD_REQUEST);
    }
    let Some(r) = state.set_day(id, day) else {
        return Reply::Status(StatusCode::NOT_FOUND);
    };
    let toast = if day.is_empty() {
        format!("{} moved to Not planned", r.name)
    } else {
        format!("{} planned for {}", r.name, day_long(day))
    };
    let v = ViewCtx::from(&context.request.form);
    save_and_respond(&context, &state, &v, &toast).await
}

/// Trades the days of two recipes.
pub(crate) async fn swap_days(context: Context, id: &str) -> Reply {
    let mut state = context.state.clone();
    let Some((a, b)) = state.swap_days(id, context.request.form.get("with")) else {
        return Reply::Status(StatusCode::NOT_FOUND);
    };
    let toast = format!("Swapped {} and {}", a.name, b.name);
    let v = ViewCtx::from(&context.request.form);
    save_and_respond(&context, &state, &v, &toast).await
}
