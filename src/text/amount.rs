//! The grammar of amounts: the numbers, ranges, second amounts and package
//! sizes at the start of an ingredient line.
//!
//! A line can often be read more than one way ("1 1/2cups" is "1" followed by
//! "1/2cups"), so each parser tries the longest reading first and takes the
//! first that leaves something sensible behind.

use nom::branch::alt;
use nom::bytes::complete::{tag, tag_no_case, take_while, take_while_m_n, take_while1};
use nom::character::complete::{char, digit1};
use nom::combinator::{opt, recognize};
use nom::{IResult, Parser};

fn is_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ')
}

fn space0(input: &str) -> IResult<&str, &str> {
    take_while(is_space).parse(input)
}

fn space1(input: &str) -> IResult<&str, &str> {
    take_while1(is_space).parse(input)
}

fn word(input: &str) -> IResult<&str, &str> {
    take_while1(|c| !is_space(c)).parse(input)
}

/// "2", "1.5", ".5" or "1/2".
fn number(input: &str) -> IResult<&str, &str> {
    recognize((
        alt((
            recognize((digit1, opt((char('.'), digit1)))),
            recognize((char('.'), digit1)),
        )),
        opt((char('/'), digit1)),
    ))
    .parse(input)
}

/// The readings of a mixed amount, longest first: "1 1/2", then "1". Each is the
/// amount and what follows it.
fn mixed(input: &str) -> impl Iterator<Item = (&str, &str)> {
    let whole = number(input).ok();
    let with_fraction = whole.and_then(|(rest, _)| {
        let fraction = alt((
            recognize((digit1, char('/'), digit1)),
            recognize((char('.'), digit1)),
        ));
        let (after, _) = (space1, fraction).parse(rest).ok()?;
        Some((&input[..input.len() - after.len()], after))
    });
    let alone = whole.map(|(rest, amount)| (amount, rest));
    with_fraction.into_iter().chain(alone)
}

/// What follows an amount: it must be spaced off, or end the line.
fn spaced_off(input: &str) -> Option<&str> {
    if input.is_empty() {
        return Some(input);
    }
    space1(input).ok().map(|(rest, _)| rest)
}

/// A leading amount, or the upper end of a range such as "1-2" or "2 to 3", so
/// there's enough either way. Returns the amount as written and the rest.
pub(super) fn leading(text: &str) -> Option<(&str, &str)> {
    for (first, after_first) in mixed(text) {
        let dash = alt((tag("-"), tag("–"), tag("—"), tag("to")));
        if let Ok((after_dash, _)) = (space0, dash, space0).parse(after_first) {
            for (second, after_second) in mixed(after_dash) {
                if let Some(rest) = spaced_off(after_second) {
                    return Some((second, rest));
                }
            }
        }
        if let Some(rest) = spaced_off(after_first) {
            return Some((first, rest));
        }
    }
    None
}

/// A further amount, as in "+ 2 tbsp " or "plus 1 tsp ". Returns the amount, the
/// unit's word and the rest.
pub(super) fn second(text: &str) -> Option<(&str, &str, &str)> {
    let (rest, _) = (alt((tag("+"), tag_no_case("plus"))), space0)
        .parse(text)
        .ok()?;
    mixed(rest).find_map(|(amount, after)| {
        let (rest, (_, unit, _)) = (space1, word, space1).parse(after).ok()?;
        Some((amount, unit, rest))
    })
}

/// A package size before its package, as in "(14 oz) cans " or "14.5-oz can ".
#[derive(Debug, PartialEq, Eq)]
pub(super) struct PackageSize<'a> {
    pub number: &'a str,
    pub unit: &'a str,
    /// The word after the size, which should name a kind of package.
    pub package: &'a str,
    pub rest: &'a str,
}

/// The package word after a size, with the space that ends it.
fn package_word(input: &str) -> Option<(&str, &str)> {
    let (rest, (_, _, package, _)) = (opt(char(')')), space1, word, take_while_m_n(1, 1, is_space))
        .parse(input)
        .ok()?;
    Some((package, rest))
}

pub(super) fn package_size(text: &str) -> Option<PackageSize<'_>> {
    let (input, _) = opt(char::<_, nom::error::Error<&str>>('('))
        .parse(text)
        .ok()?;
    let (input, number) = number(input).ok()?;
    let (input, _) = take_while::<_, _, nom::error::Error<&str>>(|c| is_space(c) || c == '-')
        .parse(input)
        .ok()?;
    let units = [
        "ounces", "ounce", "oz", "lbs", "lb", "pounds", "pound", "grams", "gram", "g", "ml", "l",
    ];
    for unit in units {
        let Some(after) = input.strip_prefix(unit) else {
            continue;
        };
        let after = after.strip_prefix('.').unwrap_or(after);
        let found = |(package, rest)| PackageSize {
            number,
            unit,
            package,
            rest,
        };
        // The same size in other units, as in "13 oz/400g", is skipped, taking as
        // much as still leaves a package word.
        let other = (space0, char('/'))
            .parse(after)
            .ok()
            .and_then(|(other, _)| {
                let end = other.find(')').unwrap_or(other.len());
                (0..=end)
                    .rev()
                    .filter(|&at| other.is_char_boundary(at))
                    .find_map(|at| package_word(&other[at..]))
            });
        if let Some(size) = other.or_else(|| package_word(after)) {
            return Some(found(size));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_ranges_and_how_they_end() {
        assert_eq!(leading("2 eggs"), Some(("2", "eggs")));
        assert_eq!(leading("1 1/2 cups"), Some(("1 1/2", "cups")));
        assert_eq!(leading("1-2 limes"), Some(("2", "limes")));
        assert_eq!(leading("2 to 3 cups"), Some(("3", "cups")));
        assert_eq!(leading("1 1/2cups"), Some(("1", "1/2cups")));
        assert_eq!(leading("2 tomatoes"), Some(("2", "tomatoes")));
        assert_eq!(leading("7"), Some(("7", "")));
        assert_eq!(leading("7up"), None);
        assert_eq!(leading("salt"), None);
    }

    #[test]
    fn second_amounts() {
        assert_eq!(second("+ 2 tbsp flour"), Some(("2", "tbsp", "flour")));
        assert_eq!(second("PLUS 1 1/2 tsp x"), Some(("1 1/2", "tsp", "x")));
        assert_eq!(second("plus more"), None);
        assert_eq!(second("+ 2 tbsp"), None);
    }

    #[test]
    fn package_sizes() {
        let size = |text| package_size(text).map(|s| (s.number, s.unit, s.package, s.rest));
        assert_eq!(
            size("(14 oz) cans tomatoes "),
            Some(("14", "oz", "cans", "tomatoes "))
        );
        assert_eq!(size("14.5-oz can x "), Some(("14.5", "oz", "can", "x ")));
        assert_eq!(
            size("(13 oz/400g) cans y "),
            Some(("13", "oz", "cans", "y "))
        );
        assert_eq!(
            size("500 grams box z "),
            Some(("500", "grams", "box", "z "))
        );
        assert_eq!(size("2 cups flour "), None);
    }
}
