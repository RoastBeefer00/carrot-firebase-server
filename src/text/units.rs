//! Units of measure.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::number::to_lower;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Measure {
    Weight,
    Volume,
    Packaged,
    Counted,
}

#[derive(Clone, Copy)]
pub(super) struct Unit {
    pub(super) singular: &'static str,
    pub(super) plural: &'static str,
    pub(super) measure: Measure,
    /// Size in milliliters or grams, for volume and weight.
    pub(super) base: f64,
    pub(super) metric: bool,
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

pub(super) const TEASPOON: Unit = unit("tsp", "tsp", Measure::Volume, TEASPOON_ML, false);
pub(super) const TABLESPOON: Unit = unit("tbsp", "tbsp", Measure::Volume, 3.0 * TEASPOON_ML, false);
pub(super) const CUP: Unit = unit("cup", "cups", Measure::Volume, 48.0 * TEASPOON_ML, false);
pub(super) const FLUID_OUNCE: Unit =
    unit("fl oz", "fl oz", Measure::Volume, 6.0 * TEASPOON_ML, false);
const PINT: Unit = unit("pint", "pints", Measure::Volume, 96.0 * TEASPOON_ML, false);
const QUART: Unit = unit(
    "quart",
    "quarts",
    Measure::Volume,
    192.0 * TEASPOON_ML,
    false,
);
const MILLILITER: Unit = unit("ml", "ml", Measure::Volume, 1.0, true);
pub(super) const LITER: Unit = unit("l", "l", Measure::Volume, 1000.0, true);
pub(super) const OUNCE: Unit = unit("oz", "oz", Measure::Weight, OUNCE_G, false);
pub(super) const POUND: Unit = unit("lb", "lb", Measure::Weight, 16.0 * OUNCE_G, false);
const GRAM: Unit = unit("g", "g", Measure::Weight, 1.0, true);
pub(super) const KILOGRAM: Unit = unit("kg", "kg", Measure::Weight, 1000.0, true);
pub(super) const COUNT: Unit = unit("", "", Measure::Counted, 0.0, false);

pub(super) static UNITS: LazyLock<HashMap<&str, Unit>> = LazyLock::new(|| {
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

pub(super) fn lookup_unit(token: &str) -> Option<Unit> {
    let token = token.trim_end_matches('.');
    // Recipes use case to tell these apart.
    match token {
        "T" => Some(TABLESPOON),
        "t" => Some(TEASPOON),
        _ => UNITS.get(to_lower(token).as_str()).copied(),
    }
}
