//! Port of Go's `views/`, rendering the same bytes as the templ templates.
//!
//! Two habits of templ are reproduced here. Interpolated values are escaped the
//! way Go's `html.EscapeString` does it (quotes become `&#34;` and `&#39;`), so
//! they go through [`text`] and [`attr`]. Constant attribute values are written
//! as they are, so those holding `&` or `>` go through [`lit`].

#![forbid(unsafe_code)]

mod cook;
mod data;
mod pages;
mod recipes;
mod shell;

pub use data::{
    PlanData, RecipesData, Shell, Week, day_long, load_asset_versions, plan_url, recipes_url,
};
pub use pages::{
    add_recipe_form, admin_page, admin_panel, grocery_drawer, grocery_page, index, loading_spinner,
    plan_page, typeahead,
};
pub use recipes::recipes_page;

use hypertext::{Raw, context::AttributeValue};

mod hypertext_elements {
    pub use hypertext::validation::hypertext_elements::*;

    hypertext::define_elements! {
        svg { xmlns viewBox width height }
        path { d fill stroke stroke_width stroke_linecap }
        circle { cx cy r stroke stroke_width fill }
    }
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&#34;"),
            c => out.push(c),
        }
    }
    out
}

/// An interpolated value in element content.
fn text(s: impl AsRef<str>) -> Raw<String> {
    // XSS SAFETY: every markup character is escaped.
    Raw::dangerously_create(escape(s.as_ref()))
}

/// An interpolated value of an attribute.
fn attr(s: impl AsRef<str>) -> Raw<String, AttributeValue> {
    // XSS SAFETY: every markup character is escaped.
    Raw::dangerously_create(escape(s.as_ref()))
}

/// A constant attribute value, written unchanged.
fn lit(s: &'static str) -> Raw<&'static str, AttributeValue> {
    // XSS SAFETY: only constants of this crate, none containing a double quote.
    Raw::dangerously_create(s)
}

/// Class names whose condition holds, space separated.
fn classes(base: &str, optional: &[(&str, bool)]) -> String {
    let mut out = base.to_string();
    for (name, _) in optional.iter().filter(|(_, on)| *on) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(name);
    }
    out
}
