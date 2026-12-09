//! Templates: formerly `views/index.templ`, `plan.templ`, `groceries.templ`, `admin.templ`,
//! `typeahead.templ`.

use crate::model::state::Recipe;
use crate::text::GroceryItem;
use hypertext::{Raw, prelude::*};
use serde_json::json;

use crate::views::data::{Shell, View, asset, plural};
use crate::views::hypertext_elements;
use crate::views::shell::{icon, shell, typeahead_list, view_ctx};

/// The inline script of the document, exactly as the original has it.
const SCRIPT: &str = include_str!("page.js");
const FONTS: &str =
    "https://fonts.googleapis.com/css2?family=Outfit:wght@300;400;500;600;700&display=swap";

/// The document around a page.
pub fn index<'a>(page: impl Renderable + 'a) -> impl Renderable + 'a {
    rsx! {
        <!DOCTYPE html>
        <html lang="en" class="mocha">
            <head>
                <meta charset="UTF-8">
                <meta name="viewport" content="width=device-width, initial-scale=1.0">
                <meta name="htmx-config" content=r#"{"historyCacheSize":0,"refreshOnHistoryMiss":true}"#>
                <link rel="preconnect" href="https://fonts.googleapis.com">
                <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
                <link href=(FONTS) rel="stylesheet">
                <link rel="stylesheet" href=(asset("/dist/tailwind.css"))>
                <link rel="icon" href=(asset("/dist/favicon.ico"))>
                <script defer src=(asset("/dist/app.js"))></script>
                // Plugins load before Alpine itself.
                <script defer src="https://cdn.jsdelivr.net/npm/@alpinejs/morph@3.15.12/dist/cdn.min.js"></script>
                <script defer src="https://cdn.jsdelivr.net/npm/alpinejs@3.15.12/dist/cdn.min.js"></script>
                <script src="https://cdn.jsdelivr.net/npm/htmx.org@2.0.10/dist/htmx.min.js"></script>
                // XSS SAFETY: a file of this crate.
                <script>(Raw::dangerously_create(SCRIPT))</script>
                <title>"Magenta Carrot"</title>
            </head>
            <body class="bg-base text-text pb-16 md:pb-0" hx-ext="alpine-morph" hx-target="#page" hx-swap="alpine-morph transition:true" hx-include="#view-ctx" hx-sync="#page:queue all">
                <div id="page">(page)</div>
                <div id="drawer"></div>
            </body>
        </html>
    }
}

/// Removes every meal, after asking once in place.
pub(crate) fn clear_week() -> impl Renderable {
    rsx! {
        <div class="flex items-center justify-center gap-2 flex-wrap text-sm text-subtext0" x-data="{ confirming: false }">
            <button type="button" x-show="!confirming" x-on:click="confirming = true" class="inline-flex items-center gap-2 h-9 px-3 rounded-lg hover:bg-surface0 hover:text-text transition-colors">(icon("trash", 18)) " Clear all meals"</button>
            " "
            <span x-show="confirming" x-cloak>"Remove every meal, in every week?"</span>
            " "
            <button type="button" x-show="confirming" x-cloak hx-delete="/api/recipes/all" class="h-9 px-3 rounded-lg border border-red/45 text-red font-semibold hover:bg-red/10">"Clear all"</button>
            " "
            <button type="button" x-show="confirming" x-cloak x-on:click="confirming = false" class="h-9 px-3 rounded-lg hover:bg-surface0 hover:text-text">"Keep them"</button>
        </div>
    }
}

/// The ingredients of every meal on the grocery list, combined.
fn grocery_list(items: &[GroceryItem], meals: usize) -> impl Renderable + '_ {
    let summary = format!(
        "{} from {}",
        plural(items.len(), "item", "items"),
        plural(meals, "meal", "meals")
    );
    rsx! {
        <div class="flex flex-col gap-3" x-data="groceryList">
            <div class="flex items-start justify-between gap-3">
                <div>
                    <h2 class="text-xl font-semibold text-text">"Grocery list"</h2>
                    <p class="text-sm text-subtext0">(&summary)</p>
                </div>
                <div class="seg" role="group" aria-label="Batch size">
                    <button type="button" x-on:click="doubled = false" x-bind:class="{ 'is-on': !doubled }" class="is-on">"2×"</button>
                    " "
                    <button type="button" x-on:click="doubled = true" x-bind:class="{ 'is-on': doubled }">"4×"</button>
                </div>
            </div>
            @if items.is_empty() {
                <div class="empty">
                    <b>"Nothing to buy"</b>
                    " Turn on the grocery toggle for a meal to add its ingredients."
                </div>
            } @else {
                <ul>
                    @for item in items {
                        <li>
                            <label class="flex items-start gap-3 py-2.5 border-b border-surface0 cursor-pointer text-text has-checked:text-overlay0 has-checked:line-through">
                                <input type="checkbox" data-key=(item.format(1.0)) x-bind:checked="isChecked($el.dataset.key)" x-on:change="toggle($el.dataset.key)" class="mt-1 size-[18px] accent-lavender shrink-0">
                                " "
                                <span x-show="!doubled">(item.format(1.0))</span>
                                " "
                                <span x-show="doubled" x-cloak>(item.format(2.0))</span>
                            </label>
                        </li>
                    }
                </ul>
                <button type="button" x-show="checked.length" x-cloak x-on:click="clear()" class="self-start text-sm text-subtext0 underline underline-offset-4 hover:text-text">"Uncheck everything"</button>
            }
        </div>
    }
}

pub fn grocery_page<'a>(
    s: &'a Shell,
    items: &'a [GroceryItem],
    meals: usize,
) -> impl Renderable + 'a {
    shell(
        s,
        rsx! {
            (view_ctx(View::Groceries, "", None, String::new()))
            <main class="mx-auto w-full max-w-xl px-4 pt-5 pb-10">(grocery_list(items, meals))</main>
        },
    )
}

/// The grocery list over the page on desktop.
pub fn grocery_drawer(items: &[GroceryItem], meals: usize) -> impl Renderable + '_ {
    rsx! {
        // Closing plays the animation backwards, then removes the drawer.
        <div x-data="{ close() { this.$root.setAttribute('data-closing', ''); setTimeout(() => this.$root.remove(), 160) } }" x-on:keydown.escape.window="close()">
            <button type="button" aria-label="Close grocery list" class="drawer-backdrop fixed inset-0 z-50 bg-crust/60" x-on:click="close()"></button>
            <aside role="dialog" aria-label="Grocery list" class="drawer-panel fixed z-50 inset-y-0 right-0 w-full max-w-[420px] flex flex-col bg-base border-l border-surface1 shadow-2xl">
                <div class="flex justify-end p-2">
                    <button type="button" aria-label="Close" x-on:click="close()" class="icon-btn">(icon("close", 22))</button>
                </div>
                <div class="flex-1 overflow-y-auto px-5 pb-6">(grocery_list(items, meals))</div>
            </aside>
        </div>
    }
}

pub fn typeahead(recipes: &[Recipe]) -> impl Renderable + '_ {
    typeahead_list(recipes)
}

pub fn admin_panel() -> impl Renderable {
    rsx! {
        <div class="px-3 pt-4 pb-8 min-h-[100dvh]">
            <div class="max-w-2xl mx-auto space-y-4">
                <div class="bg-surface0 rounded-xl border border-surface1 p-4" id="admin-panel">
                    <h2 class="text-text font-semibold text-base mb-4">"Add New Recipe"</h2>
                    <form hx-post="/api/recipes/file" hx-target="#add-recipe-form" hx-swap="outerHTML" hx-disabled-elt="find button" hx-validate="true" class="process-form flex flex-col gap-2 mb-4" enctype="multipart/form-data">
                        <input type="file" name="file" accept="image/*,.pdf" required class="text-sm text-subtext0 file:mr-3 file:py-1.5 file:px-3 file:rounded-lg file:border-0 file:text-xs file:font-medium file:bg-surface1 file:text-text hover:file:bg-surface2 file:cursor-pointer cursor-pointer">
                        " "
                        <button type="submit" class="w-full py-2 bg-green text-crust text-sm font-medium rounded-lg hover:opacity-90 active:scale-[0.98] transition-all hover:cursor-pointer disabled:bg-surface1 disabled:text-subtext0 disabled:cursor-wait">
                            <span class="process-idle">"Process Recipe File"</span>
                            " "
                            <span class="process-busy hidden">"Processing..."</span>
                        </button>
                    </form>
                    (add_recipe_form(&Recipe::default()))
                </div>
            </div>
        </div>
    }
}

/// The new-recipe form, filled with what was read from a file.
pub fn add_recipe_form(r: &Recipe) -> impl Renderable + '_ {
    let or_blank = |list: &[String]| {
        if list.is_empty() {
            json!([""])
        } else {
            json!(list)
        }
    };
    let data = format!(
        "{{ ingredients: {}, steps: {} }}",
        or_blank(&r.ingredients),
        or_blank(&r.steps)
    );
    rsx! {
        <div id="add-recipe-form" x-data=(&data)>
            <form class="flex flex-col gap-2" hx-post="/api/recipes/add" hx-target="#admin-panel" hx-swap="outerHTML" hx-validate="true">
                <label class="flex flex-col gap-1">
                    <span class="text-xs font-medium text-subtext0">"Name"</span>
                    " "
                    <input type="text" name="name" placeholder="Recipe name" class="bg-surface1 text-text text-sm rounded-lg px-3 py-2 border border-surface2 focus:border-lavender focus:ring-1 focus:ring-lavender outline-none" value=(&r.name) required>
                </label>
                " "
                <label class="flex flex-col gap-1">
                    <span class="text-xs font-medium text-subtext0">"Time"</span>
                    " "
                    <input type="text" name="time" placeholder="e.g. 30 min" class="bg-surface1 text-text text-sm rounded-lg px-3 py-2 border border-surface2 focus:border-lavender focus:ring-1 focus:ring-lavender outline-none" value=(&r.time) required>
                </label>
                <div class="flex flex-col gap-1">
                    <span class="text-xs font-medium text-subtext0">"Ingredients"</span>
                    <template x-for="(ing, i) in ingredients" x-bind:key="i">
                        <div class="flex gap-1.5">
                            <input type="text" name="ingredient[]" placeholder="Ingredient" x-model="ingredients[i]" class="flex-1 bg-surface1 text-text text-sm rounded-lg px-3 py-2 border border-surface2 focus:border-lavender focus:ring-1 focus:ring-lavender outline-none" required>
                            " "
                            <button type="button" x-on:click="ingredients.splice(i + 1, 0, '')" class="px-3 py-2 rounded-lg bg-green text-crust text-sm font-medium hover:opacity-90 active:scale-[0.98] transition-all hover:cursor-pointer">"+"</button>
                            " "
                            <button type="button" x-on:click=("ingredients.length > 1 && ingredients.splice(i, 1)") class="px-3 py-2 rounded-lg bg-red text-crust text-sm font-medium hover:opacity-90 active:scale-[0.98] transition-all hover:cursor-pointer">"-"</button>
                        </div>
                    </template>
                </div>
                <div class="flex flex-col gap-1">
                    <span class="text-xs font-medium text-subtext0">"Steps"</span>
                    <template x-for="(s, i) in steps" x-bind:key="i">
                        <div class="flex gap-1.5">
                            <textarea name="step[]" rows="3" x-model="steps[i]" class="flex-1 bg-surface1 text-text text-sm rounded-lg px-3 py-2 border border-surface2 focus:border-lavender focus:ring-1 focus:ring-lavender outline-none resize-none" required></textarea>
                            <div class="flex flex-col gap-1.5">
                                <button type="button" x-on:click="steps.splice(i + 1, 0, '')" class="px-3 py-2 rounded-lg bg-green text-crust text-sm font-medium hover:opacity-90 active:scale-[0.98] transition-all hover:cursor-pointer">"+"</button>
                                " "
                                <button type="button" x-on:click=("steps.length > 1 && steps.splice(i, 1)") class="px-3 py-2 rounded-lg bg-red text-crust text-sm font-medium hover:opacity-90 active:scale-[0.98] transition-all hover:cursor-pointer">"-"</button>
                            </div>
                        </div>
                    </template>
                </div>
                <button class="w-full py-2 rounded-lg bg-lavender text-crust text-sm font-medium hover:opacity-90 active:scale-[0.98] transition-all hover:cursor-pointer" type="submit">"Add Recipe"</button>
            </form>
        </div>
    }
}

pub fn admin_page(s: &Shell) -> impl Renderable + '_ {
    shell(s, admin_panel())
}
