//! What pages are rendered from: the week, the lists, addresses and asset versions.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{LazyLock, PoisonError, RwLock};

use crate::model::days::{add_days, by_day, parse_day, week_days, week_start};
use crate::model::state::{Recipe, User};
use jiff::civil::Date;
use sha2::{Digest, Sha256};

/// The three main pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Plan,
    Recipes,
    Groceries,
}

impl View {
    pub fn as_str(self) -> &'static str {
        match self {
            View::Plan => "plan",
            View::Recipes => "recipes",
            View::Groceries => "groceries",
        }
    }

    /// Anything unknown is the plan.
    pub fn from_param(value: &str) -> Self {
        match value {
            "recipes" => View::Recipes,
            "groceries" => View::Groceries,
            _ => View::Plan,
        }
    }
}

/// The two lists on the recipes page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum List {
    #[default]
    Week,
    Favorites,
}

impl List {
    pub fn as_str(self) -> &'static str {
        match self {
            List::Week => "week",
            List::Favorites => "fav",
        }
    }

    /// Anything unknown is the week.
    pub fn from_param(value: &str) -> Self {
        match value {
            "fav" => List::Favorites,
            _ => List::Week,
        }
    }
}

/// What the header, bottom navigation and toast need on every page.
#[derive(Clone, Debug, Default)]
pub struct Shell {
    pub user: User,
    /// `None` for pages outside the three tabs.
    pub active: Option<View>,
    pub grocery_count: usize,
    pub is_admin: bool,
    pub toast: String,
}

/// The week a page is showing, Monday through Sunday.
#[derive(Clone, Copy, Debug)]
pub struct Week {
    pub start: Date,
    pub today: Date,
}

fn format(date: Date, layout: &str) -> String {
    date.strftime(layout).to_string()
}

pub(crate) fn iso(date: Date) -> String {
    format(date, "%Y-%m-%d")
}

pub(crate) fn weekday_short(date: Date) -> String {
    format(date, "%a")
}

pub(crate) fn weekday_long(date: Date) -> String {
    format(date, "%A")
}

/// Such as "Monday, Nov 9".
pub(crate) fn date_long(date: Date) -> String {
    format(date, "%A, %b %-d")
}

fn month_day(date: Date) -> String {
    format(date, "%b %-d")
}

impl Week {
    pub fn days(self) -> [Date; 7] {
        week_days(self.start)
    }

    /// Empty for the current week, so plain links always open on it.
    pub fn param(self) -> String {
        if self.start == week_start(self.today) {
            String::new()
        } else {
            iso(self.start)
        }
    }

    pub(crate) fn shifted(self, weeks: i64) -> Self {
        Self {
            start: add_days(self.start, 7 * weeks),
            ..self
        }
    }

    pub(crate) fn label(self) -> String {
        let seconds = self.start.duration_since(week_start(self.today)).as_secs();
        match seconds / (7 * 24 * 60 * 60) {
            0 => "This week".into(),
            1 => "Next week".into(),
            -1 => "Last week".into(),
            _ => format!("Week of {}", month_day(self.start)),
        }
    }

    /// Such as "Nov 9 – 15" or "Nov 30 – Dec 6".
    pub(crate) fn range(self) -> String {
        let end = add_days(self.start, 6);
        if end.month() == self.start.month() {
            format!("{} – {}", month_day(self.start), end.day())
        } else {
            format!("{} – {}", month_day(self.start), month_day(end))
        }
    }

    pub(crate) fn contains(self, day: &str) -> bool {
        parse_day(day).is_some_and(|d| d >= self.start && d < add_days(self.start, 7))
    }

    /// The week's dates followed by "" for not planned.
    pub(crate) fn choices(self) -> Vec<String> {
        let mut choices: Vec<String> = self.days().map(iso).into();
        choices.push(String::new());
        choices
    }
}

/// What the plan page shows.
#[derive(Clone, Debug)]
pub struct PlanData {
    pub recipes: Vec<Recipe>,
    pub week: Week,
}

/// Planned recipes that aren't in the week shown.
pub(crate) fn elsewhere(recipes: &[Recipe], week: Week) -> Vec<Recipe> {
    by_day(recipes)
        .into_iter()
        .filter(|r| !r.day.is_empty() && !week.contains(&r.day))
        .collect()
}

pub(crate) fn plan_summary(d: &PlanData) -> String {
    if d.recipes.is_empty() {
        return d.week.range();
    }
    let planned = d.recipes.iter().filter(|r| d.week.contains(&r.day)).count();
    format!("{} · {planned} planned", d.week.range())
}

/// What the recipes page shows.
#[derive(Clone, Debug)]
pub struct RecipesData {
    pub list: List,
    pub meals: Vec<Recipe>,
    pub favorites: Vec<Recipe>,
    /// Index into [`Self::shown`].
    pub selected: Option<usize>,
    pub week: Week,
    /// Shows the selected recipe instead of the list on a phone.
    pub detail: bool,
}

impl RecipesData {
    pub fn shown(&self) -> &[Recipe] {
        if self.list == List::Favorites {
            &self.favorites
        } else {
            &self.meals
        }
    }

    pub(crate) fn selected_recipe(&self) -> Option<&Recipe> {
        self.shown().get(self.selected?)
    }

    pub(crate) fn selected_id(&self) -> &str {
        match self.selected_recipe() {
            Some(r) if self.detail => &r.id,
            _ => "",
        }
    }
}

pub(crate) fn recipes_on<'a>(
    recipes: &'a [Recipe],
    day: &'a str,
) -> impl Iterator<Item = &'a Recipe> {
    recipes.iter().filter(move |r| r.day == day)
}

pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A stored day in full, such as "Monday, Nov 9", or "" for none.
pub fn day_long(day: &str) -> String {
    parse_day(day).map(date_long).unwrap_or_default()
}

/// Such as "Mon, Nov 9".
pub(crate) fn day_short(day: &str) -> String {
    parse_day(day)
        .map(|d| format(d, "%a, %b %-d"))
        .unwrap_or_default()
}

/// Such as "Mon 9".
pub(crate) fn day_chip(day: &str) -> String {
    parse_day(day)
        .map(|d| format(d, "%a %-d"))
        .unwrap_or_default()
}

pub(crate) fn day_label(r: &Recipe) -> String {
    if r.day.is_empty() {
        "Not planned yet".into()
    } else {
        day_long(&r.day)
    }
}

/// JSON as Go's `encoding/json` writes it, which also escapes `< > &`.
pub(crate) fn go_json(value: &serde_json::Value) -> String {
    value
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// The `hx-vals` object for these pairs, with sorted keys.
pub(crate) fn vals(pairs: &[(&str, &str)]) -> String {
    let map: BTreeMap<&str, &str> = pairs.iter().copied().collect();
    go_json(&serde_json::json!(map))
}

/// `url.QueryEscape`.
fn query_escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(b));
            }
            b' ' => out.push('+'),
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn plan_url(week: &str) -> String {
    if week.is_empty() {
        "/".into()
    } else {
        format!("/?week={}", query_escape(week))
    }
}

pub fn recipes_url(list: List, id: &str, week: &str) -> String {
    let query: Vec<String> = [
        ("id", id),
        // The week is the default list, so it is left out.
        (
            "list",
            if list == List::Favorites {
                list.as_str()
            } else {
                ""
            },
        ),
        ("week", week),
    ]
    .iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(key, value)| format!("{key}={}", query_escape(value)))
    .collect();
    if query.is_empty() {
        "/recipes".into()
    } else {
        format!("/recipes?{}", query.join("&"))
    }
}

/// A static file's URL path to a hash of its contents.
static ASSET_VERSIONS: LazyLock<RwLock<HashMap<String, String>>> = LazyLock::new(Default::default);

/// Hashes every file under `dir`, so pages can link to each by a URL that
/// changes whenever the file does. Files are linked under the folder's name.
pub fn load_asset_versions(dir: &Path) -> std::io::Result<()> {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    hash_files(dir, &format!("/{name}"))
}

fn hash_files(dir: &Path, url: &str) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let url = format!("{url}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            hash_files(&entry.path(), &url)?;
            continue;
        }
        let sum = Sha256::digest(std::fs::read(entry.path())?);
        let hash: String = sum.iter().take(6).map(|b| format!("{b:02x}")).collect();
        ASSET_VERSIONS
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(url, hash);
    }
    Ok(())
}

/// The versioned URL for a static file.
pub(crate) fn asset(path: &str) -> String {
    let versions = ASSET_VERSIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner);
    match versions.get(path) {
        Some(v) => format!("{path}?v={v}"),
        None => path.to_string(),
    }
}
