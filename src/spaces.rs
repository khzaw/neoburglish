//! Where to put spaces.
//!
//! Burmese has spaces between phrases, not between words, and no fixed rule says
//! where a phrase ends. So this goes by what writers do: how readily they leave a
//! space after one word and before the next.

use crate::normalize::normalize;
use std::collections::HashMap;

/// ln odds needed for a space. One in the wrong place is worse than none.
const ENOUGH: f32 = 0.3;
/// The same between words that may be parts of a name, which stay together.
const ENOUGH_IN_NAME: f32 = 2.0;

/// ln odds of a space between two words: `usual`, plus the first word's part,
/// plus the second word's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spaces {
    usual: f32,
    words: HashMap<String, Word>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Word {
    after: f32,
    before: f32,
    in_names: bool,
}

impl Spaces {
    /// Learned from the writing of many people.
    pub fn learned() -> Self {
        Self::from_text(include_str!("../data/spaces.tsv")).expect("data/spaces.tsv is valid")
    }

    /// Reads lines of `<word><tab><after><tab><before>`, with `<tab>name` for
    /// words that are mostly parts of names. `*` is any other word.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let mut spaces = Self::default();
        for (i, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = || format!("line {}: expected a word and two numbers", i + 1);
            let (word, after, before, in_names) = match line.split('\t').collect::<Vec<_>>()[..] {
                [word, after, before] => (word, after, before, false),
                [word, after, before, "name"] => (word, after, before, true),
                _ => return Err(bad()),
            };
            let after = after.parse().map_err(|_| bad())?;
            let before = before.parse().map_err(|_| bad())?;
            if word == "*" {
                spaces.usual = after;
            } else {
                let word = normalize(word);
                spaces.words.insert(
                    word,
                    Word {
                        after,
                        before,
                        in_names,
                    },
                );
            }
        }
        Ok(spaces)
    }

    /// Whether to put a space between these two words.
    pub fn between(&self, first: &str, second: &str) -> bool {
        let (first, second) = (self.words.get(first), self.words.get(second));
        // A word that isn't in the table may well be a name.
        let in_names = |word: Option<&Word>| word.is_none_or(|w| w.in_names);
        let enough = if in_names(first) && in_names(second) {
            ENOUGH_IN_NAME
        } else {
            ENOUGH
        };
        self.usual + first.map_or(0.0, |w| w.after) + second.map_or(0.0, |w| w.before) > enough
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_go_between_phrases() {
        let spaces = Spaces::learned();
        let spaced = |words: &str| {
            let words: Vec<String> = words.split('|').map(normalize).collect();
            let mut out = words[0].clone();
            for pair in words.windows(2) {
                if spaces.between(&pair[0], &pair[1]) {
                    out.push(' ');
                }
                out.push_str(&pair[1]);
            }
            out
        };
        for (words, wanted) in [
            ("ဘာ|လုပ်|နေ|လဲ", "ဘာလုပ်နေလဲ"),
            ("ထမင်း|စား|ပြီး|ပြီ|လား", "ထမင်းစားပြီးပြီလား"),
            ("သတိ|ထား|နော်|လမ်း|က|အရမ်း|ချော|တယ်", "သတိထားနော် လမ်းက အရမ်းချောတယ်"),
            ("ဘာ|စား|ချင်|လဲ|ငါ|ဝယ်|ပေး|မယ်", "ဘာစားချင်လဲ ငါဝယ်ပေးမယ်"),
        ] {
            assert_eq!(spaced(words), normalize(wanted));
        }
    }

    #[test]
    fn names_stay_together() {
        let spaces = Spaces::learned();
        for (first, second) in [("ခင်", "မောင်"), ("အောင်", "မြတ်"), ("စော", "ဖိုးခွား")]
        {
            assert!(!spaces.between(first, second), "{first} {second}");
        }
        assert!(spaces.between("အောင်", "လုပ်"));
    }

    #[test]
    fn damaged_tables_are_rejected() {
        assert!(Spaces::from_text("က\t1").is_err());
        assert!(Spaces::from_text("က\t1\tx").is_err());
        assert!(Spaces::from_text("# note\n\nက\t1\t-2").is_ok());
    }
}
