//! The comparison surface of `views/`. The templates are in `carrot-views`; this
//! turns a JSON description of a view into the calls that render it.

#![forbid(unsafe_code)]

use carrot_core::state::{Recipe, User};
use carrot_views::{PlanData, RecipesData, Shell, Week};
use hypertext::prelude::*;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct ProbeRecipe {
    name: String,
    time: String,
    ingredients: Option<Vec<String>>,
    steps: Option<Vec<String>>,
    id: String,
    favorite: bool,
    skip_groceries: bool,
    day: String,
    in_week: bool,
}

impl From<ProbeRecipe> for Recipe {
    fn from(r: ProbeRecipe) -> Self {
        Recipe {
            name: r.name,
            time: r.time,
            ingredients: r.ingredients.unwrap_or_default(),
            steps: r.steps.unwrap_or_default(),
            id: r.id,
            favorite: r.favorite,
            skip_groceries: r.skip_groceries,
            day: r.day,
            in_week: r.in_week,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct ProbeUser {
    email: String,
    uid: String,
    display_name: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct ProbeShell {
    user: ProbeUser,
    active: String,
    grocery_count: usize,
    is_admin: bool,
    toast: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Probe {
    view: String,
    shell: ProbeShell,
    week: String,
    today: String,
    recipes: Option<Vec<ProbeRecipe>>,
    favorites: Option<Vec<ProbeRecipe>>,
    list: String,
    selected: i64,
    detail: bool,
    lines: Option<Vec<String>>,
    meals: i64,
    recipe: ProbeRecipe,
    full: bool,
}

fn recipes(list: Option<Vec<ProbeRecipe>>) -> Vec<Recipe> {
    list.unwrap_or_default()
        .into_iter()
        .map(Into::into)
        .collect()
}

fn finish(view: impl Renderable, full: bool) -> String {
    if full {
        carrot_views::index(view).render().into_inner()
    } else {
        view.render().into_inner()
    }
}

fn render(input: &str) -> Result<String, String> {
    let p: Probe = serde_json::from_str(input).map_err(|_| "bad input".to_string())?;
    // Go's probe ignores a bad date, which leaves its zero time.
    let date = |day: &str| carrot_core::days::parse_day(day).unwrap_or(jiff::civil::date(1, 1, 1));
    let meals = usize::try_from(p.meals).unwrap_or_default();
    let shell = Shell {
        user: User {
            email: p.shell.user.email,
            uid: p.shell.user.uid,
            display_name: p.shell.user.display_name,
        },
        active: p.shell.active,
        grocery_count: p.shell.grocery_count,
        is_admin: p.shell.is_admin,
        toast: p.shell.toast,
    };
    let items = carrot_core::text::shared::combine(&p.lines.unwrap_or_default());
    let full = p.full;
    Ok(match p.view.as_str() {
        "plan" => {
            let data = PlanData {
                recipes: recipes(p.recipes),
                week: Week {
                    start: date(&p.week),
                    today: date(&p.today),
                },
            };
            finish(carrot_views::plan_page(&shell, &data), full)
        }
        "recipes" => {
            let data = RecipesData {
                list: p.list,
                meals: recipes(p.recipes),
                favorites: recipes(p.favorites),
                selected: usize::try_from(p.selected).ok(),
                week: Week {
                    start: date(&p.week),
                    today: date(&p.today),
                },
                detail: p.detail,
            };
            finish(carrot_views::recipes_page(&shell, &data), full)
        }
        "groceries" => finish(carrot_views::grocery_page(&shell, &items, meals), full),
        "drawer" => finish(carrot_views::grocery_drawer(&items, meals), full),
        "admin" => finish(carrot_views::admin_page(&shell), full),
        "adminPanel" => finish(carrot_views::admin_panel(), full),
        "recipeForm" => finish(carrot_views::add_recipe_form(&p.recipe.into()), full),
        "typeahead" => finish(carrot_views::typeahead(&recipes(p.recipes)), full),
        "spinner" => finish(carrot_views::loading_spinner(&p.list), full),
        other => return Err(format!("unknown view {other:?}")),
    })
}

/// Port of `PlanURL`.
pub fn plan_url(week: String) -> Result<String, String> {
    Ok(carrot_views::plan_url(&week))
}

/// Port of `RecipesURL`.
pub fn recipes_url(list: String, id: String, week: String) -> Result<String, String> {
    Ok(carrot_views::recipes_url(&list, &id, &week))
}

/// Port of `DayLong`.
pub fn day_long(day: String) -> Result<String, String> {
    Ok(carrot_views::day_long(&day))
}

/// Port of `RenderView` (`views/portprobe.go`).
pub fn render_view(input: String) -> Result<String, String> {
    render(&input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_and_days() {
        assert_eq!(plan_url(String::new()).as_deref(), Ok("/"));
        assert_eq!(
            recipes_url("fav".into(), "a b&c".into(), String::new()).as_deref(),
            Ok("/recipes?id=a+b%26c&list=fav")
        );
        assert_eq!(
            day_long("2026-11-09".into()).as_deref(),
            Ok("Monday, Nov 9")
        );
        assert_eq!(day_long("Mon".into()).as_deref(), Ok(""));
    }

    #[test]
    fn values_are_escaped_as_go_does() {
        let html = render(r#"{"View":"typeahead","Recipes":[{"Name":"<a'\"&","Id":"x"}]}"#);
        assert!(html.is_ok_and(|h| h.contains("&lt;a&#39;&#34;&amp;")));
        assert!(render(r#"{"View":"nope"}"#).is_err());
        assert_eq!(render("not json"), Err("bad input".to_string()));
    }
}
