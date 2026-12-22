//! Hand-written rules for how each Burmese sound gets typed in Latin letters.
//!
//! Every sound lists the spellings people plausibly use, each with a cost
//! (0 = the most natural spelling, higher = rarer).

use crate::sound::{Ending, Onset, Rime, Tone};
use std::collections::HashMap;

pub type Cost = f32;
type Options = &'static [(&'static str, Cost)];

/// Cost of an unstressed syllable shrinking, on top of how it is then spelled.
pub const SHRINK: Cost = 1.5;
/// Cost of a bare consonant typed for its inherent vowel, as in "k" for က.
const BARE: Cost = 3.5;

/// Spellings of a vowel part. People often mark tone without meaning to:
/// ူး is mostly "oo" but ူ is "u", and ိုး is mostly "oe" but ို is "o".
#[rustfmt::skip]
fn vowels(rime: Rime, tone: Tone) -> Options {
    use Rime::*;
    let heavy = tone == Tone::Heavy;
    match rime {
        Shrunk => &[("a", 0.0)],
        A => &[("a", 0.0), ("ah", 2.0), ("ar", 2.0), ("u", 3.0)],
        Ar => &[("ar", 0.0), ("a", 0.3), ("ah", 1.2), ("aa", 1.8), ("r", 3.0)],
        I if heavy => &[("i", 0.2), ("ee", 0.2), ("e", 1.8), ("y", 2.2), ("ie", 2.2)],
        I => &[("i", 0.0), ("ee", 1.0), ("e", 1.4), ("ei", 1.8), ("y", 2.2)],
        U if heavy => &[("oo", 0.1), ("u", 0.5), ("uu", 1.0), ("ue", 2.2)],
        U => &[("u", 0.0), ("oo", 1.2), ("uu", 1.8), ("ou", 2.5)],
        E if heavy => &[("ay", 0.1), ("aye", 0.2), ("e", 0.8), ("ae", 1.0), ("ey", 1.4), ("ei", 1.8)],
        E => &[("ay", 0.0), ("e", 0.4), ("ae", 1.0), ("ai", 1.4), ("ey", 1.4), ("ei", 1.4), ("aye", 1.6)],
        Eh => &[("e", 0.2), ("al", 0.3), ("ae", 0.6), ("eh", 0.6), ("el", 1.4), ("ay", 1.4), ("ai", 1.8), ("air", 2.4)],
        Aw => &[("aw", 0.0), ("o", 0.8), ("or", 1.0), ("au", 1.8), ("aww", 1.8)],
        O if heavy => &[("oe", 0.1), ("o", 0.4), ("oh", 1.4), ("ou", 1.4), ("oo", 2.2)],
        O => &[("o", 0.0), ("oh", 1.2), ("oe", 1.6), ("ou", 1.6), ("oo", 2.8)],
        Nya if tone == Tone::Creaky => &[("ae", 0.2), ("e", 0.4), ("i", 0.5), ("ay", 0.8), ("al", 1.0), ("ee", 1.2)],
        Nya => &[("i", 0.1), ("ee", 0.6), ("ay", 0.7), ("e", 0.7), ("ae", 1.0), ("al", 1.2), ("eh", 1.2), ("yi", 2.0)],
        An => &[("an", 0.0), ("am", 1.8), ("ang", 1.8), ("un", 1.8), ("ahn", 2.0)],
        Am => &[("an", 0.2), ("am", 0.3), ("un", 1.8)],
        Wan => &[("un", 0.0), ("an", 0.3), ("oon", 1.0)],
        In => &[("in", 0.0), ("ing", 1.4), ("yn", 2.0), ("yin", 2.5)],
        Un => &[("un", 0.0), ("oon", 0.8), ("wun", 0.8), ("on", 1.2), ("wan", 1.2), ("oun", 2.0)],
        Ein => &[("ein", 0.1), ("ain", 0.5), ("eain", 0.8), ("ane", 1.2), ("aein", 1.6), ("in", 2.4)],
        One => &[("one", 0.2), ("ohn", 0.3), ("on", 0.4), ("oun", 0.8), ("own", 1.2), ("oan", 1.2), ("un", 1.4), ("ong", 1.8), ("ohm", 2.0)],
        Aung => &[("aung", 0.0), ("aun", 1.2), ("oung", 1.2), ("ong", 1.6), ("awng", 1.6), ("oun", 1.8), ("on", 2.5)],
        Aing if heavy => &[("aing", 0.1), ("ai", 0.4), ("ine", 0.4), ("ain", 1.4), ("yne", 1.8), ("ing", 2.2)],
        Aing => &[("aing", 0.0), ("ine", 0.5), ("ai", 1.2), ("ain", 1.4), ("ing", 2.2)],
        At => &[("at", 0.0), ("ap", 1.0), ("ut", 1.4), ("aat", 1.6), ("et", 1.8)],
        Wat => &[("ut", 0.0), ("at", 0.3), ("oot", 1.0)],
        Et => &[("et", 0.0), ("at", 0.8), ("ak", 1.0), ("ek", 1.2), ("ack", 2.0), ("eck", 2.0)],
        It => &[("it", 0.0), ("is", 1.5), ("ic", 2.0), ("ik", 2.0)],
        Ut => &[("ut", 0.0), ("wut", 0.8), ("oot", 0.8), ("wat", 1.2), ("ot", 2.0)],
        Eik => &[("eik", 0.2), ("ate", 0.5), ("eit", 0.5), ("ait", 0.6), ("aik", 1.2), ("ake", 1.2), ("ek", 2.0), ("it", 2.2)],
        Ote => &[("ote", 0.2), ("oke", 0.4), ("ok", 0.6), ("oat", 0.9), ("oak", 1.2), ("ouk", 1.2), ("ot", 1.2), ("op", 1.5), ("oup", 1.5), ("out", 1.5), ("uk", 1.8), ("ut", 2.0)],
        Auk => &[("auk", 0.0), ("out", 0.8), ("ouk", 1.0), ("aut", 1.2), ("awk", 1.6), ("auck", 2.0), ("ok", 2.0)],
        Aik => &[("ike", 0.1), ("aik", 0.3), ("ite", 0.5), ("ait", 1.0), ("aike", 1.4), ("ik", 2.4)],
    }
}

/// Spellings of a vowel part together with its tone.
pub fn ending(ending: Ending) -> Vec<(String, Cost)> {
    let Ending { rime, tone } = ending;
    let mut best: HashMap<String, Cost> = HashMap::new();
    let mut add = |s: String, c: Cost| {
        let slot = best.entry(s).or_insert(c);
        *slot = slot.min(c);
    };
    for &(s, c) in vowels(rime, tone) {
        let last = s.chars().next_back().unwrap_or(' ');
        match tone {
            Tone::Low => add(s.to_owned(), c),
            Tone::Stopped => {
                if last == 't' {
                    add(format!("{s}t"), c + 1.2);
                }
                add(s.to_owned(), c);
            }
            Tone::Creaky => {
                if rime.is_open() && last != 'h' {
                    add(format!("{s}h"), c + 0.8);
                }
                if !matches!(last, 't' | 'h') {
                    add(format!("{s}t"), c + 0.6);
                }
                add(s.to_owned(), c + 0.4);
            }
            Tone::Heavy => {
                if matches!(last, 'n' | 'r') {
                    add(format!("{s}{last}"), c + 0.7);
                }
                add(s.to_owned(), c);
            }
        }
    }
    if rime == Rime::A {
        add(String::new(), BARE);
    }
    sorted(best)
}

/// Spellings of a consonant part.
pub fn onset(onset: Onset) -> Vec<(String, Cost)> {
    let Onset { base, y, w, h } = onset;
    let sh = h && (matches!(base, 'ရ' | 'ယ') || (y && matches!(base, 'လ' | 'သ')));
    let plain = if sh {
        SH
    } else if y {
        palatal(base)
    } else {
        single(base)
    };
    let tail = if w { "w" } else { "" };
    let mut best: HashMap<String, Cost> = HashMap::new();
    let mut add = |s: String, c: Cost| {
        let slot = best.entry(s).or_insert(c);
        *slot = slot.min(c);
    };
    for &(s, c) in plain {
        let s = format!("{s}{tail}");
        if h && !sh {
            // ှ is written before (hm), after (mh), or left out (m).
            add(format!("h{s}"), c);
            if let Some(first) = s.chars().next() {
                add(format!("{first}h{}", &s[first.len_utf8()..]), c + 0.6);
            }
            add(s, c + 0.6);
        } else {
            add(s, c);
        }
    }
    sorted(best)
}

fn sorted(best: HashMap<String, Cost>) -> Vec<(String, Cost)> {
    let mut v: Vec<_> = best.into_iter().collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    v
}

const SH: Options = &[
    ("sh", 0.0),
    ("hy", 1.6),
    ("hly", 1.8),
    ("ly", 2.2),
    ("y", 2.4),
];

fn single(c: char) -> Options {
    match c {
        'က' => &[("k", 0.0), ("g", 1.0)],
        'ခ' => &[("kh", 0.0), ("k", 0.5), ("g", 1.4), ("hk", 1.4)],
        'ဂ' => &[("g", 0.0), ("k", 2.0)],
        'ဃ' => &[("g", 0.2), ("gh", 0.4)],
        'င' => &[("ng", 0.0), ("ny", 3.0)],
        'စ' => &[("s", 0.0), ("z", 1.0)],
        'ဆ' => &[("s", 0.2), ("hs", 0.5), ("z", 1.4)],
        'ဇ' => &[("z", 0.0), ("s", 2.0)],
        'ဈ' => &[("z", 0.2), ("s", 1.0)],
        'ည' => &[("ny", 0.0), ("n", 2.5)],
        'တ' => &[("t", 0.0), ("d", 1.0)],
        'ထ' => &[("ht", 0.0), ("t", 0.4), ("d", 1.4), ("th", 1.6)],
        'ဒ' => &[("d", 0.0), ("t", 2.0), ("dh", 2.0)],
        'န' => &[("n", 0.0)],
        'ပ' => &[("p", 0.0), ("b", 0.8)],
        'ဖ' => &[("ph", 0.0), ("p", 0.6), ("f", 0.6), ("hp", 1.4), ("b", 1.4)],
        'ဗ' => &[("b", 0.0), ("v", 1.6), ("p", 2.2)],
        'ဘ' => &[("b", 0.0), ("bh", 0.8), ("p", 2.0), ("ph", 2.2)],
        'မ' => &[("m", 0.0)],
        'ယ' => &[("y", 0.0)],
        'ရ' => &[("y", 0.0), ("r", 0.4)],
        'လ' => &[("l", 0.0)],
        'ဝ' => &[("w", 0.0)],
        'သ' => &[("th", 0.0), ("d", 1.8), ("t", 2.0), ("s", 2.2)],
        'ဟ' => &[("h", 0.0)],
        'အ' => &[("", 0.0)],
        _ => &[],
    }
}

/// Consonant followed by ျ or ြ.
fn palatal(c: char) -> Options {
    match c {
        'က' => &[
            ("ky", 0.0),
            ("gy", 1.0),
            ("j", 1.0),
            ("ch", 2.0),
            ("k", 3.0),
        ],
        'ခ' => &[
            ("ch", 0.0),
            ("ky", 0.6),
            ("chy", 1.2),
            ("khy", 1.2),
            ("gy", 1.4),
            ("j", 1.4),
            ("kh", 2.0),
        ],
        'ဂ' => &[("gy", 0.0), ("j", 0.2), ("g", 2.5)],
        'င' => &[("ny", 0.0), ("ng", 1.6)],
        'တ' => &[("ty", 0.2), ("tr", 0.2), ("t", 2.0)],
        'ထ' => &[("htr", 0.2), ("tr", 0.4)],
        'ဒ' => &[("dr", 0.0), ("dy", 1.0), ("d", 2.0)],
        'ပ' => &[("py", 0.0), ("by", 0.8), ("pr", 2.0)],
        'ဖ' => &[
            ("phy", 0.0),
            ("py", 0.6),
            ("fy", 1.0),
            ("hpy", 1.4),
            ("by", 1.4),
            ("ph", 2.2),
        ],
        'ဗ' | 'ဘ' => &[("by", 0.0), ("py", 2.0), ("br", 2.0)],
        'မ' => &[("my", 0.0)],
        'ယ' => &[("y", 0.0)],
        'လ' => &[("ly", 0.2), ("y", 0.6), ("l", 1.6)],
        'သ' => &[("thy", 0.6), ("sh", 1.0), ("ty", 1.0)],
        'စ' => &[("sy", 0.4), ("z", 0.6)],
        _ => &[],
    }
}
