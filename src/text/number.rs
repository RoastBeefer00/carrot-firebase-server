//! Numbers and leading quantities.

/// `unicode.ToLower`: one rune in, one rune out.
pub(super) fn lower_char(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// `strings.ToLower`, which has no final-sigma rule.
pub(super) fn to_lower(s: &str) -> String {
    s.chars().map(lower_char).collect()
}

/// A byte slice of a string, as Go cuts it.
pub(super) fn bytes(s: &str, from: usize, to: usize) -> String {
    String::from_utf8_lossy(&s.as_bytes()[from..to]).into_owned()
}

pub(super) fn fields(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}

/// `v` with that many decimals, or as short as it can be written.
pub(super) fn format_float(v: f64, precision: Option<usize>) -> String {
    match precision {
        Some(p) => format!("{v:.p$}"),
        None => v.to_string(),
    }
}

/// A plain number: digits, with at most one decimal point.
fn parse_float(s: &str) -> Option<f64> {
    let digits = s.bytes().filter(u8::is_ascii_digit).count();
    let points = s.bytes().filter(|&b| b == b'.').count();
    if digits == 0 || points > 1 || digits + points != s.len() {
        return None;
    }
    s.parse().ok().filter(|v: &f64| v.is_finite())
}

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

pub fn quantity(s: &str) -> f64 {
    let (total, consumed, _) = leading_quantity(s);
    if consumed == 0 { 0.0 } else { total }
}

pub fn decimal(d: f64) -> String {
    format_float(d, (d == d.trunc()).then_some(0))
}

pub fn fraction(d: f64) -> String {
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
pub fn rewrite_quantity(s: &str, show: fn(f64) -> String) -> String {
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

/// A leading quantity written in decimals: "1/2 cup" becomes "0.5 cup".
pub fn normalize_ingredient(line: &str) -> String {
    rewrite_quantity(line, decimal)
}

/// A leading quantity written as a fraction: "1.5 cups" becomes "1½ cups".
pub fn format_ingredient(line: &str) -> String {
    rewrite_quantity(line, fraction)
}
