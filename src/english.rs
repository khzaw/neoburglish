//! English words, which people leave as they are in a Burmese message.
//!
//! `cost` says how unusual a word is in English. The decoder weighs that against
//! the cost of reading the same letters as Burmese.

use crate::spelling::Cost;
use std::collections::HashMap;

/// How rare the words of chats are taken to be, as nobody has counted them.
const CHAT: Cost = 7.0;
/// Endings after an apostrophe, as in "don't" and "it's".
const ENDINGS: [&str; 7] = ["s", "t", "m", "d", "re", "ve", "ll"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct English {
    words: HashMap<String, Cost>,
}

impl English {
    /// Everyday words, counted in the news, and those of chats.
    pub fn listed() -> Self {
        Self::from_text(
            include_str!("../data/english.tsv"),
            include_str!("../data/chat.txt"),
        )
        .expect("data/english.tsv is valid")
    }

    /// Reads lines of `<word><tab><cost>`, and `chat` with words only.
    pub fn from_text(counted: &str, chat: &str) -> Result<Self, String> {
        let comment = |line: &&str| !line.is_empty() && !line.starts_with('#');
        let mut words: HashMap<String, Cost> = (chat.lines().filter(comment))
            .flat_map(str::split_whitespace)
            .map(|word| (word.to_owned(), CHAT))
            .collect();
        for line in counted.lines().filter(comment) {
            let entry = line.split_once('\t');
            let (word, cost) = entry
                .and_then(|(word, cost)| Some((word, cost.parse::<Cost>().ok()?)))
                .ok_or_else(|| format!("{line:?}: expected a word and a number"))?;
            let known = words.entry(word.to_owned()).or_insert(cost);
            *known = known.min(cost);
        }
        Ok(Self { words })
    }

    /// -ln of how common a word is, if it is listed. Case doesn't matter.
    pub fn cost(&self, word: &str) -> Option<Cost> {
        let word = word.to_ascii_lowercase().replace('’', "'");
        let whose = || self.words.get(word.strip_suffix("'s")?);
        self.words.get(&word).or_else(whose).copied()
    }
}

/// How many bytes the apostrophe takes, if `text` starts with one and the end of
/// an English word, as in the "'t" of "don't".
pub(crate) fn apostrophe(text: &str) -> Option<usize> {
    let rest = text.strip_prefix(['\'', '’'])?;
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric());
    let ending = rest[..end.unwrap_or(rest.len())].to_ascii_lowercase();
    ENDINGS
        .contains(&ending.as_str())
        .then_some(text.len() - rest.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyday_and_chat_words_are_listed() {
        let english = English::listed();
        for word in [
            "the", "Meeting", "OFFICE", "don't", "I’m", "boss's", "btw", "wifi",
        ] {
            assert!(english.cost(word).is_some(), "{word}");
        }
        for word in [
            "mingalarpar",
            "kaung",
            "lar",
            "kyat",
            "im",
            "yangon",
            "mandalay",
        ] {
            assert_eq!(english.cost(word), None, "{word}");
        }
        assert!(english.cost("the") < english.cost("deadline"));
    }

    #[test]
    fn apostrophes_belong_to_some_endings_only() {
        for text in ["'t worry", "’s", "'LL be", "'re?"] {
            assert!(apostrophe(text).is_some(), "{text}");
        }
        for text in ["'", "' t", "'tis", "'nay", "t", "'s1"] {
            assert_eq!(apostrophe(text), None, "{text}");
        }
        assert_eq!(apostrophe("’s"), Some('’'.len_utf8()));
    }

    #[test]
    fn damaged_lists_are_rejected() {
        assert!(English::from_text("word", "").is_err());
        assert!(English::from_text("word\tx", "").is_err());
        assert!(English::from_text("# note\n\nword\t9.5", "# note\nlol omg").is_ok());
    }
}
