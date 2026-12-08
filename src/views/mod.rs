//! The pages, as hypertext templates.

mod cook;
mod data;
mod pages;
mod recipes;
mod shell;

pub use data::{
    List, PlanData, RecipesData, Shell, View, Week, day_long, load_asset_versions, plan_url,
    recipes_url,
};
pub use pages::{
    add_recipe_form, admin_page, admin_panel, grocery_drawer, grocery_page, index, plan_page,
    typeahead,
};
pub use recipes::recipes_page;

mod hypertext_elements {
    pub use hypertext::validation::hypertext_elements::*;

    hypertext::define_elements! {
        svg { xmlns viewBox width height }
        path { d fill stroke stroke_width stroke_linecap }
        circle { cx cy r stroke stroke_width fill }
    }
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

#[cfg(test)]
mod tests {
    use hypertext::prelude::*;

    use crate::model::state::Recipe;

    #[test]
    fn stored_text_cannot_become_markup() {
        let recipe = Recipe {
            name: "<script>alert(1)</script>".into(),
            id: "\"><img src=x onerror=1>".into(),
            ..Recipe::default()
        };
        let html = super::typeahead(&[recipe]).render().into_inner();
        assert!(
            !html.contains("<script>") && !html.contains("<img"),
            "{html}"
        );
        assert!(html.contains("&lt;script&gt;"), "{html}");
    }
}
