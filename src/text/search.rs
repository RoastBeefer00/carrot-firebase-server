//! Fuzzy search, ranking as `github.com/sahilm/fuzzy` v0.1.2 does.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use super::ingredient::re;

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
pub fn rank<'a>(query: &str, lines: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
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
