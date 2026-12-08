//! Ingredient text: quantities, the grocery list, ingredient mentions in steps,
//! and search.

mod amount;
mod grocery;
mod ingredient;
mod mentions;
mod number;
mod search;
mod units;
mod words;

pub use grocery::{GroceryItem, combine};
pub use mentions::{StepPart, split_step};
pub use number::{decimal, format_ingredient, fraction, normalize_ingredient, quantity};
pub use search::rank;

#[cfg(test)]
mod tests {
    use super::number::{decimal, fraction, quantity, rewrite_quantity};
    use super::*;

    fn combined(lines: &[&str]) -> Vec<String> {
        combine(lines).iter().map(|i| i.format(1.0)).collect()
    }

    #[test]
    fn combines_and_converts() {
        assert_eq!(combined(&["1 egg", "2 eggs"]), ["3 eggs"]);
        assert_eq!(
            combined(&["8 tbsp sugar", "1/2 cup sugar"]),
            ["1 cup sugar"]
        );
        assert_eq!(
            combined(&["2 (14 oz) cans tomatoes", "1 (28 oz) can tomatoes"]),
            ["2 (14 oz) cans + 1 (28 oz) can tomatoes"]
        );
        assert_eq!(combined(&["Salt and pepper to taste"]), ["pepper", "salt"]);
        assert!(combined(&["For the sauce:", "  "]).is_empty());
        assert_eq!(
            combined(&["1/4 cup + 2 tbsp almonds", "1 cup almonds"]),
            ["1⅜ cups almonds"]
        );
        assert_eq!(
            combined(&["1 tbsp + .5olive oil*"]),
            ["1 tbsp + .5 olive oil"]
        );
        assert_eq!(combined(&["0.5 tsp or more salt"]), ["½ tsp salt"]);
        assert_eq!(
            combined(&["2 chipotle peppers in adobo"]),
            ["2 chipotle peppers in adobo"]
        );
    }

    #[test]
    fn only_plain_numbers_are_quantities() {
        assert_eq!(quantity("1 1/2 cups"), 1.5);
        assert_eq!(quantity(".5 cup"), 0.5);
        for odd in ["1e400", "1_000", "0x1p4", "inf", "nan", "-2", "+2"] {
            assert_eq!(quantity(&format!("{odd} g")), 0.0, "{odd}");
        }
        assert!(split_step(&[], "").is_empty());
        assert_eq!(rewrite_quantity("1/2 cup flour", decimal), "0.5 cup flour");
        assert_eq!(fraction(-1.5), "-1½");
    }

    #[test]
    fn finds_mentions() {
        let ingredients = vec!["1 onion, diced".to_string()];
        let parts = split_step(&ingredients, "Add the Onions.");
        let found: Vec<_> = parts
            .iter()
            .map(|p| (p.text.as_str(), p.ingredient))
            .collect();
        assert_eq!(
            found,
            [("Add the ", None), ("Onions", Some(0)), (".", None)]
        );
    }

    #[test]
    fn ranks_better_matches_first() {
        assert_eq!(rank("tk", ["attack", "The Black Knight"]), [1, 0]);
        assert!(rank("", ["a"]).is_empty());
    }
}
