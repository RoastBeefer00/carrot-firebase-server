//! The Rust port of `services/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.
//!
//! Go's regexp treats `\d`, `\s` and `\b` as ASCII, so the patterns here spell
//! those out; its `(?i)` folds Unicode, as the `regex` crate does.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, PoisonError};

use regex::Regex;
use serde_json::{Value, json};

// ---- Go library behavior -------------------------------------------------

/// `unicode.ToLower`: one rune in, one rune out.
fn lower_char(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// `strings.ToLower`, which has no final-sigma rule.
fn to_lower(s: &str) -> String {
    s.chars().map(lower_char).collect()
}

/// A byte slice of a string, as Go cuts it.
fn bytes(s: &str, from: usize, to: usize) -> String {
    String::from_utf8_lossy(&s.as_bytes()[from..to]).into_owned()
}

fn fields(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}

/// `strconv.FormatFloat(v, 'f', precision, 64)`; no precision means shortest.
fn format_float(v: f64, precision: Option<usize>) -> String {
    if v.is_infinite() {
        return if v > 0.0 { "+Inf" } else { "-Inf" }.to_string();
    }
    match precision {
        Some(p) => format!("{v:.p$}"),
        None => v.to_string(),
    }
}

/// A hexadecimal float such as `0x1.8p1`, which `strconv.ParseFloat` accepts.
fn parse_hex_float(s: &str) -> Option<f64> {
    let (sign, s) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    let s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
    let (mantissa, exponent) = s.split_once(['p', 'P'])?;
    let exponent: i32 = exponent.parse().ok()?;
    let (whole, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if whole.is_empty() && frac.is_empty() {
        return None;
    }
    let mut value = 0.0;
    for c in whole.chars() {
        value = value * 16.0 + f64::from(c.to_digit(16)?);
    }
    let mut scale = 1.0;
    for c in frac.chars() {
        scale /= 16.0;
        value += f64::from(c.to_digit(16)?) * scale;
    }
    let value = sign * value * 2f64.powi(exponent);
    value.is_finite().then_some(value)
}

/// Go accepts `_` between two digits, as in `1_000`, or after a base prefix.
fn underscores_ok(s: &str) -> bool {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let prefixed = ["0x", "0X"].iter().any(|p| s.starts_with(p));
    let digits = if prefixed { &s[2..] } else { s };
    // Whether the previous character was a digit (or the prefix), or a `_`.
    let (mut digit, mut underscore) = (prefixed, false);
    for c in digits.chars() {
        let is_digit = c.is_ascii_digit() || (prefixed && c.is_ascii_hexdigit());
        if (c == '_' && !digit) || (c != '_' && !is_digit && underscore) {
            return false;
        }
        (digit, underscore) = (is_digit, c == '_');
    }
    !underscore
}

/// `strconv.ParseFloat(s, 64)`, with `None` for any error.
fn parse_float(s: &str) -> Option<f64> {
    if s.contains('_') && !underscores_ok(s) {
        return None;
    }
    let s = &s.replace('_', "");
    let unsigned = s.strip_prefix(['+', '-']).unwrap_or(s);
    if unsigned.starts_with("0x") || unsigned.starts_with("0X") {
        return parse_hex_float(s);
    }
    let word = unsigned.to_ascii_lowercase();
    if word == "nan" {
        return (unsigned.len() == s.len()).then_some(f64::NAN);
    }
    let v: f64 = s.parse().ok()?;
    // Out of range is an error in Go, unless infinity was asked for.
    if v.is_infinite() && word != "inf" && word != "infinity" {
        return None;
    }
    Some(v)
}

// ---- quantities ----------------------------------------------------------

const FRACTIONS: [(f64, &str); 9] = [
    (0.125, "⅛"),
    (0.25, "¼"),
    (1.0 / 3.0, "⅓"),
    (0.375, "⅜"),
    (0.5, "½"),
    (0.625, "⅝"),
    (2.0 / 3.0, "⅔"),
    (0.75, "¾"),
    (0.875, "⅞"),
];
const FRACTION_TOLERANCE: f64 = 0.02;

fn numeric_token(p: &str) -> Option<f64> {
    if let Some((n, d)) = p.split_once('/') {
        let (n, d) = (parse_float(n)?, parse_float(d)?);
        return (d != 0.0).then(|| n / d);
    }
    parse_float(p)
}

/// The sum of the leading numbers, how many words they took, and the words.
fn leading_quantity(s: &str) -> (f64, usize, Vec<&str>) {
    let parts = fields(s);
    let mut total = 0.0;
    let mut consumed = 0;
    for p in &parts {
        let Some(v) = numeric_token(p) else { break };
        total += v;
        consumed += 1;
    }
    (total, consumed, parts)
}

fn quantity(s: &str) -> f64 {
    let (total, consumed, _) = leading_quantity(s);
    if consumed == 0 { 0.0 } else { total }
}

fn decimal(d: f64) -> String {
    format_float(d, (d == d.trunc()).then_some(0))
}

fn fraction(d: f64) -> String {
    if d == 0.0 {
        return "0".to_string();
    }
    let sign = if d < 0.0 { "-" } else { "" };
    let d = if d < 0.0 { -d } else { d };
    let whole = d.floor();
    let frac = d - whole;
    let glyph = FRACTIONS
        .iter()
        .find(|(value, _)| (frac - value).abs() < FRACTION_TOLERANCE)
        .map(|(_, glyph)| *glyph);
    match (whole == 0.0, glyph) {
        (true, None) => format!("{sign}{}", decimal(d)),
        (true, Some(g)) => format!("{sign}{g}"),
        (false, None) => format!("{sign}{}", decimal(whole)),
        (false, Some(g)) => format!("{sign}{}{g}", decimal(whole)),
    }
}

/// Replaces a leading quantity with `show` of it.
fn rewrite_quantity(s: &str, show: fn(f64) -> String) -> String {
    let (total, consumed, parts) = leading_quantity(s);
    if consumed == 0 {
        return s.to_string();
    }
    let rest = parts[consumed..].join(" ");
    if rest.is_empty() {
        show(total)
    } else {
        format!("{} {rest}", show(total))
    }
}

/// Port of `ParseQuantity` (`services/quantity.go:30`).
pub fn parse_quantity(s: String) -> Result<f64, String> {
    Ok(quantity(&s))
}

/// Port of `NormalizeIngredient` (`services/quantity.go:67`).
pub fn normalize_ingredient(s: String) -> Result<String, String> {
    Ok(rewrite_quantity(&s, decimal))
}

/// Port of `FormatDecimal` (`services/quantity.go:91`).
pub fn format_decimal(d: f64) -> Result<String, String> {
    Ok(decimal(d))
}

/// Port of `FormatFraction` (`services/quantity.go:100`).
pub fn format_fraction(d: f64) -> Result<String, String> {
    Ok(fraction(d))
}

/// Port of `FormatIngredient` (`services/quantity.go:135`).
pub fn format_ingredient(s: String) -> Result<String, String> {
    Ok(rewrite_quantity(&s, fraction))
}

// ---- dates ---------------------------------------------------------------

/// A stored day, `2006-01-02`, as year, month and day of the month.
fn parse_day(day: &str) -> Option<(i32, u32, u32)> {
    let b = day.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<u32> {
        let digits = &b[from..to];
        digits
            .iter()
            .all(u8::is_ascii_digit)
            .then(|| digits.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0')))
    };
    let year = number(0, 4)?;
    let month = number(5, 7)?;
    let dom = number(8, 10)?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (1..=days)
        .contains(&dom)
        .then_some((i32::try_from(year).ok()?, month, dom))
}

/// Port of `ValidDay` (`services/days.go:54`).
pub fn valid_day(day: String) -> Result<bool, String> {
    Ok(day.is_empty() || parse_day(&day).is_some())
}

// ---- units ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Measure {
    Weight,
    Volume,
    Packaged,
    Counted,
}

#[derive(Clone, Copy)]
struct Unit {
    singular: &'static str,
    plural: &'static str,
    measure: Measure,
    /// Size in milliliters or grams, for volume and weight.
    base: f64,
    metric: bool,
}

const TEASPOON_ML: f64 = 4.92892159375;
const OUNCE_G: f64 = 28.349523125;

const fn unit(
    singular: &'static str,
    plural: &'static str,
    measure: Measure,
    base: f64,
    metric: bool,
) -> Unit {
    Unit {
        singular,
        plural,
        measure,
        base,
        metric,
    }
}

const TEASPOON: Unit = unit("tsp", "tsp", Measure::Volume, TEASPOON_ML, false);
const TABLESPOON: Unit = unit("tbsp", "tbsp", Measure::Volume, 3.0 * TEASPOON_ML, false);
const CUP: Unit = unit("cup", "cups", Measure::Volume, 48.0 * TEASPOON_ML, false);
const FLUID_OUNCE: Unit = unit("fl oz", "fl oz", Measure::Volume, 6.0 * TEASPOON_ML, false);
const PINT: Unit = unit("pint", "pints", Measure::Volume, 96.0 * TEASPOON_ML, false);
const QUART: Unit = unit(
    "quart",
    "quarts",
    Measure::Volume,
    192.0 * TEASPOON_ML,
    false,
);
const MILLILITER: Unit = unit("ml", "ml", Measure::Volume, 1.0, true);
const LITER: Unit = unit("l", "l", Measure::Volume, 1000.0, true);
const OUNCE: Unit = unit("oz", "oz", Measure::Weight, OUNCE_G, false);
const POUND: Unit = unit("lb", "lb", Measure::Weight, 16.0 * OUNCE_G, false);
const GRAM: Unit = unit("g", "g", Measure::Weight, 1.0, true);
const KILOGRAM: Unit = unit("kg", "kg", Measure::Weight, 1000.0, true);
const COUNT: Unit = unit("", "", Measure::Counted, 0.0, false);

static UNITS: LazyLock<HashMap<&str, Unit>> = LazyLock::new(|| {
    let mut units = HashMap::new();
    for (names, u) in [
        ("tsp tsps teaspoon teaspoons", TEASPOON),
        ("tbsp tbsps tablespoon tablespoons", TABLESPOON),
        ("cup cups", CUP),
        (
            "ml milliliter milliliters millilitre millilitres",
            MILLILITER,
        ),
        ("l liter liters litre litres", LITER),
        ("pint pints", PINT),
        ("quart quarts", QUART),
        ("oz ozs ounce ounces", OUNCE),
        ("lb lbs pound pounds", POUND),
        ("g gram grams", GRAM),
        ("kg kilogram kilograms", KILOGRAM),
    ] {
        units.extend(names.split(' ').map(|name| (name, u)));
    }
    for (one, many) in [
        ("can", "cans"),
        ("jar", "jars"),
        ("package", "packages"),
        ("packet", "packets"),
        ("bottle", "bottles"),
        ("box", "boxes"),
        ("bag", "bags"),
        ("clove", "cloves"),
        ("head", "heads"),
        ("bunch", "bunches"),
        ("sprig", "sprigs"),
        ("stalk", "stalks"),
        ("stick", "sticks"),
        ("slice", "slices"),
        ("pinch", "pinches"),
        ("dash", "dashes"),
        ("piece", "pieces"),
        ("ear", "ears"),
        ("block", "blocks"),
        ("container", "containers"),
    ] {
        let u = unit(one, many, Measure::Packaged, 0.0, false);
        units.insert(one, u);
        units.insert(many, u);
    }
    for alias in ["pkg", "pack", "packs"] {
        let package = units["package"];
        units.insert(alias, package);
    }
    units
});

fn lookup_unit(token: &str) -> Option<Unit> {
    let token = token.trim_end_matches('.');
    // Recipes use case to tell these apart.
    match token {
        "T" => Some(TABLESPOON),
        "t" => Some(TEASPOON),
        _ => UNITS.get(to_lower(token).as_str()).copied(),
    }
}

// ---- words ---------------------------------------------------------------

fn words(list: &'static str) -> HashSet<&'static str> {
    list.split_whitespace().collect()
}

static DROPPED: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words(
        "large medium small extra-large ripe fresh freshly chopped minced finely roughly \
         coarsely thinly grated shredded crumbled melted softened peeled organic",
    )
});
static TRAILING: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words(
        "minced diced chopped sliced drained rinsed peeled juiced zested grated crushed \
         cubed halved quartered trimmed thinly finely roughly and &",
    )
});
static SIZES: LazyLock<HashSet<&str>> = LazyLock::new(|| words("small medium large extra-large"));
/// Units also written after the name, as in "2 celery stalks".
static AFTER_NAME: LazyLock<HashSet<&str>> = LazyLock::new(|| words("stalk head sprig"));

static SAME_THING: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    HashMap::from([
        ("all-purpose flour", "flour"),
        ("all purpose flour", "flour"),
        ("kosher salt", "salt"),
        ("sea salt", "salt"),
        ("table salt", "salt"),
        ("black pepper", "pepper"),
        ("ground black pepper", "pepper"),
        ("ground pepper", "pepper"),
        ("extra virgin olive oil", "olive oil"),
        ("jalapeno pepper", "jalapeno"),
        ("evoo", "olive oil"),
        ("scallion", "green onion"),
        ("spring onion", "green onion"),
        ("chili garlic sauce", "chile garlic sauce"),
        ("veggie broth", "vegetable broth"),
        ("cilantro leaf", "cilantro"),
        ("parsley leaf", "parsley"),
        ("salt and black pepper", "salt and pepper"),
        ("granulated sugar", "sugar"),
        ("white sugar", "sugar"),
        ("powdered sugar", "confectioners sugar"),
        ("confectioners' sugar", "confectioners sugar"),
    ])
});

fn singular(w: &str) -> String {
    let lower = to_lower(w);
    match lower.as_str() {
        "leaves" => return "leaf".into(),
        "loaves" => return "loaf".into(),
        "cookies" => return "cookie".into(),
        "pies" => return "pie".into(),
        "brownies" => return "brownie".into(),
        _ => {}
    }
    let ends = |suffixes: &[&str]| suffixes.iter().any(|s| lower.ends_with(s));
    let cut = |n: usize| bytes(w, 0, w.len().saturating_sub(n));
    if ends(&["ies"]) && lower.len() > 4 {
        cut(3) + "y"
    } else if ends(&["oes", "ches", "shes", "xes"]) {
        cut(2)
    } else if ends(&["ss", "us", "is"]) {
        w.to_string()
    } else if ends(&["s"]) && lower.len() > 2 {
        cut(1)
    } else {
        w.to_string()
    }
}

fn pluralize(w: &str) -> String {
    let lower = to_lower(w);
    match lower.as_str() {
        "leaf" => return "leaves".into(),
        "loaf" => return "loaves".into(),
        "potato" => return "potatoes".into(),
        "tomato" => return "tomatoes".into(),
        "mango" => return "mangoes".into(),
        _ => {}
    }
    let b = lower.as_bytes();
    if lower.ends_with('y') && b.len() > 1 && !b"aeiou".contains(&b[b.len() - 2]) {
        bytes(w, 0, w.len().saturating_sub(1)) + "ies"
    } else if ["ch", "sh", "x", "s"].iter().any(|s| lower.ends_with(s)) {
        format!("{w}es")
    } else {
        format!("{w}s")
    }
}

fn with_last_word(name: &str, f: fn(&str) -> String) -> String {
    let at = name.rfind(' ').map_or(0, |i| i + 1);
    format!("{}{}", &name[..at], f(&name[at..]))
}

/// The name as compared, before `SAME_THING` is applied.
fn folded(name: &str) -> String {
    let mut s = to_lower(name);
    for (from, to) in [
        ("ñ", "n"),
        ("é", "e"),
        ("®", ""),
        ("™", ""),
        ("-", " "),
        ("’", "'"),
    ] {
        s = s.replace(from, to);
    }
    with_last_word(&s, singular)
}

/// What two names must share to count as the same ingredient.
fn name_key(name: &str) -> String {
    let key = folded(name);
    SAME_THING.get(key.as_str()).map_or(key, |s| s.to_string())
}

// ---- parsing a line ------------------------------------------------------

fn re(pattern: &str) -> Regex {
    // INFALLIBLE: every pattern is a constant of this file, checked by the tests.
    Regex::new(pattern).expect("valid pattern")
}

const NUMBER: &str = r"(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:/[0-9]+)?";
const SPACE: &str = r"[\t\n\x0C\r ]";

static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    let part = format!(r"(?:{SPACE}+(?:[0-9]+/[0-9]+|\.[0-9]+))?");
    re(&format!(
        r"^({NUMBER}{part})(?:{SPACE}*(?:-|–|—|to){SPACE}*({NUMBER}{part}))?(?:{SPACE}+|$)"
    ))
});
static PACKAGE_SIZE: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"^\(?({NUMBER})[\t\n\x0C\r -]*(oz|ounces?|lbs?|pounds?|g|grams?|ml|l)\.?(?:{SPACE}*/[^)]*)?\)?{SPACE}+([^\t\n\x0C\r ]+){SPACE}"
    ))
});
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
static LISTED_DESCRIPTOR: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)(?-u:\b)(boneless|skinless|bone-in|skin-on|unsalted|salted|low-sodium|lean),{SPACE}*"
    ))
});

/// One ingredient line split into what's needed.
struct Parsed {
    amount: f64,
    unit: Unit,
    /// Distinguishes package sizes, as in the "14 oz" of "2 (14 oz) cans".
    size: String,
    name: String,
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
    if let Some(m) = AMOUNT.captures(text) {
        // A range takes its upper end, so there's enough either way.
        let amount = m.get(2).or_else(|| m.get(1)).map_or("", |g| g.as_str());
        return (quantity(amount), text[m[0].len()..].to_string());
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

fn parse_ingredient(line: &str) -> Vec<Parsed> {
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
    let (amount, mut text) = take_amount(&ATTACHED_UNIT.replace_all(trimmed, "${1} ${2}"));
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
    if let Some(m) = PACKAGE_SIZE.captures(&spaced)
        && let Some(&u) = UNITS.get(to_lower(m[3].trim_end_matches('.')).as_str())
        && u.measure == Measure::Packaged
    {
        let size = UNITS
            .get(to_lower(&m[2]).as_str())
            .map_or("", |s| s.singular);
        p.size = format!("{} {size}", &m[1]);
        p.unit = u;
        text = spaced[m[0].len()..].trim().to_string();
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
    vec![p]
}

// ---- the grocery list ----------------------------------------------------

struct Amount {
    measure: Measure,
    /// The unit's name for amounts that only add within one unit, else empty.
    key_unit: &'static str,
    size: String,
    /// In the base unit for volume and weight, otherwise a plain count.
    total: f64,
    unit: Unit,
    imperial: bool,
}

/// One line of the grocery list.
pub struct GroceryItem {
    name: String,
    /// The name came from `SAME_THING`, so spellings can't replace it.
    shared: bool,
    amounts: Vec<Amount>,
}

impl GroceryItem {
    fn add(&mut self, p: &Parsed) {
        // Go's `amount <= 0` lets NaN through.
        if p.amount <= 0.0 {
            return;
        }
        let convertible = matches!(p.unit.measure, Measure::Volume | Measure::Weight);
        let key_unit = if convertible { "" } else { p.unit.singular };
        let total = if convertible {
            p.amount * p.unit.base
        } else {
            p.amount
        };
        let same = self
            .amounts
            .iter_mut()
            .find(|a| a.measure == p.unit.measure && a.key_unit == key_unit && a.size == p.size);
        if let Some(a) = same {
            a.total += total;
            a.imperial = a.imperial || !p.unit.metric;
            return;
        }
        self.amounts.push(Amount {
            measure: p.unit.measure,
            key_unit,
            size: p.size.clone(),
            total,
            unit: p.unit,
            imperial: !p.unit.metric,
        });
        self.amounts
            .sort_by(|a, b| a.measure.cmp(&b.measure).then_with(|| a.size.cmp(&b.size)));
    }

    /// The line for a recipe multiplier, such as "1 cup + 2 tbsp butter".
    pub fn format(&self, multiplier: f64) -> String {
        let mut name = self.name.clone();
        let mut parts = Vec::new();
        for a in &self.amounts {
            let total = a.total * multiplier;
            match a.measure {
                Measure::Volume => parts.push(format_volume(total, a.imperial)),
                Measure::Weight => parts.push(format_weight(total, a.imperial)),
                Measure::Packaged => {
                    let mut label = if total > 1.0 {
                        a.unit.plural
                    } else {
                        a.unit.singular
                    }
                    .to_string();
                    if !a.size.is_empty() {
                        label = format!("({}) {label}", a.size);
                    }
                    parts.push(format!("{} {label}", format_amount(total)));
                }
                Measure::Counted => {
                    parts.push(format_amount(total));
                    // Only a bare count reads as a number of these: "3 eggs".
                    if self.amounts.len() == 1 {
                        name = with_last_word(&self.name, singular);
                        if total > 1.0 {
                            name = with_last_word(&name, pluralize);
                        }
                    }
                }
            }
        }
        if parts.is_empty() {
            name
        } else {
            format!("{} {name}", parts.join(" + "))
        }
    }
}

/// Renders a number, rounding up so there's never too little on the list.
fn format_amount(v: f64) -> String {
    let frac = v - v.floor();
    if (frac - 1.0 / 3.0).abs() < 0.01 || (frac - 2.0 / 3.0).abs() < 0.01 {
        return fraction(v);
    }
    // Conversions leave tiny remainders that shouldn't count as needing more.
    let nearest = (v * 8.0).round() / 8.0;
    if (v - nearest).abs() < 0.005 {
        return fraction(nearest);
    }
    fraction((v * 8.0).ceil() / 8.0)
}

/// Keeps decimals like 8.8 oz, because they match the package to look for.
fn format_ounces(oz: f64) -> String {
    let nearest = (oz * 8.0).round() / 8.0;
    if (oz - nearest).abs() < 0.005 {
        return fraction(nearest) + " oz";
    }
    format_float((oz * 10.0 - 1e-6).ceil() / 10.0, Some(1)) + " oz"
}

/// Whether `v` is a whole multiple of `step`, within measuring error.
fn neat(v: f64, step: f64) -> bool {
    let n = v / step;
    (n - n.round()).abs() < 0.01
}

fn format_volume(ml: f64, imperial: bool) -> String {
    if !imperial {
        return if ml >= LITER.base {
            format_amount(ml / LITER.base) + " l"
        } else {
            format_float((ml - 1e-6).ceil(), Some(0)) + " ml"
        };
    }
    let whole_tbsp = || format_amount((ml / TABLESPOON.base - 1e-6).ceil()) + " tbsp";
    let cups = ml / CUP.base;
    if cups >= 1.0 {
        let one = neat(cups, 1.0) && cups.round() == 1.0;
        let label = if one { CUP.singular } else { CUP.plural };
        return format!("{} {label}", format_amount(cups));
    }
    if cups >= 0.25 - 1e-3 {
        if neat(cups, 0.25) || neat(cups, 1.0 / 3.0) {
            return format!("{} {}", format_amount(cups), CUP.singular);
        }
        // Too much to count in teaspoons.
        return whole_tbsp();
    }
    let tbsp = ml / TABLESPOON.base;
    if tbsp >= 1.0 - 1e-3 && neat(tbsp, 0.5) {
        return format_amount(tbsp) + " tbsp";
    }
    let tsp = ml / TEASPOON.base;
    if tsp > 9.0 {
        whole_tbsp()
    } else {
        format_amount(tsp) + " tsp"
    }
}

fn format_weight(grams: f64, imperial: bool) -> String {
    if !imperial {
        return if grams >= KILOGRAM.base {
            format_amount(grams / KILOGRAM.base) + " kg"
        } else {
            format_float((grams - 1e-6).ceil(), Some(0)) + " g"
        };
    }
    let pounds = grams / POUND.base;
    if pounds >= 1.0 - 1e-3 {
        return format_amount(pounds) + " lb";
    }
    format_ounces(grams / OUNCE.base)
}

/// Plural reads best with amounts, and lowercase reads best mid-line.
fn prefer_name(candidate: &str, current: &str) -> bool {
    if candidate.len() != current.len() {
        return candidate.len() > current.len();
    }
    candidate == to_lower(candidate) && current != candidate
}

/// Turns ingredient lines from any number of recipes into a sorted grocery list.
fn combine<S: AsRef<str>>(lines: &[S]) -> Vec<GroceryItem> {
    let mut items: std::collections::BTreeMap<String, GroceryItem> = Default::default();
    for line in lines.iter().map(AsRef::as_ref) {
        if line.trim().is_empty() {
            continue;
        }
        for p in parse_ingredient(line) {
            let key = name_key(&p.name);
            let item = items.entry(key.clone()).or_insert_with(|| GroceryItem {
                name: p.name.clone(),
                shared: false,
                amounts: Vec::new(),
            });
            if SAME_THING.contains_key(folded(&p.name).as_str()) {
                item.name = key;
                item.shared = true;
            } else if !item.shared && prefer_name(&p.name, &item.name) {
                item.name = p.name.clone();
            }
            item.add(&p);
        }
    }
    items.into_values().collect()
}

/// Port of `CombinedLines` (`services/portprobe.go`).
pub fn combined_lines(lines: Vec<String>, multiplier: f64) -> Result<Vec<String>, String> {
    Ok(combine(&lines)
        .iter()
        .map(|item| item.format(multiplier))
        .collect())
}

// ---- ingredient mentions in a step ---------------------------------------

/// A piece of a step: plain text, or a mention of an ingredient.
#[derive(Debug, PartialEq, Eq)]
pub struct StepPart {
    pub text: String,
    pub ingredient: Option<usize>,
}

/// Words that describe an ingredient without naming it.
static VAGUE: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words(
        "red green yellow white black brown orange purple dry ground whole fresh large small \
         medium sweet hot cold extra virgin light dark boneless skinless bone-in skin-on \
         unsalted salted kosher sea all-purpose plain low-sodium baby frozen canned raw cooked \
         heavy lean warm and with for the of or",
    )
});
static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*"));

/// So "Carrots" in a step matches "carrot" in a name.
fn mention_word(w: &str) -> String {
    let mut s = to_lower(w);
    for (from, to) in [("ñ", "n"), ("é", "e"), ("è", "e"), ("’", "'")] {
        s = s.replace(from, to);
    }
    singular(&s)
}

/// How surely each phrase names an ingredient.
#[derive(Default)]
struct Phrases {
    best: HashMap<String, (u8, usize)>,
    /// Claimed equally by two ingredients, so it belongs to neither.
    tied: HashSet<String>,
    longest: usize,
}

impl Phrases {
    fn add(&mut self, words: &[String], strength: u8, ingredient: usize) {
        if words.len() == 1 && (words[0].len() < 3 || VAGUE.contains(words[0].as_str())) {
            return;
        }
        let key = words.join(" ");
        match self.best.get(&key) {
            Some(&(s, i)) if strength <= s => {
                if strength == s && ingredient != i {
                    self.tied.insert(key);
                }
            }
            _ => {
                self.tied.remove(&key);
                self.best.insert(key, (strength, ingredient));
            }
        }
        self.longest = self.longest.max(words.len());
    }

    fn of(ingredients: &[String]) -> Self {
        const BY_FIRST_WORD: u8 = 1;
        const BY_LAST_WORDS: u8 = 2;
        const BY_WHOLE_NAME: u8 = 3;
        let mut phrases = Self::default();
        for (i, line) in ingredients.iter().enumerate() {
            for p in parse_ingredient(line) {
                let words: Vec<String> = WORD
                    .find_iter(&p.name)
                    .map(|w| mention_word(w.as_str()))
                    .collect();
                if words.is_empty() {
                    continue;
                }
                phrases.add(&words, BY_WHOLE_NAME, i);
                for k in 1..words.len() {
                    phrases.add(&words[k..], BY_LAST_WORDS, i);
                }
                if words.len() > 1 && !words[0].ends_with("ed") {
                    phrases.add(&words[..1], BY_FIRST_WORD, i);
                }
            }
        }
        phrases
    }
}

/// Splits a step into plain text and mentions of the given ingredients.
fn split_step(ingredients: &[String], step: &str) -> Vec<StepPart> {
    let phrases = Phrases::of(ingredients);
    let spans: Vec<_> = WORD.find_iter(step).collect();
    let mut parts = Vec::new();
    let mut push = |from: usize, to: usize, ingredient| {
        parts.push(StepPart {
            text: step[from..to].to_string(),
            ingredient,
        });
    };
    let mut plain_from = 0;
    let mut i = 0;
    while i < spans.len() {
        let found = (1..=phrases.longest.min(spans.len() - i))
            .rev()
            .find_map(|n| {
                let run = &spans[i..i + n];
                // A phrase doesn't run across punctuation, as in "salt, olive oil".
                let adjacent = run
                    .windows(2)
                    .all(|w| step[w[0].end()..w[1].start()].trim().is_empty());
                if !adjacent {
                    return None;
                }
                let words: Vec<String> = run.iter().map(|s| mention_word(s.as_str())).collect();
                let key = words.join(" ");
                let (_, ingredient) = *phrases.best.get(&key)?;
                (!phrases.tied.contains(&key)).then_some((n, ingredient))
            });
        let Some((n, ingredient)) = found else {
            i += 1;
            continue;
        };
        let (start, end) = (spans[i].start(), spans[i + n - 1].end());
        if start > plain_from {
            push(plain_from, start, None);
        }
        push(start, end, Some(ingredient));
        plain_from = end;
        i += n;
    }
    if plain_from < step.len() {
        push(plain_from, step.len(), None);
    }
    parts
}

/// Port of `StepParts` (`services/mentions.go:48`).
pub fn step_parts(ingredients: Vec<String>, step: String) -> Result<Option<Vec<Value>>, String> {
    let parts: Vec<Value> = split_step(&ingredients, &step)
        .into_iter()
        .map(|p| {
            let ingredient = p.ingredient.map_or(-1, |i| i as i64);
            json!({"Text": p.text, "Ingredient": ingredient})
        })
        .collect();
    // Go's slice stays nil when there is nothing in it.
    Ok((!parts.is_empty()).then_some(parts))
}

// ---- fuzzy search (github.com/sahilm/fuzzy v0.1.2) -----------------------

const FIRST_CHAR_BONUS: i64 = 10;
const SEPARATOR_BONUS: i64 = 20;
const CAMEL_BONUS: i64 = 20;
const ADJACENT_BONUS: i64 = 5;
const LEADING_PENALTY: i64 = -5;
const MAX_LEADING_PENALTY: i64 = -15;

/// Go's `unicode.SimpleFold` equivalence: the same lower or upper case rune.
fn equal_fold(a: char, b: char) -> bool {
    if a == b {
        return true;
    }
    if a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(&b);
    }
    static FOLD: LazyLock<Mutex<HashMap<(char, char), bool>>> = LazyLock::new(Default::default);
    let mut known = FOLD.lock().unwrap_or_else(PoisonError::into_inner);
    *known.entry((a, b)).or_insert_with(|| {
        re(&format!("(?i)^{}$", regex::escape(&a.to_string()))).is_match(&b.to_string())
    })
}

/// The score of `pattern` in `text`, or `None` unless every rune matched.
fn fuzzy_score(pattern: &[char], text: &str) -> Option<i64> {
    let text = text.split('\0').next().unwrap_or_default();
    let mut total = 0i64;
    let mut matched = 0usize;
    let mut last_match = 0usize;
    let mut best = -1;
    let mut best_at = None;
    let mut adjacent_bonus = 0i64;
    let mut last = '\0';
    let mut last_index = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((j, candidate)) = chars.next() {
        // The last rune is only counted at the end of the text, so this never
        // stops early; it keeps the index checked.
        let Some(&wanted) = pattern.get(matched) else {
            break;
        };
        if equal_fold(candidate, wanted) {
            let mut score = 0;
            if j == 0 {
                score += FIRST_CHAR_BONUS;
            }
            if last.is_lowercase() && candidate.is_uppercase() {
                score += CAMEL_BONUS;
            }
            if j != 0 && "/-_ .\\".contains(last) {
                score += SEPARATOR_BONUS;
            }
            if matched > 0 {
                let bonus = if last_match == last_index {
                    adjacent_bonus.wrapping_mul(2).wrapping_add(ADJACENT_BONUS)
                } else {
                    0
                };
                score = score.wrapping_add(bonus);
                adjacent_bonus = adjacent_bonus.wrapping_add(bonus);
            }
            if score > best {
                best = score;
                best_at = Some(j);
            }
        }
        let next_wanted = pattern.get(matched + 1).copied().unwrap_or('\0');
        let next = chars.peek().map_or('\0', |&(_, c)| c);
        // Apply the best score once the next match is coming up, or at the end.
        if (equal_fold(next_wanted, next) || next == '\0')
            && let Some(at) = best_at
        {
            if matched == 0 {
                let penalty = (at as i64).wrapping_mul(LEADING_PENALTY);
                best = best.wrapping_add(penalty.max(MAX_LEADING_PENALTY));
            }
            total = total.wrapping_add(best);
            last_match = at;
            matched += 1;
            best = -1;
        }
        last_index = j;
        last = candidate;
    }
    (matched == pattern.len()).then(|| total.wrapping_add(matched as i64 - text.len() as i64))
}

/// The indexes of the matching lines, best first, ties in their given order.
fn rank<'a>(query: &str, lines: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let pattern: Vec<char> = query.chars().collect();
    if pattern.is_empty() {
        return Vec::new();
    }
    let mut matches: Vec<(i64, usize)> = lines
        .into_iter()
        .enumerate()
        .filter_map(|(i, line)| fuzzy_score(&pattern, line).map(|score| (score, i)))
        .collect();
    matches.sort_by_key(|&(score, _)| std::cmp::Reverse(score));
    matches.into_iter().map(|(_, i)| i).collect()
}

/// Port of `FuzzyRank` (`services/portprobe.go`).
pub fn fuzzy_rank(query: String, lines: Vec<String>) -> Result<Vec<i64>, String> {
    Ok(rank(&query, lines.iter().map(String::as_str))
        .into_iter()
        .map(|i| i as i64)
        .collect())
}

/// What the app calls directly. The functions above that match a Go export are
/// the ones compared with the original.
pub mod shared {
    pub use super::{GroceryItem, StepPart};

    /// A stored day as year, month and day of the month.
    pub fn parse_day(day: &str) -> Option<(i32, u32, u32)> {
        super::parse_day(day)
    }

    /// The grocery list for these ingredient lines.
    pub fn combine<S: AsRef<str>>(lines: &[S]) -> Vec<GroceryItem> {
        super::combine(lines)
    }

    /// A step cut into plain text and ingredient mentions.
    pub fn split_step(ingredients: &[String], step: &str) -> Vec<StepPart> {
        super::split_step(ingredients, step)
    }

    /// Indexes of the lines matching a search, best first.
    pub fn rank<'a>(query: &str, lines: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
        super::rank(query, lines)
    }
}

#[cfg(test)]
mod tests {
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
