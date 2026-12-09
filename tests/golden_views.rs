//! The templates against recorded pages. They matched the Go original's byte for
//! byte, then took hypertext's escaping, with nothing else changed.

use carrot::model::days::Day;
use carrot::model::state::{Recipe, User};
use carrot::views::{List, RecipesData, Shell, View, Week};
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
            day: Day::stored(&r.day),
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
        carrot::views::index(view).render().into_inner()
    } else {
        view.render().into_inner()
    }
}

fn render(input: &str) -> Result<String, String> {
    let p: Probe = serde_json::from_str(input).map_err(|_| "bad input".to_string())?;
    // Go's probe ignores a bad date, which leaves its zero time.
    let date =
        |day: &str| carrot::model::days::parse_day(day).unwrap_or(jiff::civil::date(1, 1, 1));
    let meals = usize::try_from(p.meals).unwrap_or_default();
    let shell = Shell {
        user: User {
            email: p.shell.user.email,
            uid: p.shell.user.uid,
            display_name: p.shell.user.display_name,
        },
        active: (!p.shell.active.is_empty()).then(|| View::from_param(&p.shell.active)),
        grocery_count: p.shell.grocery_count,
        is_admin: p.shell.is_admin,
        toast: p.shell.toast,
    };
    let items = carrot::text::combine(&p.lines.unwrap_or_default());
    let full = p.full;
    Ok(match p.view.as_str() {
        "recipes" => {
            let data = RecipesData {
                list: List::from_param(&p.list),
                meals: recipes(p.recipes),
                favorites: recipes(p.favorites),
                selected: usize::try_from(p.selected).ok(),
                week: Week {
                    start: date(&p.week),
                    today: date(&p.today),
                },
                detail: p.detail,
            };
            finish(carrot::views::recipes_page(&shell, &data), full)
        }
        "groceries" => finish(carrot::views::grocery_page(&shell, &items, meals), full),
        "drawer" => finish(carrot::views::grocery_drawer(&items, meals), full),
        "admin" => finish(carrot::views::admin_page(&shell), full),
        "adminPanel" => finish(carrot::views::admin_panel(), full),
        "recipeForm" => finish(carrot::views::add_recipe_form(&p.recipe.into()), full),
        "typeahead" => finish(carrot::views::typeahead(&recipes(p.recipes)), full),
        other => return Err(format!("unknown view {other:?}")),
    })
}

/// `BLESS=1 cargo test --test golden_views` records what the templates produce
/// now, after a change to them that is meant. Look at the diff before committing.
#[test]
fn matches_every_recorded_page() {
    let cases = include_str!("golden/views.jsonl");
    let bless = std::env::var_os("BLESS").is_some();
    let mut blessed = String::new();
    let mut count = 0;
    for line in cases.lines() {
        let case: serde_json::Value = serde_json::from_str(line).expect("a case");
        let arg = |i: usize| case["args"][i].as_str().expect("a string").to_string();
        let got = match case["fn"].as_str().expect("a name") {
            "RecipesURL" => carrot::views::recipes_url(List::from_param(&arg(0)), &arg(1), &arg(2)),
            "DayLong" => carrot::views::day_long(&Day::stored(&arg(0))),
            "RenderView" => render(&arg(0)).expect("a page"),
            other => panic!("unknown function {other}"),
        };
        if bless {
            let mut case = case;
            case["ok"] = got.into();
            blessed += &format!("{case}\n");
        } else {
            assert_eq!(Some(got.as_str()), case["ok"].as_str(), "{}", case["args"]);
        }
        count += 1;
    }
    if bless {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/views.jsonl");
        std::fs::write(path, blessed).expect("written");
    }
    assert!(count > 900, "{count} cases");
}
