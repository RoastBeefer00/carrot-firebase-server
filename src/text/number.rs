//! Numbers and leading quantities. Which strings count as numbers follows Go's
//! `strconv.ParseFloat`, which the stored data was written against.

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

/// `strconv.FormatFloat(v, 'f', precision, 64)`; no precision means shortest.
pub(super) fn format_float(v: f64, precision: Option<usize>) -> String {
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
