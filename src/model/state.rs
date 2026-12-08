//! Port of `services/services.go`.

use std::collections::HashSet;

use crate::model::days::Day;

pub const ADMINS: [&str; 2] = ["roastbeefer000@gmail.com", "rjudes123@gmail.com"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct User {
    pub email: String,
    pub uid: String,
    pub display_name: String,
}

impl User {
    pub fn is_admin(&self) -> bool {
        ADMINS.contains(&self.email.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recipe {
    pub name: String,
    pub time: String,
    pub ingredients: Vec<String>,
    pub steps: Vec<String>,
    pub id: String,
    /// Not stored.
    pub favorite: bool,
    /// Leaves the recipe out of the grocery list.
    pub skip_groceries: bool,
    pub day: Day,
    /// Not stored: whether a favorite is in this week's plan.
    pub in_week: bool,
}

/// A user's saved document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub user: User,
    pub recipes: Vec<Recipe>,
    /// `None` is stored as null, as Go stores a slice it never filled.
    pub favorites: Option<Vec<String>>,
}

impl State {
    fn position(&self, id: &str) -> Option<usize> {
        self.recipes.iter().position(|r| r.id == id)
    }

    fn recipe_mut(&mut self, id: &str) -> Option<&mut Recipe> {
        self.recipes.iter_mut().find(|r| r.id == id)
    }

    pub fn add_favorite(&mut self, id: &str) {
        if !self.is_favorite(id) {
            self.favorites.get_or_insert_default().push(id.to_string());
        }
        if let Some(r) = self.recipe_mut(id) {
            r.favorite = true;
        }
    }

    pub fn delete_favorite(&mut self, id: &str) {
        if let Some(favorites) = &mut self.favorites
            && let Some(i) = favorites.iter().position(|f| f == id)
        {
            favorites.remove(i);
        }
        if let Some(r) = self.recipe_mut(id) {
            r.favorite = false;
        }
    }

    /// Sets each listed recipe's `favorite`, which isn't stored.
    pub fn mark_favorites(&mut self) {
        for i in 0..self.recipes.len() {
            self.recipes[i].favorite = self.is_favorite(&self.recipes[i].id);
        }
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.favorites.iter().flatten().any(|f| f == id)
    }

    /// Lists the recipes that aren't listed yet, without a day.
    pub fn add_recipes(&mut self, recipes: impl IntoIterator<Item = Recipe>) {
        let mut listed: HashSet<String> = self.recipes.iter().map(|r| r.id.clone()).collect();
        for mut r in recipes {
            if listed.insert(r.id.clone()) {
                r.day = Day::Unplanned;
                self.recipes.push(r);
            }
        }
    }

    pub fn find_recipe(&self, id: &str) -> Option<&Recipe> {
        self.recipes.iter().find(|r| r.id == id)
    }

    pub fn has_recipe(&self, id: &str) -> bool {
        self.find_recipe(id).is_some()
    }

    /// Plans a listed recipe for a date, or unplans it when `day` is empty.
    pub fn set_day(&mut self, id: &str, day: Day) -> Option<Recipe> {
        let r = self.recipe_mut(id)?;
        r.day = day;
        Some(r.clone())
    }

    /// Trades the days of two listed recipes.
    pub fn swap_days(&mut self, a: &str, b: &str) -> Option<(Recipe, Recipe)> {
        let (a, b) = (self.position(a)?, self.position(b)?);
        if a == b {
            return None;
        }
        let day = std::mem::take(&mut self.recipes[a].day);
        self.recipes[a].day = std::mem::replace(&mut self.recipes[b].day, day);
        Some((self.recipes[a].clone(), self.recipes[b].clone()))
    }

    /// The given recipes that aren't already listed, without repeats.
    pub fn unlisted(&self, recipes: impl IntoIterator<Item = Recipe>) -> Vec<Recipe> {
        let mut seen = HashSet::new();
        recipes
            .into_iter()
            .filter(|r| !self.has_recipe(&r.id) && seen.insert(r.id.clone()))
            .collect()
    }

    /// Removes repeated recipes, keeping the first of each.
    pub fn dedupe_recipes(&mut self) {
        self.recipes = Self::default().unlisted(std::mem::take(&mut self.recipes));
    }

    pub fn include_in_groceries(&mut self, id: &str) {
        if let Some(r) = self.recipe_mut(id) {
            r.skip_groceries = false;
        }
    }

    pub fn toggle_groceries(&mut self, id: &str) -> Option<Recipe> {
        let r = self.recipe_mut(id)?;
        r.skip_groceries = !r.skip_groceries;
        Some(r.clone())
    }

    pub fn delete_recipe(&mut self, id: &str) {
        if let Some(i) = self.position(id) {
            self.recipes.remove(i);
        }
    }

    /// Swaps a listed recipe for another, which takes over its day.
    pub fn replace_recipe(&mut self, id: &str, mut new: Recipe) {
        if let Some(r) = self.recipe_mut(id) {
            new.day = std::mem::take(&mut r.day);
            *r = new;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(id: &str) -> Recipe {
        Recipe {
            id: id.into(),
            ..Recipe::default()
        }
    }

    fn state(ids: &[&str]) -> State {
        State {
            recipes: ids.iter().map(|id| recipe(id)).collect(),
            ..State::default()
        }
    }

    fn ids(recipes: &[Recipe]) -> Vec<&str> {
        recipes.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn groceries_toggle_and_include() {
        let mut s = state(&["a", "b"]);
        assert!(s.toggle_groceries("b").is_some_and(|r| r.skip_groceries));
        assert!(!s.recipes[0].skip_groceries);
        s.include_in_groceries("b");
        assert!(!s.recipes[1].skip_groceries);
        assert!(s.toggle_groceries("missing").is_none());
    }

    #[test]
    fn unlisted_and_dedupe_keep_the_first() {
        let s = state(&["a"]);
        assert_eq!(
            ids(&s.unlisted(["a", "b", "b", "c"].map(recipe))),
            ["b", "c"]
        );
        let mut s = state(&["a", "b", "a"]);
        s.recipes[0].skip_groceries = true;
        s.dedupe_recipes();
        assert_eq!(ids(&s.recipes), ["a", "b"]);
        assert!(s.recipes[0].skip_groceries);
    }

    #[test]
    fn replacing_keeps_the_day_and_adding_clears_it() {
        let planned = |id: &str, day: &str| Recipe {
            day: Day::stored(day),
            ..recipe(id)
        };
        let mut s = State::default();
        s.add_recipes([planned("a", "2026-11-14")]);
        assert!(s.recipes[0].day.is_unplanned());
        s.set_day("a", Day::stored("2026-11-11"));
        s.replace_recipe("a", planned("b", "2026-11-13"));
        assert_eq!(
            (
                s.recipes[0].id.as_str(),
                s.recipes[0].day.to_stored().as_str()
            ),
            ("b", "2026-11-11")
        );
    }

    #[test]
    fn swapping_and_favorites() {
        let mut s = state(&["a", "b"]);
        s.set_day("a", Day::stored("2026-11-11"));
        assert!(s.swap_days("a", "a").is_none());
        let (a, b) = s.swap_days("a", "b").expect("both listed");
        assert_eq!((a.day, b.day), (Day::Unplanned, Day::stored("2026-11-11")));

        assert_eq!(s.favorites, None);
        s.add_favorite("a");
        s.add_favorite("a");
        assert_eq!(s.favorites, Some(vec!["a".to_string()]));
        s.delete_favorite("a");
        assert_eq!(s.favorites, Some(Vec::new()));
        assert!(!s.recipes[0].favorite);
    }
}
