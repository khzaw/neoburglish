//! How Burmese sounds get typed in Latin letters.
//!
//! A syllable, written in Burmese or as a myG2P phoneme, becomes a `Sound`.
//! Every `Sound` lists the Latin spellings people plausibly use, each with a
//! cost (0 = the most natural spelling, higher = rarer).

use std::collections::HashMap;

pub type Cost = f32;
type Options = &'static [(&'static str, Cost)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Low,
    Creaky,
    Heavy,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rime {
    A,
    Ar,
    I,
    U,
    E,
    Eh,
    Aw,
    O,
    Nya,
    An,
    Am,
    Wan,
    In,
    Un,
    Ein,
    One,
    Aung,
    Aing,
    At,
    Wat,
    Et,
    It,
    Ut,
    Eik,
    Ote,
    Auk,
    Aik,
}

impl Rime {
    /// Spellings of this ending. People often mark tone without meaning to:
    /// ူး is mostly "oo" but ူ is "u", and ိုး is mostly "oe" but ို is "o".
    #[rustfmt::skip]
    fn options(self, tone: Tone) -> Options {
        use Rime::*;
        let heavy = tone == Tone::Heavy;
        match self {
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

    fn is_open(self) -> bool {
        use Rime::*;
        matches!(self, A | Ar | I | U | E | Eh | Aw | O | Nya)
    }
}

fn plain_onset(c: char) -> Option<Options> {
    Some(match c {
        'က' => &[("k", 0.0), ("g", 1.0)],
        'ခ' => &[("kh", 0.0), ("k", 0.5), ("g", 1.4), ("hk", 1.4)],
        'ဂ' => &[("g", 0.0), ("k", 2.0)],
        'ဃ' => &[("g", 0.2), ("gh", 0.4)],
        'င' => &[("ng", 0.0), ("ny", 3.0)],
        'စ' => &[("s", 0.0), ("z", 1.0)],
        'ဆ' => &[("s", 0.2), ("hs", 0.5), ("z", 1.4)],
        'ဇ' => &[("z", 0.0), ("s", 2.0)],
        'ဈ' => &[("z", 0.2), ("s", 1.0)],
        'ည' | 'ဉ' => &[("ny", 0.0), ("n", 2.5)],
        'ဋ' | 'တ' => &[("t", 0.0), ("d", 1.0)],
        'ဌ' | 'ထ' => &[("ht", 0.0), ("t", 0.4), ("d", 1.4), ("th", 1.6)],
        'ဍ' | 'ဎ' | 'ဒ' | 'ဓ' => &[("d", 0.0), ("t", 2.0), ("dh", 2.0)],
        'ဏ' | 'န' => &[("n", 0.0)],
        'ပ' => &[("p", 0.0), ("b", 0.8)],
        'ဖ' => &[("ph", 0.0), ("p", 0.6), ("f", 0.6), ("hp", 1.4), ("b", 1.4)],
        'ဗ' => &[("b", 0.0), ("v", 1.6), ("p", 2.2)],
        'ဘ' => &[("b", 0.0), ("bh", 0.8), ("p", 2.0), ("ph", 2.2)],
        'မ' => &[("m", 0.0)],
        'ယ' => &[("y", 0.0)],
        'ရ' => &[("y", 0.0), ("r", 0.4)],
        'လ' | 'ဠ' => &[("l", 0.0)],
        'ဝ' => &[("w", 0.0)],
        'သ' => &[("th", 0.0), ("d", 1.8), ("t", 2.0), ("s", 2.2)],
        'ဟ' => &[("h", 0.0)],
        'အ' => &[("", 0.0)],
        _ => return None,
    })
}

/// Consonant followed by ျ or ြ.
fn palatal_onset(c: char) -> Option<Options> {
    Some(match c {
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
        _ => return None,
    })
}

fn join(parts: Options, suffix: &str) -> Vec<(String, Cost)> {
    parts
        .iter()
        .map(|(s, c)| (format!("{s}{suffix}"), *c))
        .collect()
}

/// Spellings for ှ: written before (hm), after (mh), or left out (m).
fn aspirate(onset: Vec<(String, Cost)>) -> Vec<(String, Cost)> {
    let mut out = Vec::new();
    for (s, c) in onset {
        out.push((format!("h{s}"), c));
        if let Some(first) = s.chars().next() {
            out.push((format!("{first}h{}", &s[first.len_utf8()..]), c + 0.6));
        }
        out.push((s, c + 0.6));
    }
    out
}

#[derive(Clone, Debug)]
struct Sound {
    onset: Vec<(String, Cost)>,
    rime: Rime,
    tone: Tone,
}

impl Sound {
    fn spellings(&self) -> Vec<(String, Cost)> {
        let mut best: HashMap<String, Cost> = HashMap::new();
        let mut add = |s: String, c: Cost| {
            if s.is_empty() || c > 5.0 {
                return;
            }
            let slot = best.entry(s).or_insert(c);
            *slot = slot.min(c);
        };
        for (o, oc) in &self.onset {
            for (r, rc) in self.rime.options(self.tone) {
                let (s, c) = (format!("{o}{r}"), oc + rc);
                let last = s.chars().next_back().unwrap_or(' ');
                match self.tone {
                    Tone::Low => add(s, c),
                    Tone::Stopped => {
                        if last == 't' {
                            add(format!("{s}t"), c + 1.2);
                        }
                        add(s, c);
                    }
                    Tone::Creaky => {
                        if self.rime.is_open() && last != 'h' {
                            add(format!("{s}h"), c + 0.8);
                        }
                        if !matches!(last, 't' | 'h') {
                            add(format!("{s}t"), c + 0.6);
                        }
                        add(s, c + 0.4);
                    }
                    Tone::Heavy => {
                        if matches!(last, 'n' | 'r') {
                            add(format!("{s}{last}"), c + 0.7);
                        }
                        add(s, c);
                    }
                }
            }
            // A bare consonant typed for its inherent vowel, as in "k" for က.
            if self.rime == Rime::A {
                add(o.clone(), 3.5);
            }
        }
        let mut v: Vec<_> = best.into_iter().collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        v
    }
}

fn expand_independent(c: char) -> Option<&'static str> {
    Some(match c {
        'ဣ' => "အိ",
        'ဤ' => "အီ",
        'ဥ' => "အု",
        'ဦ' => "အူ",
        'ဧ' => "အေ",
        'ဩ' => "အော",
        'ဪ' => "အော်",
        'ဿ' => "သ်သ",
        _ => return None,
    })
}

fn is_consonant(c: char) -> bool {
    ('က'..='အ').contains(&c)
}

/// Splits a Burmese word into sound syllables ("မင်္ဂလာ" -> မင် ဂ လာ).
/// Returns `None` if any part isn't a regular syllable.
pub fn syllables(word: &str) -> Option<Vec<String>> {
    let mut flat = String::with_capacity(word.len() + 6);
    for c in word.chars() {
        match expand_independent(c) {
            Some(e) => flat.push_str(e),
            None => flat.push(c),
        }
    }
    let chars: Vec<char> = flat
        .replace("်္", "်")
        .replace('္', "်")
        .replace('ါ', "ာ")
        .chars()
        .collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !is_consonant(chars[i]) {
            return None;
        }
        let start = i;
        i += 1;
        while i < chars.len() && !is_consonant(chars[i]) {
            i += 1;
        }
        // A following consonant carrying asat closes this syllable.
        if i < chars.len() {
            let mut j = i + 1;
            if chars.get(j) == Some(&'့') {
                j += 1;
            }
            if chars.get(j) == Some(&'်') {
                i = j + 1;
                while i < chars.len() && matches!(chars[i], '့' | 'း') {
                    i += 1;
                }
            }
        }
        let s: String = chars[start..i].iter().collect();
        parse_burmese(&s)?;
        out.push(s);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Writes a sound syllable the way it is spelled: ပာ becomes ပါ.
pub fn display(syllable: &str) -> String {
    let mut it = syllable.chars();
    let tall = matches!(it.next(), Some('ခ' | 'ဂ' | 'င' | 'ဒ' | 'ပ' | 'ဝ'))
        && !it.next().is_some_and(|c| matches!(c, 'ျ' | 'ြ' | 'ွ' | 'ှ'));
    if tall {
        syllable.replacen('ာ', "ါ", 1)
    } else {
        syllable.to_owned()
    }
}

fn parse_burmese(syllable: &str) -> Option<Sound> {
    let mut it = syllable.chars().peekable();
    let base = it.next()?;
    let (mut y, mut w, mut h) = (false, false, false);
    while let Some(&c) = it.peek() {
        match c {
            'ျ' | 'ြ' => y = true,
            'ွ' => w = true,
            'ှ' => h = true,
            _ => break,
        }
        it.next();
    }
    let (mut vowel, mut coda, mut tone) = (String::new(), None, Tone::Low);
    for c in it {
        match c {
            '့' => tone = Tone::Creaky,
            'း' => tone = Tone::Heavy,
            c if is_consonant(c) => coda = Some(c),
            '်' if coda.is_some() => {}
            c => vowel.push(c),
        }
    }
    let v = vowel.as_str();
    // ွ turns -at/-an into -ut/-un, and so does the consonant ဝ.
    let wa = base == 'ဝ' && !w;
    let mut absorbed_w = false;
    use Rime::*;
    let rime = match (v, coda) {
        ("", None) => A,
        ("ာ", None) => Ar,
        ("ိ" | "ီ", None) => I,
        ("ု" | "ူ", None) => U,
        ("ေ", None) => E,
        ("ဲ", None) => Eh,
        ("ော" | "ော်", None) => Aw,
        ("ို", None) => O,
        ("ံ", None) if w => {
            absorbed_w = true;
            Un
        }
        ("ံ", None) => An,
        ("ိံ", None) => Ein,
        ("ုံ", None) => One,
        ("", Some('က' | 'ခ' | 'ဂ' | 'ဃ')) => Et,
        ("ော", Some('က' | 'ခ' | 'ဂ')) => Auk,
        ("ို", Some('က' | 'ခ' | 'ဂ')) => Aik,
        ("", Some('စ' | 'ဆ' | 'ဇ')) => It,
        ("", Some('င' | 'ဉ')) => In,
        ("ော", Some('င')) => Aung,
        ("ို", Some('င')) => Aing,
        ("", Some('ည')) => Nya,
        ("", Some('ယ')) => Eh,
        ("ို", Some('ယ' | 'လ' | 'ရ' | 'ဟ' | 'ဠ')) => O,
        ("", Some('န' | 'မ' | 'ဏ' | 'လ' | 'ဠ')) if w => {
            absorbed_w = true;
            Un
        }
        ("", Some('န' | 'မ' | 'ဏ' | 'လ' | 'ဠ')) if wa => Wan,
        ("", Some('မ')) => Am,
        ("", Some('န' | 'ဏ' | 'လ' | 'ဠ')) => An,
        ("ိ", Some('င')) => Ein,
        ("ာ", Some('န' | 'မ' | 'ဏ')) => An,
        ("ိ" | "ီ", Some('န' | 'မ' | 'ဏ' | 'လ' | 'ဉ')) => Ein,
        ("ု" | "ူ", Some('န' | 'မ' | 'ဏ' | 'လ' | 'ဉ')) => One,
        ("ေ", Some('န' | 'မ' | 'ဏ')) => In,
        (
            _,
            Some(
                'တ' | 'ပ' | 'ထ' | 'ဒ' | 'ဓ' | 'ဗ' | 'ဘ' | 'ဋ' | 'ဌ' | 'ဍ' | 'ဎ' | 'ဖ' | 'သ' | 'က'
                | 'ဂ' | 'စ' | 'ဇ' | 'ဟ',
            ),
        ) => match v {
            "" if w => {
                absorbed_w = true;
                Ut
            }
            "" if wa => Wat,
            "" | "ာ" => At,
            "ိ" | "ီ" => Eik,
            "ု" | "ူ" => Ote,
            "ေ" => It,
            "ော" => Auk,
            "ို" => Aik,
            _ => return None,
        },
        ("ာ", Some('ရ' | 'လ' | 'ယ')) => Ar,
        ("", Some('ရ')) => Ar,
        _ => return None,
    };
    if matches!(rime, At | Et | It | Ut | Eik | Ote | Auk | Aik) {
        tone = Tone::Stopped;
    } else if tone == Tone::Low && matches!(v, "ိ" | "ု") && coda.is_none() {
        tone = Tone::Creaky;
    }
    let tail = if w && !absorbed_w { "w" } else { "" };
    let onset = if h && (base == 'ရ' || base == 'ယ' || (base == 'လ' && y) || (base == 'သ' && y))
    {
        join(
            &[
                ("sh", 0.0),
                ("hy", 1.6),
                ("hly", 1.8),
                ("ly", 2.2),
                ("y", 2.4),
            ],
            tail,
        )
    } else {
        let o = join(
            if y {
                palatal_onset(base)?
            } else {
                plain_onset(base)?
            },
            tail,
        );
        if h { aspirate(o) } else { o }
    };
    Some(Sound { onset, rime, tone })
}

/// Parses one myG2P phoneme syllable, such as `hpa-` or `kyaun:`.
fn parse_phoneme(p: &str) -> Option<Sound> {
    let cut = p.find(['a', 'e', 'i', 'o', 'u'])?;
    let (mut on, rest) = p.split_at(cut);
    let tail = match on.strip_suffix('w') {
        Some(o) if !o.is_empty() => {
            on = o;
            "w"
        }
        _ => "",
    };
    let onset: Options = match on {
        "" => &[("", 0.0)],
        "k" => &[("k", 0.0)],
        "kh" => &[("kh", 0.0), ("k", 0.5)],
        "g" => &[("g", 0.0), ("k", 1.4)],
        "ng" => &[("ng", 0.0)],
        "ngh" => &[("hng", 0.0), ("ng", 0.4)],
        "s" => &[("s", 0.0)],
        "hs" => &[("s", 0.2), ("hs", 0.5)],
        "z" => &[("z", 0.0), ("s", 1.0)],
        "t" => &[("t", 0.0)],
        "ht" => &[("ht", 0.0), ("t", 0.4), ("th", 1.6)],
        "d" => &[("d", 0.0), ("t", 1.2)],
        "n" => &[("n", 0.0)],
        "nh" => &[("hn", 0.0), ("nh", 0.6), ("n", 0.6)],
        "p" => &[("p", 0.0)],
        "hp" => &[("ph", 0.0), ("p", 0.6), ("f", 0.6), ("hp", 1.4)],
        "b" => &[("b", 0.0), ("p", 1.2)],
        "m" => &[("m", 0.0)],
        "mh" => &[("hm", 0.0), ("mh", 0.6), ("m", 0.6)],
        "j" => &[("y", 0.0), ("r", 1.0)],
        "l" => &[("l", 0.0)],
        "lh" => &[("hl", 0.0), ("lh", 0.6), ("l", 0.6)],
        "lj" => &[("ly", 0.0), ("y", 0.6)],
        "w" => &[("w", 0.0)],
        "th" => &[("th", 0.0), ("t", 2.0)],
        "dh" => &[("th", 0.2), ("d", 0.6)],
        "h" => &[("h", 0.0)],
        "r" => &[("r", 0.0), ("y", 0.6)],
        "sh" => &[("sh", 0.0)],
        "ky" => &[("ky", 0.0), ("j", 2.0)],
        "ch" => &[("ch", 0.0), ("ky", 0.6), ("khy", 1.2)],
        "gy" => &[("gy", 0.0), ("j", 0.2), ("ky", 1.0)],
        "nj" => &[("ny", 0.0)],
        "njh" => &[("hny", 0.0), ("nyh", 0.6), ("ny", 0.4)],
        "pj" => &[("py", 0.0)],
        "hpj" => &[("phy", 0.0), ("py", 0.6), ("fy", 1.0)],
        "bj" => &[("by", 0.0), ("py", 1.2)],
        "mj" => &[("my", 0.0)],
        "mhj" => &[("hmy", 0.0), ("mhy", 0.6), ("my", 0.6)],
        "tr" => &[("tr", 0.0)],
        _ => return None,
    };
    use Rime::*;
    let (body, tone) = match rest.chars().next_back()? {
        '-' if rest == "a-" => {
            return Some(Sound {
                onset: join(onset, tail),
                rime: A,
                tone: Tone::Low,
            });
        }
        '.' => (&rest[..rest.len() - 1], Tone::Creaky),
        ':' => (&rest[..rest.len() - 1], Tone::Heavy),
        '\'' => (&rest[..rest.len() - 1], Tone::Stopped),
        _ => (rest, Tone::Low),
    };
    let rime = match (body, tone == Tone::Stopped) {
        ("a", false) if tone == Tone::Creaky => A,
        ("a", false) => Ar,
        ("i", false) => I,
        ("u", false) => U,
        ("ei", false) => E,
        ("e", false) => Eh,
        ("o", false) => Aw,
        ("ou", false) => O,
        ("an", _) => An,
        ("in", _) => In,
        ("un", _) => Un,
        ("ein", _) => Ein,
        ("oun", _) => One,
        ("aun", _) => Aung,
        ("ain", _) => Aing,
        ("a", true) => At,
        ("e", true) => Et,
        ("i", true) => It,
        ("u", true) => Ut,
        ("ei", true) => Eik,
        ("ou", true) => Ote,
        ("au", true) => Auk,
        ("ai", true) => Aik,
        _ => return None,
    };
    Some(Sound {
        onset: join(onset, tail),
        rime,
        tone,
    })
}

/// Latin spellings of a syllable given in Burmese script or as a phoneme.
pub fn spellings(unit: &str) -> Option<Vec<(String, Cost)>> {
    let sound = if unit.is_ascii() {
        parse_phoneme(unit)
    } else {
        parse_burmese(unit)
    }?;
    Some(sound.spellings())
}

/// Lowest cost at which `latin` can be read as `burmese`, using only the
/// spelling rules. `None` means the rules can't produce that spelling.
pub fn reading_cost(latin: &str, burmese: &str) -> Option<Cost> {
    let mut reach: HashMap<usize, Cost> = HashMap::from([(0, 0.0)]);
    for s in syllables(burmese)? {
        let options = spellings(&s)?;
        let mut next: HashMap<usize, Cost> = HashMap::new();
        for (&at, &cost) in &reach {
            for (o, c) in &options {
                if latin[at..].starts_with(o.as_str()) {
                    let slot = next.entry(at + o.len()).or_insert(f32::INFINITY);
                    *slot = slot.min(cost + c);
                }
            }
        }
        reach = next;
    }
    reach.get(&latin.len()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_stacked_and_plain_words() {
        assert_eq!(syllables("မင်္ဂလာပါ").unwrap(), ["မင်", "ဂ", "လာ", "ပာ"]);
        assert_eq!(syllables("တက္ကသိုလ်").unwrap(), ["တက်", "က", "သိုလ်"]);
        assert_eq!(syllables("ကျောင်းသား").unwrap(), ["ကျောင်း", "သား"]);
        assert!(syllables("ယောက်ျား").is_none());
    }

    #[test]
    fn accepts_the_different_ways_people_spell() {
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
                reading_cost(latin, burmese).is_some(),
                "{latin} should read as {burmese}"
            );
        }
        assert!(reading_cost("nay", "ကောင်း").is_none());
    }

    #[test]
    fn displays_tall_aa_where_it_belongs() {
        for (sound, written) in [
            ("ပာ", "ပါ"),
            ("ခောင်း", "ခေါင်း"),
            ("ပြာ", "ပြာ"),
            ("ကာ", "ကာ"),
        ] {
            assert_eq!(display(sound), written);
        }
    }

    #[test]
    fn spelling_hints_at_tone() {
        let cost = |latin, burmese| reading_cost(latin, burmese).unwrap();
        for (latin, likely, unlikely) in [("soe", "စိုး", "စို"), ("oo", "ဦး", "ဦ"), ("thu", "သူ", "သူး")]
        {
            assert!(cost(latin, likely) < cost(latin, unlikely), "{latin}");
        }
    }

    #[test]
    fn reads_phonemes() {
        let s = spellings("hpa-").unwrap();
        assert!(s.iter().any(|(x, _)| x == "pha"));
        assert!(
            spellings("kyaun:")
                .unwrap()
                .iter()
                .any(|(x, _)| x == "kyaung")
        );
    }
}
