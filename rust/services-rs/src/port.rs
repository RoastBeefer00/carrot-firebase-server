//! The Rust port of `services/`, as compared with the Go original. The code is in
//! the `carrot-text` crate, which the app uses without these bindings.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `ParseQuantity` (`services/quantity.go:30`).
pub fn parse_quantity(s: String) -> Result<f64, String> {
    carrot_text::parse_quantity(s)
}

/// Port of `NormalizeIngredient` (`services/quantity.go:67`).
pub fn normalize_ingredient(s: String) -> Result<String, String> {
    carrot_text::normalize_ingredient(s)
}

/// Port of `FormatDecimal` (`services/quantity.go:91`).
pub fn format_decimal(d: f64) -> Result<String, String> {
    carrot_text::format_decimal(d)
}

/// Port of `FormatFraction` (`services/quantity.go:100`).
pub fn format_fraction(d: f64) -> Result<String, String> {
    carrot_text::format_fraction(d)
}

/// Port of `FormatIngredient` (`services/quantity.go:135`).
pub fn format_ingredient(s: String) -> Result<String, String> {
    carrot_text::format_ingredient(s)
}

/// Port of `ValidDay` (`services/days.go:54`).
pub fn valid_day(day: String) -> Result<bool, String> {
    carrot_text::valid_day(day)
}

/// Port of `CombinedLines` (`services/portprobe.go`).
pub fn combined_lines(lines: Vec<String>, multiplier: f64) -> Result<Vec<String>, String> {
    carrot_text::combined_lines(lines, multiplier)
}

/// Port of `StepParts` (`services/mentions.go:48`).
pub fn step_parts(ingredients: Vec<String>, step: String) -> Result<Option<Vec<Value>>, String> {
    carrot_text::step_parts(ingredients, step)
}

/// Port of `FuzzyRank` (`services/portprobe.go`).
pub fn fuzzy_rank(query: String, lines: Vec<String>) -> Result<Vec<i64>, String> {
    carrot_text::fuzzy_rank(query, lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use carrot_text::shared::{combine, parse_day, rank, split_step};
    use carrot_text::{decimal, fraction, quantity, rewrite_quantity};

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
    fn quantities_read_like_go() {
        assert_eq!(quantity("1 1/2 cups"), 1.5);
        assert_eq!(quantity("1e400 cups"), 0.0);
        assert_eq!(quantity("1_000 g"), 1000.0);
        assert_eq!(quantity("1__0 g"), 0.0);
        assert_eq!(step_parts(Vec::new(), String::new()), Ok(None));
        assert_eq!(quantity("0x1p4 g"), 16.0);
        assert_eq!(rewrite_quantity("1/2 cup flour", decimal), "0.5 cup flour");
        assert_eq!(fraction(-1.5), "-1½");
    }

    #[test]
    fn days_must_exist() {
        assert_eq!(parse_day("2024-02-29"), Some((2024, 2, 29)));
        assert_eq!(parse_day("2026-02-29"), None);
        assert_eq!(parse_day("2026-1-9"), None);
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
