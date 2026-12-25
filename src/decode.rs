//! Finds the best Burmese readings of a Latin string.
//!
//! For each position the decoder finds the syllables that could start there,
//! follows them through a trie of known words, and keeps the best-scoring
//! partial sentences. Nothing is committed until the whole input is read, so an
//! early wrong split can't block a better one.

use crate::english::{self, English};
use crate::habits::Habits;
use crate::model::{EDGE, Model, Word};
use crate::slips;
use crate::sound::{self, Ending, Onset, Sound};
use crate::spaces::Spaces;
use crate::spelling::{Cost, SHRINK};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

/// Partial sentences kept at each position.
const BEAM: usize = 48;
/// Partial sentences this much worse than the best one are dropped.
const MARGIN: f32 = 14.0;
/// Words and syllables considered at each position.
const ARCS: usize = 120;
/// Longest Latin spelling of a consonant part and of a vowel part.
const MAX_ONSET: usize = 5;
const MAX_ENDING: usize = 7;
/// Most a spelling may cost: fixed part and per letter. Any single part may be
/// very unusual as long as the word as a whole stays readable.
const BUDGET: (Cost, Cost) = (6.0, 1.2);
/// Typical cost of a letter, for comparing words of different lengths.
const ALLOWANCE: Cost = 2.6;
/// Words that cost this much more than typical ones are not looked at.
const HOPELESS: Cost = 10.0;
/// Cost of a slip of the finger.
const SLIP: Cost = 6.0;
/// Weight of the word counts against the spelling.
const WORDS: f32 = 0.8;
/// Cost of using a syllable that isn't part of a known word.
const UNKNOWN: f32 = 6.0;
/// Advantage of a customary spelling, such as "kyat", over a regular reading.
const CUSTOMARY: f32 = 3.0;
/// Least score of a word that the writer has chosen for the same letters after
/// the same word before.
const CHOSEN: f32 = -1.0;
/// Cost of a space in the middle of a word, as in "min ga lar par".
const INNER_SPACE: f32 = 0.3;
/// Most that leaving a word as typed may cost: fixed part and per letter.
const KEEP_LATIN: (f32, f32) = (14.0, 1.5);
/// Cost of leaving an English word as typed, on top of how rare it is. Most
/// words of a message are Burmese.
const SWITCH: Cost = 4.0;
/// Advantage of an English word right after another one.
const STAY: f32 = 5.0;
/// Taken off the cost of an English word that the writer has left as typed
/// somewhere else.
const KEPT: Cost = 2.0;
/// Cost of writing a borrowed word in Burmese, on top of leaving it in English.
const BORROW: Cost = 1.5;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Use word frequency, context and the word list. Off leaves only the
    /// spelling rules, which is useful for seeing what the data contributes.
    pub language_data: bool,
    /// Allow for slips of the finger, such as a missing or doubled letter.
    pub slips: bool,
    /// Put spaces between phrases. Off runs all Burmese words together.
    pub spaces: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            language_data: true,
            slips: true,
            spaces: true,
        }
    }
}

/// One word of a suggestion and the part of the input it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub source: Range<usize>,
}

/// A word that the writer chose over the engine's own reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The Burmese word before it, `IN_ENGLISH` if that one was left as typed, or
    /// empty if there was none.
    pub before: String,
    /// What was typed for it, in lowercase letters only.
    pub latin: String,
    /// The Burmese word, or anything in Latin letters to leave it as typed.
    pub text: String,
}

/// Stands for any word left in English before a `Choice`.
pub const IN_ENGLISH: &str = "en";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suggestion {
    pub text: String,
    pub segments: Vec<Segment>,
    /// Higher is better. Only comparable between readings of the same input.
    pub score: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Token {
    Word(u32),
    Syllable(u32),
    /// An entry of `Engine::chosen`.
    Chosen(u32),
    Latin,
}

/// What the writer has chosen for some letters.
struct Chosen {
    token: Token,
    /// The words before it when it was chosen.
    after: Vec<String>,
    /// Whether it holds after any other word too.
    always: bool,
    /// What it costs where it doesn't hold.
    cost: Cost,
}

/// One way to read the letters from some position up to `end` as a sound.
#[derive(Clone, Copy)]
struct Match {
    sound: u32,
    end: usize,
    cost: Cost,
}

#[derive(Clone, Copy)]
struct Arc {
    token: Token,
    end: usize,
    cost: Cost,
}

#[derive(Clone, Copy)]
pub(crate) struct Hyp {
    pub(crate) score: f32,
    pub(crate) token: Token,
    pub(crate) start: usize,
    pub(crate) cost: Cost,
    /// (position, index) of the hypothesis this one extends.
    pub(crate) prev: Option<(usize, usize)>,
    text_hash: u64,
}

/// Everything found out about a run of Latin letters.
pub(crate) struct Run {
    pub(crate) letters: String,
    /// Where each letter is in the input.
    pub(crate) at: Vec<usize>,
    /// The sentence edge, if the run starts or ends at one.
    pub(crate) starts: Option<Token>,
    pub(crate) ends: Option<Token>,
    /// The best partial sentences ending at each letter.
    pub(crate) chart: Vec<Vec<Hyp>>,
}

/// A point in the trie of known words, reached by a sequence of sounds.
#[derive(Default)]
struct Node {
    /// (sound, node), sorted.
    next: Vec<(u32, u32)>,
    words: Vec<u32>,
    /// ln chance of the most common word here or further on.
    best: f32,
}

pub struct Engine {
    model: Model,
    habits: Habits,
    options: Options,
    /// Latin spelling -> parts of a sound. A sound's number is the sum of its
    /// two parts, and the shrunk ending is 0.
    onsets: HashMap<String, Vec<(u32, Cost)>>,
    endings: HashMap<String, Vec<(u32, Cost)>>,
    ending_count: u32,
    /// Whether any word or syllable has this sound.
    used: Vec<bool>,
    trie: Vec<Node>,
    /// Sound -> syllables written that way, for words not in the list.
    syllables: HashMap<u32, Vec<u32>>,
    /// Word -> where its pairs start in `model.pairs`.
    pairs_from: Vec<u32>,
    customary: HashMap<String, Vec<u32>>,
    english: English,
    /// English word -> how it is written in Burmese, which is as good.
    borrowed: HashMap<String, Vec<u32>>,
    chosen: Vec<Chosen>,
    /// Latin spelling -> the words in `chosen` that were typed that way.
    chosen_for: HashMap<String, Vec<u32>>,
    /// Letters in the longest spelling in `customary` and `chosen_for`.
    longest: usize,
    /// The word that stands for the start and end of a sentence.
    edge: Option<Token>,
    spaces: Spaces,
    /// The first of the entries for words in names, which come last.
    names: u32,
}

impl Engine {
    pub fn new(model: Model) -> Self {
        Self::with_habits(model, Habits::learned(), Options::default())
    }

    pub fn with_habits(mut model: Model, habits: Habits, options: Options) -> Self {
        let (onsets, endings) = numbers();
        let number = |s: &Sound| onsets[&s.onset] + endings[&s.ending];

        let mut used = vec![false; onsets.len() * endings.len()];
        let fresh_node = || Node {
            best: f32::NEG_INFINITY,
            ..Node::default()
        };
        let mut trie = vec![fresh_node()];
        for (id, w) in model.words.iter().enumerate() {
            let Some(sounds) = sound::sounds(&w.text) else {
                continue;
            };
            let mut node = 0;
            for s in &sounds {
                let n = number(s);
                used[n as usize] = true;
                used[onsets[&s.onset] as usize] = true;
                let next: &Vec<(u32, u32)> = &trie[node].next;
                node = match next.binary_search_by_key(&n, |x| x.0) {
                    Ok(i) => next[i].1 as usize,
                    Err(i) => {
                        let fresh = trie.len();
                        trie[node].next.insert(i, (n, fresh as u32));
                        trie.push(fresh_node());
                        fresh
                    }
                };
                trie[node].best = trie[node].best.max(w.logp);
            }
            trie[node].words.push(id as u32);
        }
        let mut syllables: HashMap<u32, Vec<u32>> = HashMap::new();
        for (i, (text, _)) in model.syllables.iter_mut().enumerate() {
            if let Some(s) = Sound::parse(text) {
                used[number(&s) as usize] = true;
                syllables.entry(number(&s)).or_default().push(i as u32);
            }
            *text = sound::display(text);
        }

        let english = English::listed();
        let mut customary: HashMap<String, Vec<u32>> = HashMap::new();
        let mut borrowed: HashMap<String, Vec<u32>> = HashMap::new();
        for (latin, id) in &model.customary {
            let is_borrowed =
                english.cost(latin).is_some() && !is_latin(&model.words[*id as usize].text);
            let list = if is_borrowed {
                &mut borrowed
            } else {
                &mut customary
            };
            list.entry(latin.clone()).or_default().push(*id);
        }
        let mut pairs_from = vec![0u32; model.words.len() + 1];
        for &(first, _, _) in &model.pairs {
            pairs_from[first as usize + 1] += 1;
        }
        for i in 1..pairs_from.len() {
            pairs_from[i] += pairs_from[i - 1];
        }
        let sorted = |w: &[Word]| w[0].text < w[1].text;
        let everyday = model.words.windows(2).take_while(|w| sorted(w)).count() + 1;
        let mut engine = Self {
            onsets: HashMap::new(),
            endings: HashMap::new(),
            ending_count: endings.len() as u32,
            used,
            trie,
            syllables,
            pairs_from,
            customary,
            english,
            borrowed,
            chosen: Vec::new(),
            chosen_for: HashMap::new(),
            longest: 0,
            edge: (model.words.first())
                .filter(|w| w.text == EDGE)
                .map(|_| Token::Word(0)),
            spaces: Spaces::learned(),
            names: everyday as u32,
            model,
            habits: Habits::default(),
            options,
        };
        engine.set_habits(habits);
        engine.set_choices(&[]);
        engine
    }

    /// Changes how the engine expects people to spell.
    pub fn set_habits(&mut self, habits: Habits) {
        let (onsets, endings) = numbers();
        let mut by_onset: HashMap<String, Vec<(u32, Cost)>> = HashMap::new();
        for (o, spellings) in &habits.onsets {
            for (latin, cost) in spellings {
                let slot = by_onset.entry(latin.clone()).or_default();
                slot.push((onsets[o], *cost));
            }
        }
        let mut by_ending: HashMap<String, Vec<(u32, Cost)>> = HashMap::new();
        for (e, spellings) in &habits.endings {
            let shrink = if *e == Ending::SHRUNK { SHRINK } else { 0.0 };
            for (latin, cost) in spellings {
                let slot = by_ending.entry(latin.clone()).or_default();
                slot.push((endings[e], cost + shrink));
            }
        }
        for list in by_onset.values_mut().chain(by_ending.values_mut()) {
            list.sort_by(|a, b| a.1.total_cmp(&b.1));
        }
        self.onsets = by_onset;
        self.endings = by_ending;
        self.habits = habits;
    }

    /// Changes which words the writer is known to have chosen, latest last. The
    /// engine then reads the same letters that way after the same word, and more
    /// readily anywhere else.
    ///
    /// Some hold everywhere, until a later choice: whether a borrowed word is
    /// written in English or in Burmese, as it means the same, and leaving a word
    /// as typed that isn't English, as it is probably a name.
    pub fn set_choices(&mut self, choices: &[Choice]) {
        let mut tokens: HashMap<&str, Vec<Token>> =
            choices.iter().map(|c| (c.text.as_str(), vec![])).collect();
        // Names have entries of their own, so one text can be two words.
        for (i, word) in (0..).zip(&self.model.words) {
            if let Some(found) = tokens.get_mut(word.text.as_str()) {
                found.push(Token::Word(i));
            }
        }
        for (i, (text, _)) in (0..).zip(&self.model.syllables) {
            if let Some(found) = tokens.get_mut(text.as_str()).filter(|x| x.is_empty()) {
                found.push(Token::Syllable(i));
            }
        }
        self.chosen.clear();
        self.chosen_for.clear();
        let mut settled: HashSet<&str> = HashSet::new();
        for choice in choices.iter().rev() {
            let latin = choice.latin.as_str();
            let as_typed = is_latin(&choice.text);
            let is_latest = !self.chosen_for.contains_key(latin);
            let always = if let Some(words) = self.borrowed.get(latin) {
                let is_it = |&w: &u32| self.model.words[w as usize].text == choice.text;
                as_typed || words.iter().any(is_it)
            } else {
                as_typed && is_latest && self.english.cost(latin).is_none()
            };
            if always && !settled.insert(latin) {
                continue;
            }
            let cost = match as_typed {
                true => self.latin_cost(latin) - KEPT,
                false => 0.0,
            };
            let known = self.chosen_for.entry(choice.latin.clone()).or_default();
            let found = if as_typed {
                &vec![Token::Latin]
            } else {
                &tokens[choice.text.as_str()]
            };
            for &token in found {
                let same = |&&i: &&u32| self.chosen[i as usize].token == token;
                if let Some(&i) = known.iter().find(same) {
                    self.chosen[i as usize].after.push(choice.before.clone());
                } else {
                    known.push(self.chosen.len() as u32);
                    self.chosen.push(Chosen {
                        token,
                        after: vec![choice.before.clone()],
                        always,
                        cost,
                    });
                }
            }
        }
        let spellings = self.customary.keys().chain(self.chosen_for.keys());
        self.longest = spellings.map(String::len).max().unwrap_or(0);
    }

    pub fn options(&self) -> Options {
        self.options
    }

    pub fn set_options(&mut self, options: Options) {
        self.options = options;
    }

    pub fn habits(&self) -> &Habits {
        &self.habits
    }

    /// Whether `latin` is a fixed way to write `word`, whatever its sound.
    pub fn is_customary(&self, latin: &str, word: &str) -> bool {
        self.customary.get(latin).is_some_and(|ids| {
            ids.iter()
                .any(|&w| self.model.words[w as usize].text == word)
        })
    }

    /// The best readings of `input`, best first, with no repeated texts.
    pub fn suggest(&self, input: &str, limit: usize) -> Vec<Suggestion> {
        self.suggest_around(input, &[], limit)
    }

    /// The best readings of `input` that contain the words in `fixed`, which
    /// come from an earlier suggestion. The words around them are read again.
    pub fn suggest_around(&self, input: &str, fixed: &[Segment], limit: usize) -> Vec<Suggestion> {
        self.join(input, &self.parts(input, fixed), limit)
    }

    /// Reads each run of Latin letters. Everything else is `None`.
    pub(crate) fn parts(&self, input: &str, fixed: &[Segment]) -> Vec<(Range<usize>, Option<Run>)> {
        chunks(input)
            .into_iter()
            .map(|chunk| {
                let latin = input.as_bytes()[chunk.start].is_ascii_alphabetic();
                let run = latin.then(|| self.read_run(input, chunk.clone(), fixed));
                (chunk, run)
            })
            .collect()
    }

    /// The best ways to put the readings of all parts together.
    pub(crate) fn join(
        &self,
        input: &str,
        parts: &[(Range<usize>, Option<Run>)],
        limit: usize,
    ) -> Vec<Suggestion> {
        let mut results = vec![Suggestion::default()];
        for (chunk, run) in parts {
            let options = if let Some(run) = run {
                self.readings(input, run, limit)
            } else {
                let text = input[chunk.clone()].to_owned();
                vec![Suggestion {
                    segments: vec![Segment {
                        text: text.clone(),
                        source: chunk.clone(),
                    }],
                    text,
                    score: 0.0,
                }]
            };
            let mut next: Vec<Suggestion> = Vec::with_capacity(results.len() * options.len());
            for r in &results {
                for o in &options {
                    next.push(Suggestion {
                        text: format!("{}{}", r.text, o.text),
                        segments: r.segments.iter().chain(&o.segments).cloned().collect(),
                        score: r.score + o.score,
                    });
                }
            }
            next.sort_by(|a, b| b.score.total_cmp(&a.score));
            next.truncate(limit.max(1));
            results = next;
        }
        results.truncate(limit);
        results
    }

    /// Other readings for one segment, for changing a single word in place.
    pub fn alternatives(&self, input: &str, segment: &Segment, limit: usize) -> Vec<String> {
        let Some(latin) = input.get(segment.source.clone()) else {
            return Vec::new();
        };
        self.suggest(latin, limit + 1)
            .into_iter()
            .map(|s| s.text)
            .filter(|t| *t != segment.text)
            .take(limit)
            .collect()
    }

    /// The best readings of one run, with no repeated texts.
    fn readings(&self, input: &str, run: &Run, limit: usize) -> Vec<Suggestion> {
        let mut out: Vec<Suggestion> = Vec::new();
        for h in &run.chart[run.at.len()] {
            let s = self.trace(input, &run.at, &run.chart, *h);
            if !out.iter().any(|o| same_letters(o, &s)) {
                out.push(s);
            }
            if out.len() == limit {
                break;
            }
        }
        out
    }

    /// Finds the readings of a run of Latin letters and single spaces.
    fn read_run(&self, input: &str, run: Range<usize>, fixed: &[Segment]) -> Run {
        let mut letters = String::new();
        let mut at = Vec::new();
        for (i, c) in input[run.clone()].char_indices() {
            if c.is_ascii_alphabetic() {
                letters.push(c.to_ascii_lowercase());
                at.push(run.start + i);
            }
        }
        let n = letters.len();
        // Whether a space comes just before each letter.
        let spaced: Vec<bool> = (at.iter())
            .map(|&i| i > run.start && input.as_bytes()[i - 1] == b' ')
            .collect();
        let word_end = |i: usize| (i + 1..n).find(|&j| spaced[j]).unwrap_or(n);

        let word_ends: Vec<usize> = (0..n).map(word_end).collect();
        let matches = self.matches(&letters, &word_ends);
        let fixed_arcs = self.fixed_arcs(&at, fixed);

        let edge = |text: Option<char>| {
            let open = text.is_none_or(|c| matches!(c, '.' | '?' | '!' | '။' | '\n'));
            self.edge.filter(|_| open)
        };
        let starts = edge(input[..run.start].trim_end_matches(' ').chars().next_back());
        let ends = edge(input[run.end..].trim_start_matches(' ').chars().next());

        let mut chart: Vec<Vec<Hyp>> = vec![Vec::new(); n + 1];
        let mut best = vec![f32::NEG_INFINITY; n + 1];
        for i in 0..n {
            prune(&mut chart[i]);
            if i > 0 && chart[i].is_empty() {
                continue;
            }
            let arcs = match fixed_arcs.get(&i) {
                Some(arcs) => arcs.clone(),
                None => {
                    let stop = fixed_arcs.range(i..).next().map_or(n, |x| *x.0);
                    let end = word_ends[i];
                    let typed = &input[at[i]..=at[end - 1]];
                    let mut arcs = self.arcs(&letters, i, &matches, &spaced, (end, typed));
                    arcs.retain(|a| a.end <= stop);
                    arcs
                }
            };
            for arc in arcs {
                let latin = &letters[i..arc.end];
                let (done, open) = chart.split_at_mut(arc.end);
                let (open, best) = (&mut open[0], &mut best[arc.end]);
                let mut push = |before: Option<(usize, &Hyp)>| {
                    let (score, hash) = before.map_or((0.0, 0xcbf2_9ce4_8422_2325), |(_, h)| {
                        (h.score, h.text_hash)
                    });
                    let last = before.map_or(starts, |(_, h)| Some(h.token));
                    let score = score + self.language_score(last, arc.token) - arc.cost;
                    if score > *best - MARGIN {
                        *best = best.max(score);
                        open.push(Hyp {
                            score,
                            token: arc.token,
                            start: i,
                            cost: arc.cost,
                            prev: before.map(|(k, _)| (i, k)),
                            text_hash: self.extend_hash(hash, arc.token, latin),
                        });
                    }
                };
                if i == 0 {
                    push(None);
                } else {
                    done[i].iter().enumerate().for_each(|h| push(Some(h)));
                }
                if open.len() > 4096 {
                    prune(open);
                }
            }
        }
        if chart[n].is_empty() && !fixed_arcs.is_empty() {
            // The letters between the fixed words can't be read on their own.
            return self.read_run(input, run, &[]);
        }
        for h in &mut chart[n] {
            h.score += self.ending_score(h.token, ends);
        }
        prune(&mut chart[n]);
        Run {
            letters,
            at,
            starts,
            ends,
            chart,
        }
    }

    /// The only thing that may start at the first letter of each fixed word.
    fn fixed_arcs(&self, at: &[usize], fixed: &[Segment]) -> BTreeMap<usize, Vec<Arc>> {
        let mut out = BTreeMap::new();
        for word in fixed {
            let first = at.binary_search(&word.source.start);
            let last = at.binary_search(&word.source.end.wrapping_sub(1));
            let (Ok(first), Ok(last)) = (first, last) else {
                continue;
            };
            // Names have entries of their own, so one text can be two words.
            let words = (0..).zip(&self.model.words);
            let mut tokens: Vec<Token> = words
                .filter(|(_, w)| w.text == word.text)
                .map(|(i, _)| Token::Word(i))
                .collect();
            if tokens.is_empty() {
                let syllables = (0..).zip(&self.model.syllables);
                tokens.extend(
                    syllables
                        .filter(|(_, s)| s.0 == word.text)
                        .map(|(i, _)| Token::Syllable(i)),
                );
            }
            if tokens.is_empty() && is_latin(&word.text) {
                tokens.push(Token::Latin);
            }
            let arcs: Vec<Arc> = tokens
                .into_iter()
                .map(|token| Arc {
                    token,
                    end: last + 1,
                    cost: 0.0,
                })
                .collect();
            if first <= last && !arcs.is_empty() {
                out.insert(first, arcs);
            }
        }
        out
    }

    /// Every sound that could start at each position, sorted by sound.
    fn matches(&self, letters: &str, word_ends: &[usize]) -> Vec<Vec<Match>> {
        (0..letters.len())
            .map(|start| {
                let stop = word_ends[start].min(start + MAX_ONSET + MAX_ENDING);
                let typed = &letters[start..stop];
                let mut found = Vec::new();
                self.sounds(typed, budget, |sound, len, cost| {
                    found.push(Match {
                        sound,
                        end: start + len,
                        cost,
                    });
                });
                let slips = if self.options.slips {
                    slips::undo(typed, SLIP)
                } else {
                    vec![]
                };
                for meant in slips {
                    let typed = |len: usize| len.saturating_add_signed(meant.extra);
                    let most = |len| match typed(len) {
                        n if n > 0 && len >= meant.within => budget(n) - meant.cost,
                        _ => Cost::NEG_INFINITY,
                    };
                    self.sounds(&meant.letters, most, |sound, len, cost| {
                        found.push(Match {
                            sound,
                            end: start + typed(len),
                            cost: cost + meant.cost,
                        });
                    });
                }
                found.sort_unstable_by(|a, b| {
                    (a.sound, a.end)
                        .cmp(&(b.sound, b.end))
                        .then(a.cost.total_cmp(&b.cost))
                });
                found.dedup_by_key(|m| (m.sound, m.end));
                found
            })
            .collect()
    }

    /// Calls `each` with every sound spelled by the first letters, how many
    /// letters it takes, and its cost, which is at most `most` for that many.
    fn sounds(
        &self,
        letters: &str,
        most: impl Fn(usize) -> Cost,
        mut each: impl FnMut(u32, usize, Cost),
    ) {
        for middle in 0..=letters.len().min(MAX_ONSET) {
            let Some(onsets) = self.onsets.get(&letters[..middle]) else {
                continue;
            };
            for end in middle.max(1)..=letters.len().min(middle + MAX_ENDING) {
                let most = most(end);
                if onsets[0].1 > most {
                    continue;
                }
                let Some(endings) = self.endings.get(&letters[middle..end]) else {
                    continue;
                };
                for &(onset, a) in onsets {
                    if a + endings[0].1 > most {
                        break;
                    }
                    for &(ending, b) in endings {
                        if a + b > most {
                            break;
                        }
                        if self.used[(onset + ending) as usize] {
                            each(onset + ending, end, a + b);
                        }
                    }
                }
            }
        }
    }

    /// Everything that can start at `start`: words, loose syllables, or the
    /// Latin word left as it is. `latin` is where that ends and what was typed.
    fn arcs(
        &self,
        letters: &str,
        start: usize,
        matches: &[Vec<Match>],
        spaced: &[bool],
        latin: (usize, &str),
    ) -> Vec<Arc> {
        let mut out: Vec<Arc> = Vec::new();
        for m in &matches[start] {
            for &s in self.syllables.get(&m.sound).into_iter().flatten() {
                out.push(Arc {
                    token: Token::Syllable(s),
                    end: m.end,
                    cost: m.cost,
                });
            }
        }
        let whole = start == 0 || spaced[start];
        if self.options.language_data {
            self.words(start, matches, spaced, &mut out);
            for end in start + 1..=letters.len().min(start + self.longest) {
                let gaps = (start + 1..end).filter(|&i| spaced[i]).count() as f32 * INNER_SPACE;
                let words = self.customary.get(&letters[start..end]);
                out.extend(words.into_iter().flatten().map(|&w| Arc {
                    token: Token::Word(w),
                    end,
                    cost: gaps - CUSTOMARY,
                }));
                // However odd the spelling, it is how this writer spells it.
                let words = self.chosen_for.get(&letters[start..end]);
                let is_word = whole && end == latin.0;
                let fits = |&&i: &&u32| is_word || self.plain(Token::Chosen(i)) != Token::Latin;
                out.extend(words.into_iter().flatten().filter(fits).map(|&i| Arc {
                    token: Token::Chosen(i),
                    end,
                    cost: gaps,
                }));
            }
            if whole {
                out.push(Arc {
                    token: Token::Latin,
                    end: latin.0,
                    cost: self.latin_cost(latin.1),
                });
            }
        }
        out.sort_unstable_by(|a, b| {
            (a.token, a.end)
                .cmp(&(b.token, b.end))
                .then(a.cost.total_cmp(&b.cost))
        });
        out.dedup_by_key(|a| (a.token, a.end));
        if out.len() > ARCS {
            // Compare spans of different lengths by a rough allowance per
            // letter. Leaving the word as typed always stays possible, and so
            // does what the writer has chosen before.
            let key = |a: &Arc| match a.token {
                Token::Latin | Token::Chosen(_) => f32::NEG_INFINITY,
                t => a.cost - self.language_score(None, t) - ALLOWANCE * (a.end - start) as f32,
            };
            out.sort_by(|a, b| key(a).total_cmp(&key(b)));
            out.truncate(ARCS);
        }
        if self.options.language_data && whole {
            let borrowed = self.borrowed.get(&letters[start..latin.0]);
            for token in borrowed.into_iter().flatten().map(|&w| Token::Word(w)) {
                let cost = self.latin_cost(latin.1) + BORROW + self.language_score(None, token);
                match out
                    .iter_mut()
                    .find(|a| (a.token, a.end) == (token, latin.0))
                {
                    Some(arc) => arc.cost = arc.cost.min(cost),
                    None => out.push(Arc {
                        token,
                        end: latin.0,
                        cost,
                    }),
                }
            }
        }
        out
    }

    /// Cost of leaving a word as typed.
    fn latin_cost(&self, word: &str) -> Cost {
        let most = KEEP_LATIN.0 + KEEP_LATIN.1 * word.len() as Cost;
        let english = self.english.cost(word);
        english.map_or(most, |rare| most.min(SWITCH + rare))
    }

    /// Follows the sounds from `start` through the trie of known words.
    fn words(&self, start: usize, matches: &[Vec<Match>], spaced: &[bool], out: &mut Vec<Arc>) {
        // Every syllable uses at least one letter, so going position by
        // position reaches each (node, position) by its cheapest path first.
        let mut open: Vec<Vec<(u32, Cost)>> = vec![Vec::new(); matches.len() + 1];
        open[start].push((0, 0.0));
        for at in start..matches.len() {
            let mut here = std::mem::take(&mut open[at]);
            here.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            here.dedup_by_key(|x| x.0);
            let gap = if at > start && spaced[at] {
                INNER_SPACE
            } else {
                0.0
            };
            for (node, before) in here {
                let mut step = |next: u32, m: &Match, shrunk: bool| {
                    let cost = before + m.cost + gap;
                    let node = &self.trie[next as usize];
                    if cost > budget(m.end - start)
                        || cost - WORDS * node.best - ALLOWANCE * (m.end - start) as Cost > HOPELESS
                    {
                        return;
                    }
                    if !shrunk {
                        out.extend(node.words.iter().map(|&w| Arc {
                            token: Token::Word(w),
                            end: m.end,
                            cost,
                        }));
                    }
                    if !node.next.is_empty() {
                        open[m.end].push((next, cost));
                    }
                };
                let next = &self.trie[node as usize].next;
                if next.len() < matches[at].len() {
                    for &(sound, to) in next {
                        for m in with_sound(&matches[at], sound) {
                            step(to, m, false);
                        }
                        for m in with_sound(&matches[at], sound - sound % self.ending_count) {
                            step(to, m, true);
                        }
                    }
                } else {
                    for m in &matches[at] {
                        let shrunk = m.sound % self.ending_count == 0;
                        let width = if shrunk { self.ending_count } else { 1 };
                        let first = next.partition_point(|x| x.0 < m.sound);
                        for &(sound, to) in &next[first..] {
                            if sound >= m.sound + width {
                                break;
                            }
                            step(to, m, shrunk);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn language_score(&self, prev: Option<Token>, token: Token) -> f32 {
        if !self.options.language_data {
            return 0.0;
        }
        let prev = prev.map(|t| self.plain(t));
        match token {
            Token::Latin if prev == Some(Token::Latin) => STAY,
            Token::Latin => 0.0,
            Token::Chosen(i) => {
                let chosen = &self.chosen[i as usize];
                let score = self.language_score(prev, chosen.token) - chosen.cost;
                let before = match prev.map(|t| self.text(t, IN_ENGLISH)) {
                    Some(text) if is_latin(text) => IN_ENGLISH,
                    text => text.unwrap_or_default(),
                };
                if chosen.after.iter().any(|x| x == before) {
                    score.max(CHOSEN)
                } else if chosen.always {
                    score.max(2.0 * CHOSEN)
                } else {
                    score
                }
            }
            Token::Syllable(s) => WORDS * (self.model.syllables[s as usize].1 - UNKNOWN),
            Token::Word(w) => match prev {
                Some(Token::Word(p)) => WORDS * self.follows(p, w),
                _ => WORDS * self.model.words[w as usize].logp,
            },
        }
    }

    /// Score for the message ending after `last`.
    pub(crate) fn ending_score(&self, last: Token, ends: Option<Token>) -> f32 {
        match (self.plain(last), ends) {
            (Token::Word(w), Some(Token::Word(edge))) if self.options.language_data => {
                WORDS * self.follows(w, edge)
            }
            _ => 0.0,
        }
    }

    /// ln P(next word | previous word).
    fn follows(&self, prev: u32, next: u32) -> f32 {
        let from = self.pairs_from[prev as usize] as usize;
        let to = self.pairs_from[prev as usize + 1] as usize;
        let pairs = &self.model.pairs[from..to];
        match pairs.binary_search_by_key(&next, |x| x.1) {
            Ok(i) => pairs[i].2,
            Err(_) => self.model.words[prev as usize].rest + self.model.words[next as usize].logp,
        }
    }

    /// The entry in the language data for a word that was chosen.
    fn plain(&self, token: Token) -> Token {
        match token {
            Token::Chosen(i) => self.chosen[i as usize].token,
            other => other,
        }
    }

    pub(crate) fn text<'a>(&'a self, token: Token, latin: &'a str) -> &'a str {
        match token {
            Token::Chosen(i) => self.text(self.chosen[i as usize].token, latin),
            Token::Word(w) => &self.model.words[w as usize].text,
            Token::Syllable(s) => &self.model.syllables[s as usize].0,
            Token::Latin => latin,
        }
    }

    /// The text of a word, or its letters if it is a borrowed word in Burmese:
    /// both ways to write that are right.
    pub(crate) fn said<'a>(&'a self, token: Token, latin: &'a str) -> &'a str {
        let borrowed = self.borrowed.get(latin);
        match self.plain(token) {
            Token::Word(w) if borrowed.is_some_and(|words| words.contains(&w)) => latin,
            _ => self.text(token, latin),
        }
    }

    /// Whether a space goes between two Burmese words.
    fn spaced(&self, first: Token, second: Token) -> bool {
        // The parts of a name stay together, and so do those of an unknown word.
        let part = |t| match self.plain(t) {
            Token::Word(w) => w >= self.names,
            _ => true,
        };
        self.options.spaces
            && self.options.language_data
            && !(part(first) && part(second))
            && (self.spaces).between(self.text(first, ""), self.text(second, ""))
    }

    fn extend_hash(&self, hash: u64, token: Token, latin: &str) -> u64 {
        self.text(token, latin).bytes().fold(hash, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
    }

    fn trace(&self, input: &str, at: &[usize], chart: &[Vec<Hyp>], last: Hyp) -> Suggestion {
        let mut tokens = Vec::new();
        let (mut h, mut end) = (last, at.len());
        loop {
            tokens.push((h.token, at[h.start]..at[end - 1] + 1));
            match h.prev {
                Some((pos, k)) => (h, end) = (chart[pos][k], pos),
                None => break,
            }
        }
        tokens.reverse();
        let mut text = String::new();
        let mut segments = Vec::new();
        let mut before = None;
        for (token, source) in tokens {
            let word = self.text(token, &input[source.clone()]).to_owned();
            if let (Some(before), Some(last)) = (before, segments.last()) {
                let last: &Segment = last;
                // Latin words keep the spaces around them.
                let space = if is_latin(&last.text) || is_latin(&word) {
                    last.source.end != source.start
                } else {
                    self.spaced(before, token)
                };
                if space {
                    text.push(' ');
                }
            }
            before = Some(token);
            text.push_str(&word);
            segments.push(Segment { text: word, source });
        }
        Suggestion {
            text,
            segments,
            score: last.score,
        }
    }
}

/// Whether a word is in Latin letters.
fn is_latin(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_alphabetic())
}

/// Whether two readings differ only in their spaces.
fn same_letters(a: &Suggestion, b: &Suggestion) -> bool {
    let letters = |s: &Suggestion| s.text.replace(' ', "");
    letters(a) == letters(b)
}

/// A number for each part of a sound, so that the sum of two is unique.
fn numbers() -> (HashMap<Onset, u32>, HashMap<Ending, u32>) {
    let endings: HashMap<Ending, u32> = Ending::all().map(|(e, _)| e).zip(0..).collect();
    let width = endings.len() as u32;
    let onsets = Onset::all().zip((0..).map(|i| i * width)).collect();
    (onsets, endings)
}

/// The most that this many letters may cost.
fn budget(letters: usize) -> Cost {
    BUDGET.0 + BUDGET.1 * letters as Cost
}

/// The part of a sorted list that has this sound.
fn with_sound(matches: &[Match], sound: u32) -> &[Match] {
    let from = matches.partition_point(|m| m.sound < sound);
    let len = matches[from..].partition_point(|m| m.sound == sound);
    &matches[from..from + len]
}

/// Keeps the best hypotheses, one per (last word, text so far).
fn prune(hyps: &mut Vec<Hyp>) {
    hyps.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut seen = std::collections::HashSet::new();
    hyps.retain(|h| seen.insert((h.token, h.text_hash)));
    hyps.truncate(BEAM);
}

/// Splits input into runs of Latin words and everything else, which is copied.
pub(crate) fn chunks(input: &str) -> Vec<Range<usize>> {
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        if bytes[i].is_ascii_alphabetic() {
            while i < bytes.len() {
                if bytes[i].is_ascii_alphabetic() {
                    i += 1;
                } else if bytes[i] == b' ' && bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic)
                {
                    i += 2;
                } else if let Some(n) = english::apostrophe(&input[i..]) {
                    i += n;
                } else {
                    break;
                }
            }
        } else {
            while i < bytes.len() && !bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
        }
        out.push(start..i);
    }
    out
}
