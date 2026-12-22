//! Finds the best Burmese readings of a Latin string.
//!
//! For each position the decoder finds the syllables that could start there,
//! follows them through a trie of known words, and keeps the best-scoring
//! partial sentences. Nothing is committed until the whole input is read, so an
//! early wrong split can't block a better one.

use crate::model::Model;
use crate::spelling::{self, Cost};
use std::collections::HashMap;
use std::ops::Range;

/// Partial sentences kept at each position.
const BEAM: usize = 48;
/// Longest Latin spelling of one syllable.
const MAX_SPELLING: usize = 10;
/// Share of a word's probability taken from the word before it.
const CONTEXT: f32 = 0.7;
/// Cost of using a syllable that isn't part of a known word.
const UNKNOWN: f32 = 6.0;
/// Advantage of a customary spelling, such as "kyat", over a regular reading.
const CUSTOMARY: f32 = 3.0;
/// Cost of a space in the middle of a word, as in "min ga lar par".
const INNER_SPACE: f32 = 0.3;
/// Cost of leaving a Latin word as typed: fixed part and per letter.
const KEEP_LATIN: (f32, f32) = (14.0, 1.5);

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Use word frequency, context and the word list. Off leaves only the
    /// spelling rules, which is useful for seeing what the data contributes.
    pub language_data: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            language_data: true,
        }
    }
}

/// One word of a suggestion and the part of the input it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub source: Range<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub text: String,
    pub segments: Vec<Segment>,
    /// Higher is better. Only comparable between readings of the same input.
    pub score: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Token {
    Word(u32),
    Syllable(u32),
    Latin,
}

/// One way to read a stretch of letters as a syllable.
#[derive(Clone, Copy)]
struct Match {
    unit: u32,
    cost: Cost,
    /// The syllable is shrunk, so the word has to go on after it.
    shrunk: bool,
}

#[derive(Clone, Copy)]
struct Hyp {
    score: f32,
    token: Token,
    start: usize,
    /// (position, index) of the hypothesis this one extends.
    prev: Option<(usize, usize)>,
    text_hash: u64,
}

pub struct Engine {
    model: Model,
    options: Options,
    /// Latin spelling -> syllable units it can stand for.
    by_spelling: HashMap<String, Vec<Match>>,
    /// (trie node, syllable unit) -> trie node.
    trie: HashMap<(u32, u32), u32>,
    /// Words ending at each trie node.
    word_ends: Vec<Vec<u32>>,
    /// Syllable unit -> index into `model.syllables`.
    unit_syllable: Vec<Option<u32>>,
    customary: HashMap<String, Vec<u32>>,
    longest_customary: usize,
}

impl Engine {
    pub fn new(model: Model) -> Self {
        Self::with_options(model, Options::default())
    }

    pub fn with_options(model: Model, options: Options) -> Self {
        let mut units: HashMap<String, u32> = HashMap::new();
        let mut e = Engine {
            options,
            by_spelling: HashMap::new(),
            trie: HashMap::new(),
            word_ends: vec![Vec::new()],
            unit_syllable: Vec::new(),
            customary: HashMap::new(),
            longest_customary: 0,
            model: Model::default(),
        };
        for (i, (s, _)) in model.syllables.iter().enumerate() {
            if let Some(u) = e.unit(&mut units, s) {
                e.unit_syllable[u as usize] = Some(i as u32);
            }
        }
        for (id, w) in model.words.iter().enumerate() {
            if let Some(path) = spelling::syllables(&w.text) {
                e.insert(&mut units, &path, id as u32);
            }
        }
        for (latin, id) in &model.customary {
            e.longest_customary = e.longest_customary.max(latin.len());
            e.customary.entry(latin.clone()).or_default().push(*id);
        }
        e.model = model;
        for (s, _) in &mut e.model.syllables {
            *s = spelling::display(s);
        }
        e
    }

    fn unit(&mut self, units: &mut HashMap<String, u32>, s: &str) -> Option<u32> {
        if let Some(&u) = units.get(s) {
            return Some(u);
        }
        let (full, shrunk) = (spelling::spellings(s)?, spelling::shrunk_spellings(s)?);
        let u = self.unit_syllable.len() as u32;
        self.unit_syllable.push(None);
        units.insert(s.to_owned(), u);
        for (options, shrunk) in [(full, false), (shrunk, true)] {
            for (latin, cost) in options {
                if latin.len() <= MAX_SPELLING {
                    self.by_spelling.entry(latin).or_default().push(Match {
                        unit: u,
                        cost,
                        shrunk,
                    });
                }
            }
        }
        Some(u)
    }

    fn insert(&mut self, units: &mut HashMap<String, u32>, path: &[String], word: u32) {
        let Some(path) = path
            .iter()
            .map(|s| self.unit(units, s))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let mut node = 0;
        for u in path {
            let fresh = self.word_ends.len() as u32;
            node = *self.trie.entry((node, u)).or_insert(fresh);
            if node == fresh {
                self.word_ends.push(Vec::new());
            }
        }
        let ends = &mut self.word_ends[node as usize];
        if !ends.contains(&word) {
            ends.push(word);
        }
    }

    /// The best readings of `input`, best first, with no repeated texts.
    pub fn suggest(&self, input: &str, limit: usize) -> Vec<Suggestion> {
        let mut results = vec![Suggestion {
            text: String::new(),
            segments: Vec::new(),
            score: 0.0,
        }];
        for chunk in chunks(input) {
            let options = if input.as_bytes()[chunk.start].is_ascii_alphabetic() {
                self.decode_run(input, chunk, limit)
            } else {
                let text = input[chunk.clone()].to_owned();
                vec![Suggestion {
                    segments: vec![Segment {
                        text: text.clone(),
                        source: chunk,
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

    /// Decodes a run of Latin letters and single spaces.
    fn decode_run(&self, input: &str, run: Range<usize>, limit: usize) -> Vec<Suggestion> {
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
        let spaced: Vec<bool> = (0..n).map(|i| i > 0 && at[i] != at[i - 1] + 1).collect();
        let word_end = |i: usize| (i + 1..n).find(|&j| spaced[j]).unwrap_or(n);

        let matches: Vec<Vec<(usize, Match)>> = (0..n)
            .map(|i| {
                let stop = word_end(i).min(i + MAX_SPELLING);
                (i + 1..=stop)
                    .filter_map(|j| self.by_spelling.get(&letters[i..j]).map(|v| (j, v)))
                    .flat_map(|(j, v)| v.iter().map(move |&m| (j, m)))
                    .collect()
            })
            .collect();

        let mut chart: Vec<Vec<Hyp>> = vec![Vec::new(); n + 1];
        for i in 0..n {
            prune(&mut chart[i]);
            if i > 0 && chart[i].is_empty() {
                continue;
            }
            let arcs = self.arcs(&letters, i, &matches, &spaced, word_end(i));
            for (token, end, cost) in arcs {
                let mut push = |score: f32, prev: Option<(usize, usize)>, hash: u64| {
                    chart[end].push(Hyp {
                        score,
                        token,
                        start: i,
                        prev,
                        text_hash: self.extend_hash(hash, token, &letters[i..end]),
                    });
                };
                if i == 0 {
                    push(
                        self.language_score(None, token) - cost,
                        None,
                        0xcbf2_9ce4_8422_2325,
                    );
                } else {
                    let from: Vec<(usize, Hyp)> = chart[i].iter().copied().enumerate().collect();
                    for (k, h) in from {
                        let score = h.score + self.language_score(Some(h.token), token) - cost;
                        chart[end].push(Hyp {
                            score,
                            token,
                            start: i,
                            prev: Some((i, k)),
                            text_hash: self.extend_hash(h.text_hash, token, &letters[i..end]),
                        });
                    }
                }
                if chart[end].len() > 4096 {
                    prune(&mut chart[end]);
                }
            }
        }
        prune(&mut chart[n]);

        let mut out: Vec<Suggestion> = Vec::new();
        for h in &chart[n] {
            let s = self.trace(input, &at, &chart, *h);
            if !out.iter().any(|o| o.text == s.text) {
                out.push(s);
            }
            if out.len() == limit {
                break;
            }
        }
        out
    }

    /// Everything that can start at `start`: words, loose syllables, or the
    /// Latin word left as it is.
    fn arcs(
        &self,
        letters: &str,
        start: usize,
        matches: &[Vec<(usize, Match)>],
        spaced: &[bool],
        latin_end: usize,
    ) -> Vec<(Token, usize, Cost)> {
        let mut best: HashMap<(Token, usize), Cost> = HashMap::new();
        let mut add = |t: Token, end: usize, c: Cost| {
            let slot = best.entry((t, end)).or_insert(c);
            *slot = slot.min(c);
        };
        for &(end, m) in &matches[start] {
            if let (Some(s), false) = (self.unit_syllable[m.unit as usize], m.shrunk) {
                add(Token::Syllable(s), end, m.cost);
            }
        }
        if self.options.language_data {
            let mut stack = vec![(0u32, start, 0.0f32)];
            while let Some((node, at, cost)) = stack.pop() {
                let gap = if at > start && spaced.get(at) == Some(&true) {
                    INNER_SPACE
                } else {
                    0.0
                };
                for &(end, m) in matches.get(at).map_or(&[][..], |v| v) {
                    if let Some(&next) = self.trie.get(&(node, m.unit)) {
                        let total = cost + m.cost + gap;
                        if !m.shrunk {
                            for &w in &self.word_ends[next as usize] {
                                add(Token::Word(w), end, total);
                            }
                        }
                        stack.push((next, end, total));
                    }
                }
            }
            for end in start + 1..=letters.len().min(start + self.longest_customary) {
                let gaps = (start + 1..end).filter(|&i| spaced[i]).count() as f32 * INNER_SPACE;
                for &w in self
                    .customary
                    .get(&letters[start..end])
                    .into_iter()
                    .flatten()
                {
                    add(Token::Word(w), end, gaps - CUSTOMARY);
                }
            }
            if start == 0 || spaced[start] {
                add(
                    Token::Latin,
                    latin_end,
                    KEEP_LATIN.0 + KEEP_LATIN.1 * (latin_end - start) as f32,
                );
            }
        }
        best.into_iter().map(|((t, e), c)| (t, e, c)).collect()
    }

    fn language_score(&self, prev: Option<Token>, token: Token) -> f32 {
        if !self.options.language_data {
            return 0.0;
        }
        match token {
            Token::Latin => 0.0,
            Token::Syllable(s) => self.model.syllables[s as usize].1 - UNKNOWN,
            Token::Word(w) => {
                let alone = self.model.words[w as usize].logp.exp();
                let together = match prev {
                    Some(Token::Word(p)) => self
                        .model
                        .pairs
                        .binary_search_by(|&(a, b, _)| (a, b).cmp(&(p, w)))
                        .map_or(0.0, |i| self.model.pairs[i].2.exp()),
                    _ => return alone.ln(),
                };
                (CONTEXT * together + (1.0 - CONTEXT) * alone).ln()
            }
        }
    }

    fn text<'a>(&'a self, token: Token, latin: &'a str) -> &'a str {
        match token {
            Token::Word(w) => &self.model.words[w as usize].text,
            Token::Syllable(s) => &self.model.syllables[s as usize].0,
            Token::Latin => latin,
        }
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
        let mut before: Option<(bool, usize)> = None;
        for (token, source) in tokens {
            let word = self.text(token, &input[source.clone()]).to_owned();
            // Burmese words run together, but Latin words keep their spaces.
            let latin = word.is_ascii();
            if before.is_some_and(|(prev, end)| end != source.start && (prev || latin)) {
                text.push(' ');
            }
            before = Some((latin, source.end));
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

/// Keeps the best hypotheses, one per (last word, text so far).
fn prune(hyps: &mut Vec<Hyp>) {
    hyps.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut seen = std::collections::HashSet::new();
    hyps.retain(|h| seen.insert((h.token, h.text_hash)));
    hyps.truncate(BEAM);
}

/// Splits input into runs of Latin words and everything else, which is copied.
fn chunks(input: &str) -> Vec<Range<usize>> {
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
