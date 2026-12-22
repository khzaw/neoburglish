//! Merges the downloaded word lists into one compact model file.
//!
//! Usage: build-model <raw data dir> <customary.tsv> <names.tsv> <output file>

use neoburglish::normalize::{is_burmese, normalize};
use neoburglish::{Model, model::EDGE, model::Word, sound};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::{env, error::Error, fs, path::Path};

/// Words seen fewer times than this are mostly segmentation noise.
const MIN_WORD: u64 = 3;
/// Taken off every pair count, to leave room for pairs never seen.
const DISCOUNT: f64 = 0.7;
/// Pairs are listed only if they add this much to what the single words say:
/// count times the gain in ln probability.
const MIN_GAIN: f64 = 10.0;
/// Chance that the next word starts a name, for each kind of name.
const NAMES: f64 = 0.1;
const MIN_SYLLABLE: u64 = 5;
/// Words with a customary spelling are common even if the counts miss them.
const MIN_CUSTOMARY: u64 = 500;

/// (first word, second word, ln P(second | first))
type Pairs = Vec<(u32, u32, f32)>;

fn is_word(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| is_burmese(c) && !('\u{1040}'..='\u{104B}').contains(&c))
}

fn ln_ratio(n: u64, total: u64) -> f32 {
    (n as f64 / total as f64).ln() as f32
}

/// ln P(second | first) for the pairs worth listing, and for every first word
/// the ln of the chance left over for the rest.
fn follow(counts: &BTreeMap<(u32, u32), u64>, alone: &[u64], total: u64) -> (Pairs, Vec<f32>) {
    let mut from = vec![(0u64, 0u64); alone.len()];
    for (&(a, _), &n) in counts {
        from[a as usize].0 += n;
        from[a as usize].1 += 1;
    }
    let alone: Vec<f64> = alone.iter().map(|&n| n as f64 / total as f64).collect();
    let mut left = vec![(1.0f64, 1.0f64); alone.len()];
    let mut pairs = Vec::new();
    for (&(a, b), &n) in counts {
        let (sum, kinds) = from[a as usize];
        let (n, sum) = (n as f64, sum as f64);
        let unseen = (DISCOUNT * kinds as f64 / sum).min(0.9);
        let p = (n - DISCOUNT).max(0.0) / sum + unseen * alone[b as usize];
        let gain = n * (p / (unseen * alone[b as usize])).ln();
        if p == 0.0 || (b != 0 && gain < MIN_GAIN) {
            continue;
        }
        left[a as usize].0 -= p;
        left[a as usize].1 -= alone[b as usize];
        pairs.push((a, b, p.ln() as f32));
    }
    let rest = left
        .iter()
        .map(|&(p, q)| (p.max(1e-3) / q.max(1e-3)).min(1.0).ln() as f32)
        .collect();
    (pairs, rest)
}

/// Adds the words of names as entries of their own, next to the everyday ones.
/// A name word is mostly followed by the rest of the name, whatever the same
/// word does in a sentence.
fn add_names(
    mut words: Vec<Word>,
    mut pairs: Pairs,
    table: &str,
) -> Result<(Vec<Word>, Pairs), Box<dyn Error>> {
    let mut kinds: BTreeMap<&str, BTreeMap<(&str, &str), u64>> = BTreeMap::new();
    for (i, line) in table.lines().enumerate() {
        let [kind, a, b, n] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(format!("names, line {}: expected four columns", i + 1).into());
        };
        kinds.entry(kind).or_default().insert((a, b), n.parse()?);
    }
    for counts in kinds.values() {
        let mut ids: BTreeMap<&str, u32> = BTreeMap::from([(EDGE, 0)]);
        let mut alone = vec![0u64];
        for (&(a, b), &n) in counts {
            for (word, n) in [(a, 0), (b, if b == EDGE { 0 } else { n })] {
                let id = *ids.entry(word).or_insert(alone.len() as u32);
                alone.resize(alone.len().max(id as usize + 1), 0);
                alone[id as usize] += n;
            }
        }
        let total: u64 = alone.iter().sum();
        let counts: BTreeMap<(u32, u32), u64> = counts
            .iter()
            .map(|((a, b), n)| ((ids[a], ids[b]), *n))
            .collect();
        let (found, rest) = follow(&counts, &alone, total);
        let offset = words.len() as u32 - 1;
        let place = |id: u32| if id == 0 { 0 } else { id + offset };
        for (a, b, p) in found {
            let p = if a == 0 { p + NAMES.ln() as f32 } else { p };
            pairs.push((place(a), place(b), p));
        }
        let mut texts: Vec<(&str, u32)> = ids.into_iter().skip(1).collect();
        texts.sort_by_key(|x| x.1);
        words.extend(texts.into_iter().map(|(text, id)| Word {
            text: normalize(text),
            logp: ln_ratio(alone[id as usize].max(1), total) + NAMES.ln() as f32,
            rest: rest[id as usize],
        }));
    }
    pairs.sort_by_key(|x| (x.0, x.1));
    Ok((words, pairs))
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [raw, customary, names, output] = args.as_slice() else {
        return Err(
            "usage: build-model <raw data dir> <customary.tsv> <names.tsv> <output file>".into(),
        );
    };
    let raw = Path::new(raw);

    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for line in fs::read_to_string(raw.join("unigram-word.txt"))?.lines() {
        if let Some((w, n)) = line.split_once('\t') {
            let w = normalize(w);
            if is_word(&w) {
                *counts.entry(w).or_default() += n.trim().parse::<u64>()?;
            }
        }
    }
    let total: u64 = counts.values().sum();

    let mut syllables: BTreeMap<String, u64> = BTreeMap::new();
    for (w, n) in &counts {
        for s in sound::syllables(w).into_iter().flatten() {
            *syllables.entry(s).or_default() += n;
        }
    }
    let syllable_total: u64 = syllables.values().sum();
    syllables.retain(|_, n| *n >= MIN_SYLLABLE);

    let mut custom: Vec<(String, String)> = Vec::new();
    for (i, line) in fs::read_to_string(customary)?.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (latin, text) = line
            .split_once('\t')
            .ok_or_else(|| format!("{customary}:{}: expected two columns", i + 1))?;
        if latin.is_empty() || !latin.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(format!(
                "{customary}:{}: {latin:?} must be lowercase letters only",
                i + 1
            )
            .into());
        }
        custom.push((latin.to_owned(), normalize(text)));
    }
    let custom_words: HashSet<&String> = custom.iter().map(|(_, w)| w).collect();

    let mut keep: BTreeMap<String, u64> = counts
        .iter()
        .filter(|(w, n)| **n >= MIN_WORD && sound::syllables(w).is_some())
        .map(|(w, n)| (w.clone(), *n))
        .collect();
    for w in custom_words {
        let n = keep.entry(w.clone()).or_insert(1);
        *n = (*n).max(MIN_CUSTOMARY);
    }

    keep.insert(EDGE.to_owned(), 0);
    let ids: HashMap<String, u32> = keep.keys().cloned().zip(0..).collect();
    let id = |w: &str| match w {
        "။" => Some(0),
        _ => ids.get(&normalize(w)).copied(),
    };
    let mut pair_counts: BTreeMap<(u32, u32), u64> = BTreeMap::new();
    // How often each word was followed by, and preceded by, anything at all.
    let mut before = vec![0u64; keep.len()];
    let mut after = vec![0u64; keep.len()];
    for line in fs::read_to_string(raw.join("bigram-word.txt"))?.lines() {
        // ('first', 'second')<tab>count
        let Some((pair, n)) = line.split_once('\t') else {
            continue;
        };
        let Some((a, b)) = pair
            .trim_start_matches("('")
            .trim_end_matches("')")
            .split_once("', '")
        else {
            continue;
        };
        let n = n.trim().parse::<u64>()?;
        let (a, b) = (id(a), id(b));
        if let Some(a) = a {
            before[a as usize] += n;
        }
        if let Some(b) = b {
            after[b as usize] += n;
        }
        if let (Some(a), Some(b)) = (a, b) {
            *pair_counts.entry((a, b)).or_default() += n;
        }
    }
    // Each line of the source is a sentence, so a word with nothing before or
    // after it stands at an edge.
    for (i, (w, &n)) in keep.iter().enumerate().skip(1) {
        let n = counts.get(w).copied().unwrap_or(n);
        for (pair, inside) in [((0, i as u32), after[i]), ((i as u32, 0), before[i])] {
            *pair_counts.entry(pair).or_default() += n.saturating_sub(inside);
        }
    }
    pair_counts.retain(|_, n| *n > 0);
    let ends = pair_counts.iter().filter(|x| x.0.1 == 0).map(|x| x.1).sum();
    keep.insert(EDGE.to_owned(), ends);
    let alone: Vec<u64> = keep.values().copied().collect();
    let (pairs, rest) = follow(&pair_counts, &alone, total);
    let words: Vec<Word> = keep
        .iter()
        .zip(rest)
        .map(|((w, &n), rest)| Word {
            text: w.clone(),
            logp: ln_ratio(n.max(1), total),
            rest,
        })
        .collect();

    let names = fs::read_to_string(names)?;
    let (words, pairs) = add_names(words, pairs, &names)?;
    let ids: HashMap<&String, u32> = words.iter().map(|w| &w.text).zip(0..).collect();
    let model = Model {
        customary: custom
            .iter()
            .map(|(latin, w)| (latin.clone(), ids[w]))
            .collect(),
        syllables: syllables
            .into_iter()
            .map(|(s, n)| (s, ln_ratio(n, syllable_total)))
            .collect(),
        words,
        pairs,
    };
    let bytes = model.to_bytes();
    fs::write(output, &bytes)?;
    println!(
        "{output}: {} words, {} word pairs, {} syllables, {} customary spellings, {:.2} MB",
        model.words.len(),
        model.pairs.len(),
        model.syllables.len(),
        model.customary.len(),
        bytes.len() as f64 / 1e6
    );
    Ok(())
}
