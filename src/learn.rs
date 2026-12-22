//! Learns how people spell from Burglish that nobody has translated.
//!
//! It works like breaking a code. Starting from a first guess at the spelling
//! habits, the engine reads every line as well as it can, notes which letters
//! it took for which sound, and turns those notes into better habits. The
//! language data keeps it honest: a wrong habit produces sentences no one
//! would write. A few rounds are enough.

use crate::decode::{Engine, Options, Suggestion};
use crate::habits::{Habits, Spellings, Step};
use crate::model::Model;
use crate::sound::{Ending, Onset};
use crate::spelling::Cost;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub rounds: usize,
    /// How much evidence the first guess is worth, in sightings per sound.
    pub trust: f64,
    /// Most sightings of one sound that a single source may contribute, so
    /// that someone who wrote a lot doesn't decide how everyone spells.
    pub voice: f64,
    /// Cost of moving one letter away from a spelling already known.
    pub stretch: Cost,
    /// Chance that a sound is spelled in a way the first guess doesn't list.
    pub surprise: f64,
    /// Chance that a sound is cut down to its consonants, as in "kg" for
    /// "kaung" and "ny" for "nay".
    pub shorthand: f64,
    /// Readings of each line that are taken into account.
    pub readings: usize,
    pub threads: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            rounds: 2,
            trust: 60.0,
            voice: 200.0,
            stretch: 1.7,
            surprise: 0.1,
            shorthand: 0.05,
            readings: 5,
            threads: 1,
        }
    }
}

/// Cost per letter of taking a line for something other than Burmese.
const NOT_BURMESE: Cost = 1.6;
/// Spellings rarer than this are left out of the result.
const RAREST: Cost = 9.0;
/// Times a letter group must turn up before it can be a new spelling.
const MIN_SEEN: usize = 3;

/// Improves `start` by reading `sources`, each a set of Burglish lines from one
/// person or one place.
pub fn learn(
    model: &Model,
    start: &Habits,
    sources: &[Vec<String>],
    options: Options,
    settings: Settings,
) -> Habits {
    let first = widen(start, &Groups::seen_in(sources, start, MIN_SEEN), settings);
    let mut engine = Engine::with_habits(model.clone(), first.clone(), options);
    for _ in 0..settings.rounds {
        let mut seen = Sightings::default();
        for lines in sources {
            seen.add(&read_all(&engine, lines, settings), settings.voice);
        }
        engine.set_habits(revise(&first, &seen, settings.trust));
    }
    engine.habits().clone()
}

/// How often each spelling was seen for each sound. Fractions come from lines
/// with several likely readings.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sightings {
    pub(crate) onsets: Counts<Onset>,
    pub(crate) endings: Counts<Ending>,
}
type Counts<K> = BTreeMap<K, BTreeMap<String, f64>>;

impl Sightings {
    fn add(&mut self, other: &Self, most: f64) {
        fn merge<K: Ord + Copy>(into: &mut Counts<K>, from: &Counts<K>, most: f64) {
            for (sound, spellings) in from {
                let total: f64 = spellings.values().sum();
                let share = (most / total).min(1.0);
                let slot = into.entry(*sound).or_default();
                for (latin, n) in spellings {
                    *slot.entry(latin.clone()).or_default() += n * share;
                }
            }
        }
        merge(&mut self.onsets, &other.onsets, most);
        merge(&mut self.endings, &other.endings, most);
    }
}

fn read_all(engine: &Engine, lines: &[String], settings: Settings) -> Sightings {
    let threads = settings.threads.max(1);
    let read_part = |lines: &[String]| {
        let mut seen = Sightings::default();
        for line in lines {
            read(engine, line, settings.readings, &mut seen);
        }
        seen
    };
    if threads == 1 {
        return read_part(lines);
    }
    let parts: Vec<Sightings> = std::thread::scope(|scope| {
        let jobs: Vec<_> = lines
            .chunks(lines.len().div_ceil(threads).max(1))
            .map(|part| scope.spawn(|| read_part(part)))
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let mut all = Sightings::default();
    for part in &parts {
        all.add(part, f64::INFINITY);
    }
    all
}

/// Reads a line and notes which letters stood for which sound.
pub(crate) fn read(engine: &Engine, line: &str, readings: usize, seen: &mut Sightings) {
    let found = engine.suggest(line, readings);
    let Some(best) = found.first().map(|s| s.score) else {
        return;
    };
    let weight = |score: f32| f64::from(score - best).exp();
    // A line that reads badly may not be Burmese at all, so it counts less.
    let letters = line.bytes().filter(u8::is_ascii_alphabetic).count();
    let other = weight(-NOT_BURMESE * letters as Cost);
    let total: f64 = found.iter().map(|s| weight(s.score)).sum::<f64>() + other;
    for s in &found {
        note(
            engine,
            engine.habits(),
            line,
            s,
            weight(s.score) / total,
            seen,
        );
    }
}

/// Notes which letters stood for which sound in one reading of a line.
pub(crate) fn note(
    engine: &Engine,
    habits: &Habits,
    line: &str,
    reading: &Suggestion,
    weight: f64,
    seen: &mut Sightings,
) {
    for segment in &reading.segments {
        let latin: String = line[segment.source.clone()]
            .chars()
            .filter(char::is_ascii_alphabetic)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if engine.is_customary(&latin, &segment.text) {
            continue;
        }
        let Some((_, steps)) = habits.explain(&latin, &segment.text) else {
            continue;
        };
        for Step { onset, ending } in steps {
            let slot = seen.onsets.entry(onset.0).or_default();
            *slot.entry(onset.1.to_owned()).or_default() += weight;
            let slot = seen.endings.entry(ending.0).or_default();
            *slot.entry(ending.1.to_owned()).or_default() += weight;
        }
    }
}

/// Combines the first guess with what was seen.
pub(crate) fn revise(first: &Habits, seen: &Sightings, trust: f64) -> Habits {
    Habits {
        onsets: revise_part(&first.onsets, &seen.onsets, trust),
        endings: revise_part(&first.endings, &seen.endings, trust),
    }
}

fn revise_part<K: Ord + Copy>(
    first: &BTreeMap<K, Spellings>,
    seen: &Counts<K>,
    trust: f64,
) -> BTreeMap<K, Spellings> {
    let nothing = BTreeMap::new();
    first
        .iter()
        .map(|(sound, guess)| {
            let seen = seen.get(sound).unwrap_or(&nothing);
            let total: f64 = seen.values().sum::<f64>() + trust;
            let spellings = guess
                .iter()
                .map(|(latin, cost)| {
                    let n = seen.get(latin).copied().unwrap_or(0.0);
                    let p = (n + trust * f64::from(-cost).exp()) / total;
                    (latin.clone(), -p.ln() as Cost)
                })
                .collect();
            (*sound, spellings)
        })
        .collect()
}

/// Lets every sound be spelled by any letter group that people use, at a cost
/// that grows with the distance from its known spellings, and turns costs into
/// true chances.
pub(crate) fn widen(known: &Habits, groups: &Groups, settings: Settings) -> Habits {
    Habits {
        onsets: widen_part(&known.onsets, &groups.onsets, settings),
        endings: widen_part(&known.endings, &groups.endings, settings),
    }
}

fn widen_part<K: Ord + Copy>(
    known: &BTreeMap<K, Spellings>,
    groups: &[String],
    settings: Settings,
) -> BTreeMap<K, Spellings> {
    let chances = |costs: Spellings, share: f64| {
        let total: f64 = costs.iter().map(|x| f64::from(-x.1).exp()).sum();
        costs
            .into_iter()
            .map(move |(s, c)| (s, share * f64::from(-c).exp() / total))
    };
    let mut distances: HashMap<&str, Vec<Cost>> = HashMap::new();
    for (s, _) in known.values().flatten() {
        distances
            .entry(s)
            .or_insert_with(|| groups.iter().map(|g| distance(s, g)).collect());
    }
    known
        .iter()
        .map(|(sound, spellings)| {
            let mut near: Spellings = groups.iter().map(|g| (g.clone(), Cost::INFINITY)).collect();
            for (s, c) in spellings {
                for (group, far) in near.iter_mut().zip(&distances[s.as_str()]) {
                    group.1 = group.1.min(c + settings.stretch * far);
                }
            }
            let mut chance: BTreeMap<String, f64> = BTreeMap::new();
            let usual = 1.0 - settings.surprise - settings.shorthand;
            let clipped = spellings
                .iter()
                .flat_map(|(s, c)| clip(s).map(|short| (short, *c)))
                .collect();
            for (s, p) in chances(spellings.clone(), usual)
                .chain(chances(near, settings.surprise))
                .chain(chances(clipped, settings.shorthand))
            {
                *chance.entry(s).or_default() += p;
            }
            let mut wide: Spellings = chance
                .into_iter()
                .map(|(s, p)| (s, -p.ln() as Cost))
                .filter(|x| x.1 <= RAREST)
                .collect();
            wide.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
            (*sound, wide)
        })
        .collect()
}

/// The two usual ways to shorten a spelling: without its vowels, and down to
/// its last consonant.
fn clip(spelling: &str) -> [String; 2] {
    let consonants = spelling.replace(['a', 'e', 'i', 'o', 'u'], "");
    let last = consonants.chars().next_back().map(String::from);
    [consonants, last.unwrap_or_default()]
}

/// How different two spellings look. Vowels and "h" change most easily.
fn distance(a: &str, b: &str) -> Cost {
    let vowel = |c: u8| b"aeiou".contains(&c);
    let drop = |c: u8| match c {
        b'h' => 0.6,
        c if vowel(c) => 0.8,
        _ => 1.0,
    };
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut above: Vec<Cost> = vec![0.0];
    for &y in b {
        above.push(above[above.len() - 1] + drop(y));
    }
    for &x in a {
        let mut row = vec![above[0] + drop(x)];
        for (j, &y) in b.iter().enumerate() {
            let swap = if x == y {
                0.0
            } else if vowel(x) && vowel(y) {
                0.7
            } else {
                1.3
            };
            row.push(
                (above[j] + swap)
                    .min(above[j + 1] + drop(x))
                    .min(row[j] + drop(y)),
            );
        }
        above = row;
    }
    above[b.len()]
}

/// Letter groups that could spell a consonant part or a vowel part.
pub(crate) struct Groups {
    pub(crate) onsets: Vec<String>,
    pub(crate) endings: Vec<String>,
}

impl Groups {
    pub(crate) fn seen_in(sources: &[Vec<String>], start: &Habits, times: usize) -> Self {
        let mut onsets: BTreeMap<String, usize> = BTreeMap::new();
        let mut endings: BTreeMap<String, usize> = BTreeMap::new();
        let vowel = |c: u8| b"aeiou".contains(&c);
        for line in sources.iter().flatten() {
            for word in line
                .to_lowercase()
                .split(|c: char| !c.is_ascii_alphabetic())
            {
                let w = word.as_bytes();
                for i in 0..w.len() {
                    if vowel(w[i]) || (i > 0 && !vowel(w[i - 1])) {
                        continue;
                    }
                    // Consonants between vowels can belong to either side.
                    let run = w[i..].iter().position(|&c| vowel(c)).unwrap_or(w.len() - i);
                    for from in i..i + run {
                        if i + run - from <= 4 {
                            *onsets.entry(word[from..i + run].to_owned()).or_default() += 1;
                        }
                    }
                }
                for i in 0..w.len() {
                    if !vowel(w[i]) || (i > 0 && vowel(w[i - 1])) {
                        continue;
                    }
                    let rest = &w[i..];
                    let vowels = rest
                        .iter()
                        .position(|&c| !vowel(c) && c != b'y')
                        .unwrap_or(rest.len());
                    let tail = rest[vowels..].iter().position(|&c| vowel(c));
                    let consonants = tail.unwrap_or(rest.len() - vowels);
                    if vowels > 3 {
                        continue;
                    }
                    for more in 0..=consonants.min(3) {
                        let end = i + vowels + more;
                        *endings.entry(word[i..end].to_owned()).or_default() += 1;
                        // A final "e" can be silent, as in "ote".
                        if more > 0 && w.get(end) == Some(&b'e') {
                            *endings.entry(word[i..=end].to_owned()).or_default() += 1;
                        }
                    }
                }
            }
        }
        let mut groups = start.groups();
        for (known, seen) in [(&mut groups.onsets, onsets), (&mut groups.endings, endings)] {
            known.extend(seen.into_iter().filter(|x| x.1 >= times).map(|x| x.0));
            known.sort();
            known.dedup();
        }
        groups
    }
}
