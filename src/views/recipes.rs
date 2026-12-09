//! Templates: formerly `views/recipe.templ`.

use crate::model::state::Recipe;
use crate::text::format_ingredient;
use hypertext::prelude::*;

use crate::views::cook::make_recipe;
use crate::views::data::{
    List, RecipesData, Shell, View, Week, day_chip, day_label, day_long, day_short, elsewhere,
    plural, recipes_on, recipes_url, vals,
};
use crate::views::pages::clear_week;
use crate::views::shell::{
    flag, icon, random_button, search_box, shell, transition_name, view_ctx, week_nav,
};
use crate::views::{classes, hypertext_elements};

/// The quantity written as a fraction.
pub(crate) fn pretty(ingredient: &str) -> String {
    format_ingredient(ingredient)
}

/// The week's meals (or favorites) next to the selected recipe.
pub fn recipes_page<'a>(s: &'a Shell, d: &'a RecipesData) -> impl Renderable + 'a {
    let fav = d.list == List::Favorites;
    let favorites = format!("Favorites · {}", d.favorites.len());
    shell(
        s,
        rsx! {
            (view_ctx(View::Recipes, d.selected_id(), Some(d.list), d.week.param()))
            <div class=(classes("reader", &[("show-detail", d.detail)]))>
                <aside class="reader-list">
                    <div class="flex flex-col gap-2 p-3">
                        <div class="seg seg-full" role="group" aria-label="Show">(list_tab(List::Week, "Meals", d.list == List::Week, d.week)) (list_tab(List::Favorites, &favorites, fav, d.week))</div>
                        @if d.list == List::Week {
                            " "
                            <div>(search_box())</div>
                            <div>(random_button())</div>
                            <div class="flex items-center justify-between gap-2 pl-1">
                                <div class="min-w-0">
                                    <p class="text-text font-semibold leading-tight">(d.week.label())</p>
                                    <p class="text-xs text-subtext0 tabular-nums">(d.week.range())</p>
                                </div>
                                (week_nav(View::Recipes, Some(List::Week), "", d.week))
                            </div>
                        }
                    </div>
                    <div class="reader-scroll">
                        @if d.list == List::Week {
                            (meal_list(d))
                        } @else {
                            (favorite_list(d))
                        }
                    </div>
                    @if d.list == List::Week && !d.meals.is_empty() {
                        <div class="px-4 py-2.5 border-t border-surface0">(clear_week())</div>
                    }
                </aside>
                <main class="reader-pane">
                    @if let Some(r) = d.selected_recipe() {
                        (reader(r, d.list, d.week))
                    } @else if fav {
                        <div class="empty">
                            <b>"No favorites yet"</b>
                            " Tap the heart on a recipe to save it here."
                        </div>
                    } @else {
                        <div class="empty">
                            <b>"Nothing planned yet"</b>
                            " Search for a recipe or add a random one from the Plan page."
                        </div>
                    }
                </main>
            </div>
        },
    )
}

fn list_tab(list: List, label: &str, active: bool, w: Week) -> impl Renderable + '_ {
    let param = w.param();
    rsx! {
        <button type="button" hx-get="/api/view" hx-vals=(vals(&[("view", "recipes"), ("list", list.as_str()), ("sel", ""), ("week", &param)])) hx-push-url=(recipes_url(list, "", &param)) class=(classes("", &[("is-on", active)]))>(label)</button>
    }
}

/// The unplanned meals, which is where new ones land, then every date of the
/// week, then other weeks'.
fn meal_list(d: &RecipesData) -> impl Renderable + '_ {
    let others = elsewhere(&d.meals, d.week);
    let mut days = d.week.choices();
    days.rotate_right(1);
    rsx! {
        @if d.meals.is_empty() {
            <div class="empty m-2">"No meals planned yet."</div>
        } @else {
            @for day in &days {
                <div class="reader-day" data-drop=(day.to_stored())>
                    <h2 class=(classes("label px-3 mb-1", &[("text-lavender!", day.date() == Some(d.week.today))]))>
                        @if day.is_unplanned() {
                            "Not planned"
                        } @else {
                            (day_long(day))
                        }
                    </h2>
                    <ul data-items>
                        @for r in recipes_on(&d.meals, day) {
                            <li>(list_item(r, d, true))</li>
                        }
                    </ul>
                    <p class=(classes("reader-empty", &[("hidden", recipes_on(&d.meals, day).next().is_some())])) data-empty>
                        @if day.is_unplanned() {
                            "Every meal has a day"
                        } @else {
                            "Nothing planned"
                        }
                    </p>
                </div>
            }
            " "
            @if !others.is_empty() {
                <div class="reader-day">
                    <h2 class="label px-3 mb-1">"Other weeks"</h2>
                    <ul>
                        @for r in &others {
                            <li>(list_item(r, d, true))</li>
                        }
                    </ul>
                </div>
            }
        }
    }
}

fn favorite_list(d: &RecipesData) -> impl Renderable + '_ {
    rsx! {
        @if d.favorites.is_empty() {
            <div class="empty m-2">"Tap the heart on a recipe to save it here."</div>
        } @else {
            <ul class="px-0">
                @for r in &d.favorites {
                    <li>(list_item(r, d, false))</li>
                }
            </ul>
        }
    }
}

/// Selects a recipe. Planned items can also be dragged to another day.
fn list_item<'a>(r: &'a Recipe, d: &'a RecipesData, draggable: bool) -> impl Renderable + 'a {
    let param = d.week.param();
    let url = recipes_url(d.list, &r.id, &param);
    let values = vals(&[
        ("view", "recipes"),
        ("list", d.list.as_str()),
        ("sel", &r.id),
        ("week", &param),
    ]);
    let class = classes(
        "reader-item",
        &[
            ("is-on", d.selected_recipe().is_some_and(|s| s.id == r.id)),
            ("is-off", draggable && r.skip_groceries),
        ],
    );
    let show_day = !r.day.is_unplanned() && (!draggable || !d.week.contains(&r.day));
    rsx! {
        <div data-drag=[draggable.then(|| &r.id)] data-key=(&r.id) style=(transition_name(&r.id)) class=(class)>
            @if draggable {
                <span class="grip" data-grip title="Drag to another day">(icon("grip", 18))</span>
                " "
            }
            <a href=(&url) hx-get="/api/view" hx-vals=(&values) hx-push-url=(&url) data-scroll-top class="reader-item-main">
                <span class="reader-item-name">(&r.name)</span>
                " "
                <span class="flex items-center gap-2 text-xs text-subtext0">
                    @if show_day {
                        <span class="text-lavender">(day_short(&r.day))</span>
                        " "
                    } @else if !draggable && r.in_week {
                        <span class="text-lavender">"Not planned"</span>
                        " "
                    }
                    (&r.time)
                    " "
                    @if r.favorite {
                        <span class="text-green">(icon("heartF", 13))</span>
                        " "
                    }
                    @if draggable && r.skip_groceries {
                        <span>"not on list"</span>
                    }
                </span>
            </a>
            " "
            @if draggable {
                // Planning is done from here, without opening the recipe.
                <div class="reader-item-actions">
                    <button type="button" hx-post=(format!("/api/recipes/replace/{}", r.id)) data-optimistic="busy" data-id=(&r.id) title="Swap for another recipe" aria-label="Swap for another recipe" class="icon-btn">(icon("swap", 18))</button>
                    <button type="button" hx-delete=(format!("/api/recipes/{}", r.id)) data-optimistic="remove" data-id=(&r.id) title="Remove" aria-label="Remove" class="icon-btn text-red hover:bg-red/15">(icon("trash", 18))</button>
                </div>
            } @else {
                <span class="text-overlay0 md:hidden">(icon("right", 20))</span>
            }
        </div>
    }
}

fn reader(r: &Recipe, list: List, w: Week) -> impl Renderable + '_ {
    let param = w.param();
    let counts = format!(
        "{} · {}",
        plural(r.ingredients.len(), "ingredient", "ingredients"),
        plural(r.steps.len(), "step", "steps")
    );
    rsx! {
        <article class="reader-article" data-key=(&r.id)>
            <button type="button" hx-get="/api/view" hx-vals=(vals(&[("view", "recipes"), ("list", list.as_str()), ("sel", ""), ("week", &param)])) hx-push-url=(recipes_url(list, "", &param)) class="md:hidden self-start -ml-2 inline-flex items-center gap-2 h-9 px-2 rounded-lg text-subtext0 hover:bg-surface0 font-semibold text-sm">
                (icon("back", 18))
                @if list == List::Favorites {
                    "Favorites"
                } @else {
                    "Meals"
                }
            </button>
            <div>
                <p class="label text-lavender!">
                    @if r.in_week {
                        (day_label(r))
                    } @else {
                        "Favorite · not planned"
                    }
                </p>
                <h1 class="mt-1 text-3xl md:text-4xl font-semibold leading-tight tracking-tight text-text text-balance">(&r.name)</h1>
                <p class="mt-1 text-subtext0">(&r.time) " · " (&counts)</p>
            </div>
            @if r.in_week {
                <div class="md:max-w-xs">(make_recipe(r))</div>
                <div class="flex flex-wrap items-center gap-2">
                    <button type="button" hx-post=(format!("/api/recipes/groceries/{}", r.id)) data-optimistic="toggle" aria-pressed=(flag(!r.skip_groceries)) class="pill">
                        <span class="when-on">(icon("cart", 18)) " On grocery list"</span>
                        <span class="when-off">(icon("cartOff", 18)) " Not on grocery list"</span>
                    </button>
                    (favorite_labeled(r))
                    <button type="button" hx-post=(format!("/api/recipes/replace/{}", r.id)) data-optimistic="busy" data-id=(&r.id) class="ghost-btn">(icon("swap", 18)) " Swap"</button>
                    " "
                    <button type="button" hx-delete=(format!("/api/recipes/{}", r.id)) data-optimistic="remove" data-id=(&r.id) class="ghost-btn text-red!">(icon("trash", 18)) " Remove"</button>
                </div>
                <div class="flex flex-col gap-2">
                    <div class="flex items-center gap-2">
                        <span class="label">"Cook on · " (w.label())</span>
                        (week_nav(View::Recipes, Some(list), &r.id, w))
                    </div>
                    <div class="flex flex-wrap gap-1.5">
                        @for day in w.choices() {
                            <button type="button" hx-post=(format!("/api/plan/day/{}", r.id)) hx-vals=(vals(&[("day", &day.to_stored())])) data-optimistic="choice" data-id=(&r.id) data-day=(day.to_stored()) aria-pressed=(flag(r.day == day)) class="day-chip">
                                @if day.is_unplanned() {
                                    "Not planned"
                                } @else {
                                    (day_chip(&day))
                                }
                            </button>
                        }
                    </div>
                </div>
            } @else {
                <div class="flex flex-wrap items-center gap-2">
                    <button type="button" hx-post=(format!("/api/recipes/week/{}", r.id)) class="inline-flex items-center gap-2 h-11 px-4 rounded-xl bg-lavender text-crust font-semibold hover:opacity-90">(icon("plus", 20)) " Add to this week"</button>
                    (favorite_labeled(r))
                </div>
            }
            <div class="reader-cols">
                <section class="rounded-2xl bg-surface0 p-4">
                    <h2 class="label text-green!">"Ingredients"</h2>
                    <ul class="mt-2 flex flex-col gap-1.5">
                        @for ingredient in &r.ingredients {
                            <li class="flex gap-2 text-text">
                                <span class="text-green">"•"</span>
                                " "
                                (pretty(ingredient))
                            </li>
                        }
                    </ul>
                </section>
                <section>
                    <h2 class="label text-blue!">"Steps"</h2>
                    <ol class="mt-2 flex flex-col gap-3 max-w-[68ch]">
                        @for (i, step) in r.steps.iter().enumerate() {
                            <li class="flex gap-2.5 text-text text-base">
                                <span class="text-blue font-semibold shrink-0 w-6 text-right tabular-nums">(i + 1) "."</span>
                                " "
                                <span>(step)</span>
                            </li>
                        }
                    </ol>
                </section>
            </div>
        </article>
    }
}

fn favorite_labeled(r: &Recipe) -> impl Renderable + '_ {
    rsx! {
        <button type="button" hx-post=(format!("/api/recipes/favorites/{}", r.id)) data-optimistic="toggle" aria-pressed=(flag(r.favorite)) class="ghost-btn text-green!">
            <span class="when-on">(icon("heartF", 18)) " Favorited"</span>
            <span class="when-off">(icon("heart", 18)) " Favorite"</span>
        </button>
    }
}
