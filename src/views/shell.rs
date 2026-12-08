//! Port of `views/shell.templ`, `views/icons.templ` and `views/controls.templ`.

use crate::model::state::Recipe;
use hypertext::prelude::*;

use crate::views::data::{List, Shell, View, Week, plan_url, recipes_url, vals};
use crate::views::{attr, classes, hypertext_elements, lit, text};

fn icon_path(name: &str) -> &'static str {
    match name {
        "cart" => {
            "M7 22q-.825 0-1.412-.587T5 20q0-.825.588-1.412T7 18q.825 0 1.413.588T9 20q0 .825-.587 1.413T7 22m10 0q-.825 0-1.412-.587T15 20q0-.825.588-1.412T17 18q.825 0 1.413.588T20 20q0 .825-.587 1.413T17 22M6.15 6l2.4 5h7l2.75-5zM5.2 4h14.75q.575 0 .875.513t.025 1.037l-3.55 6.4q-.275.5-.737.775T15.55 13H8.1L7 15h11q.425 0 .713.288T19 16q0 .425-.288.713T18 17H7q-1.125 0-1.7-.988t-.05-1.962L6.6 11.6L3 4H2q-.425 0-.712-.288T1 3q0-.425.288-.712T2 2h1.625q.275 0 .525.15t.375.425z"
        }
        "heart" => {
            "M12 20.325q-.35 0-.712-.125t-.638-.4l-1.725-1.575q-2.65-2.425-4.788-4.812T2 8.15Q2 5.8 3.575 4.225T7.5 2.65q1.325 0 2.5.562t2 1.538q.825-.975 2-1.537t2.5-.563q2.35 0 3.925 1.575T22 8.15q0 2.875-2.125 5.275T15.05 18.25l-1.7 1.55q-.275.275-.637.4t-.713.125M11.05 6.75q-.725-1.025-1.55-1.563t-2-.537q-1.5 0-2.5 1t-1 2.5q0 1.3.925 2.763t2.213 2.837q1.287 1.375 2.65 2.575T12 18.3q.85-.775 2.213-1.975t2.65-2.575q1.287-1.375 2.212-2.837T20 8.15q0-1.5-1-2.5t-2.5-1q-1.175 0-2 .538T12.95 6.75q-.175.25-.425.375T12 7.25q-.275 0-.525-.125t-.425-.375m.95 4.725"
        }
        "heartF" => {
            "M12 20.325q-.35 0-.712-.125t-.638-.4l-1.725-1.575q-2.65-2.425-4.788-4.812T2 8.15Q2 5.8 3.575 4.225T7.5 2.65q1.325 0 2.5.562t2 1.538q.825-.975 2-1.537t2.5-.563q2.35 0 3.925 1.575T22 8.15q0 2.875-2.125 5.275T15.05 18.25l-1.7 1.55q-.275.275-.637.4t-.713.125"
        }
        "swap" => {
            "M17.65 6.35A7.96 7.96 0 0 0 12 4a8 8 0 1 0 7.73 10h-2.08A6 6 0 1 1 12 6c1.66 0 3.14.69 4.22 1.78L13 11h7V4z"
        }
        "trash" => {
            "M7 21q-.825 0-1.412-.587T5 19V6H4V4h5V3h6v1h5v2h-1v13q0 .825-.587 1.413T17 21zM17 6H7v13h10zM9 17h2V8H9zm4 0h2V8h-2zM7 6v13z"
        }
        "search" => {
            "M9.5 3a6.5 6.5 0 0 1 5.18 10.43l5.45 5.44-1.42 1.42-5.44-5.45A6.5 6.5 0 1 1 9.5 3m0 2a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9"
        }
        "plus" => "M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6z",
        "shuffle" => {
            "M10.59 9.17 5.41 4 4 5.41l5.17 5.17zM14.5 4l2.04 2.04L4 18.59 5.41 20 17.96 7.46 20 9.5V4zm.33 9.41-1.41 1.41 3.13 3.13L14.5 20H20v-5.5l-2.04 2.04z"
        }
        "chev" => "M16.59 8.59L12 13.17L7.41 8.59L6 10l6 6l6-6z",
        "right" => "M8.59 16.59L10 18l6-6l-6-6l-1.41 1.41L13.17 12z",
        "left" => "M15.41 7.41L14 6l-6 6l6 6l1.41-1.41L10.83 12z",
        "close" => {
            "M6.4 19L5 17.6l5.6-5.6L5 6.4L6.4 5l5.6 5.6L17.6 5L19 6.4L13.4 12l5.6 5.6l-1.4 1.4l-5.6-5.6z"
        }
        "back" => "M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20z",
        "cal" => {
            "M7 11h2v2H7zm4 0h2v2h-2zm4 0h2v2h-2zM5 22q-.825 0-1.412-.587T3 20V6q0-.825.588-1.412T5 4h1V2h2v2h8V2h2v2h1q.825 0 1.413.588T21 6v14q0 .825-.587 1.413T19 22zm0-2h14V10H5z"
        }
        "book" => {
            "M6.5 2H20v18H6.5a1.5 1.5 0 0 0 0 3H20v-2H6.5a.5.5 0 0 1 0-1H20V2zM6.5 2A2.5 2.5 0 0 0 4 4.5v15A2.5 2.5 0 0 1 6.5 17H18V4H6.5z"
        }
        "grip" => {
            "M9 20a2 2 0 1 1 0-4 2 2 0 0 1 0 4m6 0a2 2 0 1 1 0-4 2 2 0 0 1 0 4m-6-6a2 2 0 1 1 0-4 2 2 0 0 1 0 4m6 0a2 2 0 1 1 0-4 2 2 0 0 1 0 4M9 8a2 2 0 1 1 0-4 2 2 0 0 1 0 4m6 0a2 2 0 1 1 0-4 2 2 0 0 1 0 4"
        }
        _ => "",
    }
}

/// A 24×24 icon. A name ending in "Off" is drawn with a slash.
pub(crate) fn icon(name: &'static str, size: u32) -> impl Renderable {
    let (base, off) = match name.strip_suffix("Off") {
        Some(base) => (base, true),
        None => (name, false),
    };
    rsx! {
        <svg xmlns="http://www.w3.org/2000/svg" width=(size) height=(size) viewBox="0 0 24 24" aria-hidden="true" class="shrink-0">
            <path fill="currentColor" d=(lit(icon_path(base)))></path>
            " "
            @if off {
                <path stroke="currentColor" stroke-width="2" stroke-linecap="round" d="M3 3l18 18"></path>
            }
        </svg>
    }
}

/// Wraps a page in the header, the bottom navigation and the toast.
pub(crate) fn shell<'a>(s: &'a Shell, children: impl Renderable + 'a) -> impl Renderable + 'a {
    rsx! {
        <header class="sticky top-0 z-30 bg-mantle border-b border-surface0">
            <div class="mx-auto max-w-[1400px] flex items-center gap-3 h-14 px-4">
                <a href="/" class="text-lavender text-xl font-semibold tracking-tight whitespace-nowrap">"R&J Meals"</a>
                <nav class="hidden md:flex gap-1 ml-2" aria-label="Pages">(top_tab("/", "Plan", s.active == Some(View::Plan))) (top_tab("/recipes", "Recipes", s.active == Some(View::Recipes)))</nav>
                <div class="ml-auto flex items-center gap-3 min-w-0">
                    <button type="button" hx-get="/api/groceries" hx-target="#drawer" hx-swap="innerHTML" class="hidden md:inline-flex items-center gap-2 h-9 px-3 rounded-lg bg-surface1 hover:bg-surface2 text-text text-sm font-semibold transition-colors">
                        (icon("cart", 18))
                        " Groceries "
                        @if s.grocery_count > 0 {
                            <span class="badge">(s.grocery_count)</span>
                        }
                    </button>
                    " "
                    @if s.is_admin {
                        <a href="/admin" class="px-2.5 py-1 text-xs font-semibold rounded-lg text-crust bg-green hover:opacity-90">"Admin"</a>
                        " "
                    }
                    <span class="text-subtext0 text-sm font-medium truncate max-w-[9rem]">(text(&s.user.display_name))</span>
                </div>
            </div>
        </header>
        (children)
        <nav class="bottom-nav md:hidden" aria-label="Pages">
            (bottom_tab("/", "Plan", "cal", s.active == Some(View::Plan), 0))
            (bottom_tab("/recipes", "Recipes", "book", s.active == Some(View::Recipes), 0))
            (bottom_tab("/groceries", "Groceries", "cart", s.active == Some(View::Groceries), s.grocery_count))
        </nav>
        @if !s.toast.is_empty() {
            <div class="toast" role="status">(text(&s.toast))</div>
        }
    }
}

fn top_tab(href: &'static str, label: &'static str, active: bool) -> impl Renderable {
    let class = classes(
        "h-9 px-3 inline-flex items-center rounded-lg font-medium transition-colors",
        &[
            ("text-lavender bg-lavender/12", active),
            ("text-subtext0 hover:text-text", !active),
        ],
    );
    rsx! {
        <a href=(href) class=(class) aria-current=[active.then_some("page")]>(label)</a>
    }
}

fn bottom_tab(
    href: &'static str,
    label: &'static str,
    name: &'static str,
    active: bool,
    count: usize,
) -> impl Renderable {
    let class = classes("bottom-tab", &[("is-active", active)]);
    rsx! {
        <a href=(href) class=(class) aria-current=[active.then_some("page")]>
            <span class="bottom-tab-icon">
                (icon(name, 22))
                @if count > 0 {
                    <span class="badge">(count)</span>
                }
            </span>
            " "
            (label)
        </a>
    }
}

/// Tells every request which page is showing.
pub(crate) fn view_ctx(
    view: View,
    sel: &str,
    list: Option<List>,
    week: String,
) -> impl Renderable + '_ {
    rsx! {
        <div id="view-ctx" hidden>
            <input type="hidden" name="view" value=(view.as_str())>
            " "
            <input type="hidden" name="sel" value=(attr(sel))>
            " "
            <input type="hidden" name="list" value=(list.map_or("", List::as_str))>
            " "
            <input type="hidden" name="week" value=(attr(&week))>
        </div>
    }
}

/// Steps the page a week back or forward, with a way back to the current one.
pub(crate) fn week_nav(
    view: View,
    list: Option<List>,
    sel: &str,
    week: Week,
) -> impl Renderable + '_ {
    rsx! {
        <div class="flex items-center gap-1">
            (week_step(view, list, sel, week.shifted(-1), "left", "Previous week"))
            (week_step(view, list, sel, week.shifted(1), "right", "Next week"))
            @if !week.param().is_empty() {
                <button type="button" hx-get="/api/view" hx-vals=(attr(week_vals(view, list, sel, ""))) hx-push-url=(attr(week_url(view, list, sel, ""))) class="ml-1 h-8 px-3 rounded-lg text-sm font-semibold text-lavender hover:bg-lavender/12">"Today"</button>
            }
        </div>
    }
}

fn week_step<'a>(
    view: View,
    list: Option<List>,
    sel: &'a str,
    week: Week,
    name: &'static str,
    label: &'static str,
) -> impl Renderable + 'a {
    let param = week.param();
    rsx! {
        <button type="button" hx-get="/api/view" hx-vals=(attr(week_vals(view, list, sel, &param))) hx-push-url=(attr(week_url(view, list, sel, &param))) aria-label=(label) title=(label) class="icon-btn w-9! h-9!">
            (icon(name, 22))
        </button>
    }
}

fn week_vals(view: View, list: Option<List>, sel: &str, week: &str) -> String {
    vals(&[
        ("view", view.as_str()),
        ("list", list.map_or("", List::as_str)),
        ("sel", sel),
        ("week", week),
    ])
}

fn week_url(view: View, list: Option<List>, sel: &str, week: &str) -> String {
    if view == View::Recipes {
        recipes_url(list.unwrap_or_default(), sel, week)
    } else {
        plan_url(week)
    }
}

/// Adds recipes by name or ingredient.
pub(crate) fn search_box() -> impl Renderable {
    rsx! {
        <div class="relative flex-1 basis-[230px] min-w-0" x-data="{ filter: 'name' }" x-on:click.outside="document.getElementById('typeahead-list').innerHTML = ''">
            <form hx-post="/api/recipes/search" class="flex items-center gap-2 h-11 pl-3 pr-1 rounded-xl bg-surface0 border border-surface1 text-overlay1 focus-within:border-lavender focus-within:ring-2 focus-within:ring-lavender/40 transition-colors">
                (icon("search", 18))
                <input type="hidden" name="filter" x-bind:value="filter" value="name">
                " "
                <input id="search-input" name="search" type="text" autocomplete="off" aria-label="Search recipes to add" placeholder="Add a recipe" x-bind:placeholder="filter === 'name' ? 'Add a recipe' : 'Add by ingredient'" class="flex-1 min-w-0 h-full bg-transparent outline-none text-text placeholder-overlay1 text-base" hx-get="/api/recipes/typeahead" hx-include="closest form" hx-sync="this:replace" hx-target="#typeahead-list" hx-swap="outerHTML" hx-trigger="input changed delay:150ms, focus">
                <div class="seg" role="group" aria-label="Search by">
                    <button type="button" x-on:click="filter = 'name'" x-bind:class="{ 'is-on': filter === 'name' }" class="is-on">"Name"</button>
                    " "
                    <button type="button" x-on:click="filter = 'ingredients'" x-bind:class="{ 'is-on': filter === 'ingredients' }">"Ingr."</button>
                </div>
            </form>
            (typeahead_list(&[]))
        </div>
    }
}

pub(crate) fn typeahead_list(recipes: &[Recipe]) -> impl Renderable + '_ {
    rsx! {
        <div id="typeahead-list">
            @if !recipes.is_empty() {
                <ul class="absolute left-0 right-0 top-12 z-40 bg-surface0 border border-surface1 rounded-xl shadow-2xl overflow-hidden p-1">
                    @for r in recipes {
                        <li>
                            <button type="button" hx-post=(attr(format!("/api/recipes/pick/{}", r.id))) class="w-full flex items-center justify-between gap-3 px-3 py-2.5 text-left rounded-lg hover:bg-surface1 active:bg-surface2 transition-colors">
                                <span class="text-text text-sm truncate">(text(&r.name))</span>
                                " "
                                <span class="text-subtext0 text-xs shrink-0">(text(&r.time))</span>
                            </button>
                        </li>
                    }
                </ul>
            }
        </div>
    }
}

pub(crate) fn random_button() -> impl Renderable {
    rsx! {
        <form hx-post="/api/recipes/random" class="flex shrink-0">
            <button type="submit" class="inline-flex items-center gap-2 h-11 pl-4 pr-3 rounded-l-xl bg-surface1 hover:bg-surface2 text-text font-semibold transition-colors">(icon("shuffle", 20)) " Random"</button>
            " "
            <select name="amount" aria-label="How many random recipes" class="h-11 rounded-r-xl bg-surface1 hover:bg-surface2 border-l border-surface2 pl-2 pr-1 text-text font-semibold outline-none cursor-pointer">
                @for n in 1..=5 {
                    <option value=(n)>(n)</option>
                }
            </select>
        </form>
    }
}

/// Whether a recipe counts toward the grocery list.
pub(crate) fn grocery_toggle(r: &Recipe, size: u32) -> impl Renderable + '_ {
    let title = if r.skip_groceries {
        "Not on grocery list"
    } else {
        "On grocery list"
    };
    let class = classes(
        "icon-btn",
        &[(
            "text-lavender bg-lavender/15 hover:bg-lavender/25",
            !r.skip_groceries,
        )],
    );
    rsx! {
        <button type="button" hx-post=(attr(format!("/api/recipes/groceries/{}", r.id))) aria-pressed=(if r.skip_groceries { "false" } else { "true" }) title=(title) aria-label=(title) class=(class)>(icon(if r.skip_groceries { "cartOff" } else { "cart" }, size))</button>
    }
}

pub(crate) fn favorite_button(r: &Recipe, size: u32) -> impl Renderable + '_ {
    let title = if r.favorite {
        "Remove from favorites"
    } else {
        "Add to favorites"
    };
    rsx! {
        <button type="button" hx-post=(attr(format!("/api/recipes/favorites/{}", r.id))) aria-pressed=(if r.favorite { "true" } else { "false" }) title=(title) aria-label=(title) class="icon-btn text-green hover:bg-green/15">(icon(if r.favorite { "heartF" } else { "heart" }, size))</button>
    }
}
