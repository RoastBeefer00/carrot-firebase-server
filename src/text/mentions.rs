//! Finding where a recipe step names one of its ingredients.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use super::ingredient::{parse_ingredient, re};
use super::number::to_lower;
use super::words::{singular, words};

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
pub fn split_step(ingredients: &[String], step: &str) -> Vec<StepPart> {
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
