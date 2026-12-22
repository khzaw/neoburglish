//! Merges the downloaded word lists into one compact model file.
//!
//! Usage: build-model <raw data dir> <customary.tsv> <output file>

use neoburglish::normalize::{is_burmese, normalize};
use neoburglish::{Model, model::Word, spelling};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::{env, error::Error, fs, path::Path};

/// Words seen fewer times than this are mostly segmentation noise.
const MIN_WORD: u64 = 3;
const MIN_PAIR: u64 = 5;
const MIN_SYLLABLE: u64 = 5;
/// Words with a customary spelling are common even if the counts miss them.
const MIN_CUSTOMARY: u64 = 500;

fn is_word(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| is_burmese(c) && !('\u{1040}'..='\u{104B}').contains(&c))
}

fn ln_ratio(n: u64, total: u64) -> f32 {
    (n as f64 / total as f64).ln() as f32
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [raw, customary, output] = args.as_slice() else {
        return Err("usage: build-model <raw data dir> <customary.tsv> <output file>".into());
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
        for s in spelling::syllables(w).into_iter().flatten() {
            *syllables.entry(s).or_default() += n;
        }
    }
    let syllable_total: u64 = syllables.values().sum();
    syllables.retain(|_, n| *n >= MIN_SYLLABLE);

    let mut sounds: HashMap<String, Vec<String>> = HashMap::new();
    for line in fs::read_to_string(raw.join("myg2p.txt"))?.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if let [_, word, _, sound, ..] = f[..] {
            let word = normalize(word.trim());
            let sound: Vec<String> = sound.split_whitespace().map(str::to_owned).collect();
            let readable = !sound.is_empty()
                && sound
                    .iter()
                    .all(|s| s.is_ascii() && spelling::spellings(s).is_some());
            if is_word(&word) && readable {
                sounds.entry(word).or_insert(sound);
            }
        }
    }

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

    // Dictionary words missing from the counts are real but rare.
    let mut keep: BTreeMap<String, u64> = BTreeMap::new();
    for (w, &n) in &counts {
        let usable = spelling::syllables(w).is_some() || sounds.contains_key(w);
        if usable && (n >= MIN_WORD || sounds.contains_key(w)) {
            keep.insert(w.clone(), n);
        }
    }
    for w in sounds.keys() {
        keep.entry(w.clone()).or_insert(1);
    }
    for w in custom_words {
        let n = keep.entry(w.clone()).or_insert(1);
        *n = (*n).max(MIN_CUSTOMARY);
    }

    let ids: HashMap<&String, u32> = keep.keys().zip(0..).collect();
    let words: Vec<Word> = keep
        .iter()
        .map(|(w, &n)| Word {
            text: w.clone(),
            logp: ln_ratio(n, total),
            sound: sounds.remove(w).unwrap_or_default(),
        })
        .collect();

    let mut pair_counts: BTreeMap<(u32, u32), u64> = BTreeMap::new();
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
        if let (Some(&a), Some(&b)) = (ids.get(&normalize(a)), ids.get(&normalize(b))) {
            *pair_counts.entry((a, b)).or_default() += n.trim().parse::<u64>()?;
        }
    }
    let by_id: Vec<u64> = keep.values().copied().collect();
    let pairs = pair_counts
        .into_iter()
        .filter(|&(_, n)| n >= MIN_PAIR)
        .map(|((a, b), n)| (a, b, ln_ratio(n.min(by_id[a as usize]), by_id[a as usize])))
        .collect();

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
