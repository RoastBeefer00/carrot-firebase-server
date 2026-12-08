//! Words that change, or don't change, what you'd buy.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::number::{bytes, to_lower};

pub(super) fn words(list: &'static str) -> HashSet<&'static str> {
    list.split_whitespace().collect()
}

pub(super) static DROPPED: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words(
        "large medium small extra-large ripe fresh freshly chopped minced finely roughly \
         coarsely thinly grated shredded crumbled melted softened peeled organic",
    )
});
pub(super) static TRAILING: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words(
        "minced diced chopped sliced drained rinsed peeled juiced zested grated crushed \
         cubed halved quartered trimmed thinly finely roughly and &",
    )
});
pub(super) static SIZES: LazyLock<HashSet<&str>> =
    LazyLock::new(|| words("small medium large extra-large"));
/// Units also written after the name, as in "2 celery stalks".
pub(super) static AFTER_NAME: LazyLock<HashSet<&str>> = LazyLock::new(|| words("stalk head sprig"));

pub(super) static SAME_THING: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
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

pub(super) fn singular(w: &str) -> String {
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

pub(super) fn pluralize(w: &str) -> String {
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

pub(super) fn with_last_word(name: &str, f: fn(&str) -> String) -> String {
    let at = name.rfind(' ').map_or(0, |i| i + 1);
    format!("{}{}", &name[..at], f(&name[at..]))
}

/// The name as compared, before `SAME_THING` is applied.
pub(super) fn folded(name: &str) -> String {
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
pub(super) fn name_key(name: &str) -> String {
    let key = folded(name);
    SAME_THING.get(key.as_str()).map_or(key, |s| s.to_string())
}
