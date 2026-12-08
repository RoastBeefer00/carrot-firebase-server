//! Text handling against results recorded from the Go original, less the odd
//! number formats it accepted.

use carrot::text;
use serde_json::{Value, json};

fn string(v: &Value) -> String {
    v.as_str().expect("a string").to_string()
}

fn strings(v: &Value) -> Vec<String> {
    // Go writes a nil list as null.
    v.as_array().into_iter().flatten().map(string).collect()
}

fn number_value(n: f64) -> Value {
    if n.is_nan() {
        json!({"$num": "NaN"})
    } else if n.is_infinite() {
        json!({"$num": if n > 0.0 { "Infinity" } else { "-Infinity" }})
    } else {
        json!(n)
    }
}

fn run(name: &str, args: &[Value]) -> Value {
    // Numbers JSON can't write are recorded as `{"$num": "NaN"}`.
    let number = |i: usize| match args[i]["$num"].as_str() {
        Some(written) => written.parse().expect("a number"),
        None => args[i].as_f64().expect("a number"),
    };
    match name {
        "ValidDay" => json!(carrot::model::days::Day::parse(&string(&args[0])).is_some()),
        "ParseQuantity" => number_value(text::quantity(&string(&args[0]))),
        "NormalizeIngredient" => json!(text::normalize_ingredient(&string(&args[0]))),
        "FormatIngredient" => json!(text::format_ingredient(&string(&args[0]))),
        "FormatDecimal" => json!(text::decimal(number(0))),
        "FormatFraction" => json!(text::fraction(number(0))),
        "CombinedLines" => {
            let items = text::combine(&strings(&args[0]));
            json!(
                items
                    .iter()
                    .map(|i| i.format(number(1)))
                    .collect::<Vec<_>>()
            )
        }
        "StepParts" => {
            let parts: Vec<Value> = text::split_step(&strings(&args[0]), &string(&args[1]))
                .into_iter()
                .map(|p| {
                    let ingredient = p.ingredient.map_or(-1, |i| i as i64);
                    json!({"Text": p.text, "Ingredient": ingredient})
                })
                .collect();
            // Go records a step with nothing in it as null.
            if parts.is_empty() {
                Value::Null
            } else {
                json!(parts)
            }
        }
        "FuzzyRank" => {
            let lines = strings(&args[1]);
            json!(text::rank(
                &string(&args[0]),
                lines.iter().map(String::as_str)
            ))
        }
        other => panic!("unknown function {other}"),
    }
}

/// Whole numbers are written without a fraction by Go.
fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

#[test]
fn matches_every_recorded_case() {
    let cases = include_str!("golden/text.jsonl");
    let mut count = 0;
    for line in cases.lines() {
        let case: Value = serde_json::from_str(line).expect("a case");
        let name = case["fn"].as_str().expect("a name");
        let got = run(name, case["args"].as_array().expect("arguments"));
        assert!(
            same(&got, &case["ok"]),
            "{name}{}: {got} != {}",
            case["args"],
            case["ok"]
        );
        count += 1;
    }
    assert!(count > 3000, "{count} cases");
}
