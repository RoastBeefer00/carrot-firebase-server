//! Combining ingredient lines into a grocery list. It favors leaving two lines
//! over merging wrongly: a shopper can spot two similar lines, but can't see a
//! wrong total.

use super::ingredient::{Parsed, parse_ingredient};
use super::number::{format_float, fraction, to_lower};
use super::units::{CUP, KILOGRAM, LITER, Measure, OUNCE, POUND, TABLESPOON, TEASPOON, Unit};
use super::words::{SAME_THING, folded, name_key, pluralize, singular, with_last_word};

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
                    // "peppers in adobo" ends with what they are in, not what's counted.
                    if self.amounts.len() == 1 && !self.name.contains(" in ") {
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
pub fn combine<S: AsRef<str>>(lines: &[S]) -> Vec<GroceryItem> {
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
