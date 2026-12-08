//! Reading one ingredient line.

use std::sync::LazyLock;

use regex::Regex;

use super::amount;
use super::number::{bytes, fields, quantity, to_lower};
use super::units::{COUNT, FLUID_OUNCE, Measure, UNITS, Unit, lookup_unit};
use super::words::{AFTER_NAME, DROPPED, SIZES, TRAILING, name_key, singular};

pub(super) fn re(pattern: &str) -> Regex {
    // INFALLIBLE: every pattern is a constant of this file, checked by the tests.
    Regex::new(pattern).expect("valid pattern")
}

const SPACE: &str = r"[\t\n\x0C\r ]";

static FLUID_OZ: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)^(?:fl\.?{SPACE}*oz\.?|fluid{SPACE}+ounces?){SPACE}+"
    ))
});
static WORD_AMOUNT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(pinch|dash) of "));
static NOT_INGREDIENT: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)^\**{SPACE}*(?:$|allergens?(?-u:\b)|directions? for(?-u:\b)|optional(?-u:\b)|not in|one head(?-u:\b)|for full(?-u:\b)|.*:$)"
    ))
});
static ATTACHED_UNIT: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)^([0-9]+(?:\.[0-9]+)?)\.?-?{SPACE}*(g|grams?|kg|ml|oz|ounces?|lbs?|pounds?)(?-u:\b)"
    ))
});
static PARENS: LazyLock<Regex> = LazyLock::new(|| re(r"\([^)]*\)"));
static TRAILER: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i){SPACE}*(?:(?-u:\b)to taste(?-u:\b)|(?-u:\b)for (?:garnish|serving)(?-u:\b)|(?-u:\b)optional(?-u:\b)|(?-u:\b)divided(?-u:\b)|(?-u:\b)as needed(?-u:\b)|(?-u:\b)if needed(?-u:\b)|(?-u:\b)see notes?(?-u:\b).*|(?-u:\b)for frying(?-u:\b)|(?-u:\b)(?:plus|or) more(?-u:\b).*){SPACE}*$"
    ))
});
/// A number typed against the word after it, as in ".5olive oil" or "1ear corn".
static GLUED_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"(^|{SPACE})([0-9]*\.?[0-9]+)([A-Za-z]{{3,}})")));
/// "or more" right after an amount, as in "1/2 tsp or more salt".
static OR_MORE: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"(?i)^or (?:more|so){SPACE}+")));
static LISTED_DESCRIPTOR: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)(?-u:\b)(boneless|skinless|bone-in|skin-on|unsalted|salted|low-sodium|lean),{SPACE}*"
    ))
});

/// One ingredient line split into what's needed.
pub(super) struct Parsed {
    pub(super) amount: f64,
    pub(super) unit: Unit,
    /// Distinguishes package sizes, as in the "14 oz" of "2 (14 oz) cans".
    pub(super) size: String,
    pub(super) name: String,
}

/// Removes what doesn't affect shopping: notes and preparation.
fn clean_name(text: &str) -> String {
    let text = PARENS.replace_all(text, " ");
    let text = LISTED_DESCRIPTOR.replace_all(&text, "${1} ");
    let text = text.split(',').next().unwrap_or_default();
    let text = text.split(" - ").next().unwrap_or_default();
    let text = TRAILER.replace_all(text, "");
    let mut words = fields(&text);
    while words.len() > 1 && DROPPED.contains(to_lower(words[0]).as_str()) {
        words.remove(0);
    }
    while words.len() > 1 && TRAILING.contains(to_lower(words[words.len() - 1]).as_str()) {
        words.pop();
    }
    words.join(" ")
}

/// Takes the amount off the front of a line.
fn take_amount(text: &str) -> (f64, String) {
    if let Some((amount, rest)) = amount::leading(text) {
        return (quantity(amount), rest.to_string());
    }
    let lower = to_lower(text);
    if lower.starts_with("a ") || lower.starts_with("an ") {
        let after = text.find(' ').map_or(0, |i| i + 1);
        return (1.0, text[after..].to_string());
    }
    if let Some(m) = WORD_AMOUNT.captures(text) {
        return (1.0, format!("{} {}", &m[1], &text[m[0].len()..]));
    }
    (0.0, text.to_string())
}

/// Units that convert into each other, so amounts of them can be added.
fn measured(u: Unit) -> bool {
    matches!(u.measure, Measure::Volume | Measure::Weight)
}

/// Takes the further amounts off the front, as in "+ 2 tbsp flour".
fn take_extra_amounts(first: Unit, text: &mut String) -> Vec<(f64, Unit)> {
    let mut extras = Vec::new();
    while measured(first)
        && let Some((amount, word, rest)) = amount::second(text)
        && let Some(u) = lookup_unit(word).filter(|&u| measured(u))
    {
        extras.push((quantity(amount), u));
        *text = rest.to_string();
    }
    extras
}

pub(super) fn parse_ingredient(line: &str) -> Vec<Parsed> {
    let mut spaced = line.to_string();
    for (from, to) in [
        ("⅛", " 1/8"),
        ("¼", " 1/4"),
        ("⅓", " 1/3"),
        ("⅜", " 3/8"),
        ("½", " 1/2"),
        ("⅝", " 5/8"),
        ("⅔", " 2/3"),
        ("¾", " 3/4"),
        ("⅞", " 7/8"),
        ("⁄", "/"),
    ] {
        spaced = spaced.replace(from, to);
    }
    let joined = fields(&spaced).join(" ");
    if NOT_INGREDIENT.is_match(&joined) {
        return Vec::new();
    }
    // A trailing star marks a pantry staple in some recipes.
    let trimmed = joined
        .trim_start_matches(['-', '*', '•', ' '])
        .trim_end_matches(['*', ' ']);
    let spaced_units = ATTACHED_UNIT.replace_all(trimmed, "${1} ${2}");
    let (amount, mut text) = take_amount(&GLUED_NUMBER.replace_all(&spaced_units, "${1}${2} ${3}"));
    let mut p = Parsed {
        amount,
        unit: COUNT,
        size: String::new(),
        name: String::new(),
    };

    if let Some((first, rest)) = text.split_once(' ')
        && SIZES.contains(to_lower(first).as_str())
        && lookup_unit(rest.split(' ').next().unwrap_or_default()).is_some()
    {
        text = rest.to_string();
    }

    let spaced = format!("{text} ");
    if let Some(found) = amount::package_size(&spaced)
        && let Some(&u) = UNITS.get(to_lower(found.package.trim_end_matches('.')).as_str())
        && u.measure == Measure::Packaged
    {
        let size = UNITS
            .get(to_lower(found.unit).as_str())
            .map_or("", |s| s.singular);
        p.size = format!("{} {size}", found.number);
        p.unit = u;
        text = found.rest.trim().to_string();
    }
    let fluid = FLUID_OZ.find(&text).map_or(0, |m| m.end());
    if fluid > 0 && fluid < text.len() {
        p.unit = FLUID_OUNCE;
        text = text[fluid..].to_string();
    } else if p.size.is_empty()
        && let Some((first, rest)) = text.split_once(' ')
        && let Some(u) = lookup_unit(first)
    {
        p.unit = u;
        text = rest.to_string();
    }
    if p.unit.measure != Measure::Counted
        && text.len() >= 3
        && text.as_bytes()[..3].eq_ignore_ascii_case(b"of ")
    {
        text = text[3..].to_string();
    }

    text = OR_MORE.replace(&text, "").into_owned();
    // "1/4 cup + 2 tbsp flour" is two amounts of one thing, which add up.
    let extras = take_extra_amounts(p.unit, &mut text);

    let mut name = clean_name(&text);
    if p.size.is_empty() && p.unit.measure == Measure::Counted {
        // "2 garlic cloves" means "2 cloves garlic". Other cloves are a spice.
        if name_key(&name) == "garlic clove" {
            name = bytes(&name, 0, "garlic".len().min(name.len()));
            p.unit = UNITS["clove"];
        } else if let Some(i) = name.rfind(' ').filter(|&i| i > 0) {
            let last = singular(&to_lower(&name[i + 1..]));
            if AFTER_NAME.contains(last.as_str()) {
                p.unit = UNITS[last.as_str()];
                name.truncate(i);
            }
        }
    }
    if name.is_empty() {
        name = line.trim().to_string();
    }
    p.name = name;

    // The one common pairing written as a single ingredient.
    if p.amount == 0.0
        && matches!(
            name_key(&p.name).as_str(),
            "salt and pepper" | "salt & pepper"
        )
    {
        return ["salt", "pepper"]
            .map(|name| Parsed {
                amount: 0.0,
                unit: p.unit,
                size: String::new(),
                name: name.to_string(),
            })
            .into();
    }
    let extras: Vec<Parsed> = extras
        .into_iter()
        .map(|(amount, unit)| Parsed {
            amount,
            unit,
            size: String::new(),
            name: p.name.clone(),
        })
        .collect();
    std::iter::once(p).chain(extras).collect()
}
