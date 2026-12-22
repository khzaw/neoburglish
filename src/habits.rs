//! How people spell: the chance of each Latin spelling, given the sound.
//!
//! The hand-written rules are a first guess at these habits. `learn` improves
//! them by reading what people actually typed.

use crate::learn::Groups;
use crate::sound::{Ending, Onset, sounds};
use crate::spelling::{self, Cost, SHRINK};
use std::collections::BTreeMap;
use std::fmt::Write;

pub type Spellings = Vec<(String, Cost)>;

/// Costs are -ln P(latin | sound); the rules use the same scale loosely.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Habits {
    pub onsets: BTreeMap<Onset, Spellings>,
    pub endings: BTreeMap<Ending, Spellings>,
}

/// How one syllable of a word was typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step<'a> {
    pub onset: (Onset, &'a str),
    pub ending: (Ending, &'a str),
}

impl Habits {
    /// Habits learned from the writing of many people.
    pub fn learned() -> Self {
        Self::from_text(include_str!("../data/spelling.tsv")).expect("data/spelling.tsv is valid")
    }

    /// The hand-written rules.
    pub fn rules() -> Self {
        Self {
            onsets: Onset::all().map(|o| (o, spelling::onset(o))).collect(),
            endings: Ending::all()
                .map(|(e, _)| (e, spelling::ending(e)))
                .collect(),
        }
    }

    /// Every spelling of any sound.
    pub(crate) fn groups(&self) -> Groups {
        fn all<'a>(lists: impl Iterator<Item = &'a Spellings>) -> Vec<String> {
            let mut all: Vec<String> = lists.flatten().map(|x| x.0.clone()).collect();
            all.sort();
            all.dedup();
            all
        }
        Groups {
            onsets: all(self.onsets.values()),
            endings: all(self.endings.values()),
        }
    }

    /// The most natural way to read `latin` as `burmese`, with its cost.
    /// `None` if nothing here explains the spelling.
    pub fn explain<'a>(&self, latin: &'a str, burmese: &str) -> Option<(Cost, Vec<Step<'a>>)> {
        #[derive(Clone, Copy)]
        struct Cell {
            cost: Cost,
            start: usize,
            middle: usize,
            ending: Ending,
        }
        let sounds = sounds(burmese)?;
        let n = latin.len();
        let mut reach: Vec<Vec<Option<Cell>>> = vec![vec![None; n + 1]; sounds.len() + 1];
        reach[0][0] = Some(Cell {
            cost: 0.0,
            start: 0,
            middle: 0,
            ending: Ending::SHRUNK,
        });
        for (k, sound) in sounds.iter().enumerate() {
            let last = k + 1 == sounds.len();
            let endings = [sound.ending, Ending::SHRUNK];
            let endings = &endings[..if last { 1 } else { 2 }];
            for start in 0..=n {
                let Some(before) = reach[k][start] else {
                    continue;
                };
                for (a, ca) in self.onsets.get(&sound.onset)? {
                    if !latin[start..].starts_with(a.as_str()) {
                        continue;
                    }
                    let middle = start + a.len();
                    for &ending in endings {
                        let shrink = if ending == Ending::SHRUNK {
                            SHRINK
                        } else {
                            0.0
                        };
                        for (b, cb) in self.endings.get(&ending)? {
                            let end = middle + b.len();
                            if end == start || !latin[middle..].starts_with(b.as_str()) {
                                continue;
                            }
                            let cost = before.cost + ca + cb + shrink;
                            let cell = &mut reach[k + 1][end];
                            if cell.is_none_or(|c| cost < c.cost) {
                                *cell = Some(Cell {
                                    cost,
                                    start,
                                    middle,
                                    ending,
                                });
                            }
                        }
                    }
                }
            }
        }
        let total = reach[sounds.len()][n]?.cost;
        let mut steps = Vec::with_capacity(sounds.len());
        let mut end = n;
        for k in (0..sounds.len()).rev() {
            let c = reach[k + 1][end]?;
            steps.push(Step {
                onset: (sounds[k].onset, &latin[c.start..c.middle]),
                ending: (c.ending, &latin[c.middle..end]),
            });
            end = c.start;
        }
        steps.reverse();
        Some((total, steps))
    }

    /// Leaves out spellings that cost more than `most`.
    pub fn trim(&mut self, most: Cost) {
        let lists = self.onsets.values_mut().chain(self.endings.values_mut());
        lists.for_each(|list| list.retain(|x| x.1 <= most));
    }

    /// One line per sound: its name, then each spelling and its cost.
    pub fn to_text(&self) -> String {
        let names: BTreeMap<Ending, String> = Ending::all().collect();
        let mut out = String::new();
        let mut line = |kind: &str, name: &str, spellings: &Spellings| {
            write!(out, "{kind}\t{name}\t").unwrap();
            for (i, (s, c)) in spellings.iter().enumerate() {
                let gap = if i > 0 { " " } else { "" };
                write!(out, "{gap}{s}:{c:.1}").unwrap();
            }
            out.push('\n');
        };
        for (o, v) in &self.onsets {
            line("onset", &o.name(), v);
        }
        for (e, v) in &self.endings {
            line("ending", &names[e], v);
        }
        out
    }

    /// Reads the format written by `to_text`. Lines starting with # are notes.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let names: BTreeMap<String, Ending> = Ending::all().map(|(e, n)| (n, e)).collect();
        let mut habits = Self::default();
        for (i, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("line {}: {what}", i + 1);
            let [kind, name, spellings] = line
                .split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| bad("expected three columns"))?;
            let spellings = spellings
                .split_ascii_whitespace()
                .map(|x| {
                    let (s, c) = x.split_once(':')?;
                    let c: Cost = c.parse().ok()?;
                    (s.bytes().all(|b| b.is_ascii_lowercase()) && c.is_finite())
                        .then(|| (s.to_owned(), c))
                })
                .collect::<Option<Spellings>>()
                .ok_or_else(|| bad("expected spelling:cost"))?;
            match kind {
                "onset" => {
                    let o = Onset::from_name(name).ok_or_else(|| bad("unknown onset"))?;
                    habits.onsets.insert(o, spellings);
                }
                "ending" => {
                    let e = names.get(name).ok_or_else(|| bad("unknown ending"))?;
                    habits.endings.insert(*e, spellings);
                }
                _ => return Err(bad("expected onset or ending")),
            }
        }
        Ok(habits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(latin: &str, burmese: &str) -> Option<Cost> {
        Habits::rules().explain(latin, burmese).map(|x| x.0)
    }

    #[test]
    fn rules_accept_the_different_ways_people_spell() {
        for (latin, burmese) in [
            ("mingalarpar", "မင်္ဂလာပါ"),
            ("mingalaba", "မင်္ဂလာပါ"),
            ("nay", "နေ"),
            ("ne", "နေ"),
            ("hla", "လှ"),
            ("shwe", "ရွှေ"),
            ("wun", "ဝန်"),
            ("lut", "လွတ်"),
            ("thwar", "သွား"),
            ("chit", "ချစ်"),
            ("yaung", "ရောင်"),
        ] {
            assert!(
                cost(latin, burmese).is_some(),
                "{latin} should read as {burmese}"
            );
        }
        assert!(cost("nay", "ကောင်း").is_none());
    }

    #[test]
    fn spelling_hints_at_tone() {
        for (latin, likely, unlikely) in [("soe", "စိုး", "စို"), ("oo", "ဦး", "ဦ"), ("thu", "သူ", "သူး")]
        {
            assert!(cost(latin, likely) < cost(latin, unlikely), "{latin}");
        }
    }

    #[test]
    fn only_syllables_before_the_last_shrink() {
        assert!(cost("phayar", "ဘုရား").is_some());
        assert!(cost("zagar", "စကား").is_some());
        assert!(cost("kha", "ခု").is_none());
    }

    #[test]
    fn explains_which_letters_spell_which_sound() {
        let rules = Habits::rules();
        let (_, steps) = rules.explain("kyaungthar", "ကျောင်းသား").unwrap();
        let letters: Vec<_> = steps.iter().map(|s| (s.onset.1, s.ending.1)).collect();
        assert_eq!(letters, [("ky", "aung"), ("th", "ar")]);
    }

    #[test]
    fn learned_habits_cover_every_sound() {
        let (learned, rules) = (Habits::learned(), Habits::rules());
        assert!(learned.onsets.keys().eq(rules.onsets.keys()));
        assert!(learned.endings.keys().eq(rules.endings.keys()));
        let empty = |v: &Spellings| v.is_empty();
        assert!(!learned.onsets.values().any(empty) && !learned.endings.values().any(empty));
    }

    #[test]
    fn text_form_reads_back() {
        let text = Habits::rules().to_text();
        assert_eq!(Habits::from_text(&text).unwrap().to_text(), text);
        for bad in [
            "onset\tက",
            "onset\tx\tk:0",
            "ending\tက\ta:0",
            "onset\tက\tk:x",
        ] {
            assert!(Habits::from_text(bad).is_err(), "{bad}");
        }
    }
}
