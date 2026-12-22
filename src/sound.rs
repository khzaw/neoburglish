//! Burmese syllables as sounds.
//!
//! A syllable is a consonant part (`Onset`) followed by a vowel part
//! (`Ending`). Everything known about Latin spelling is attached to these two,
//! so a spelling learned from one word carries over to every word that shares
//! the sound.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tone {
    Low,
    Creaky,
    Heavy,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rime {
    /// What is left of any vowel in an unstressed syllable: the first "a" in
    /// "phayar" (ဘုရား).
    Shrunk,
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

/// The consonant part of a syllable. Letters that sound alike share one base.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Onset {
    pub(crate) base: char,
    /// Has ျ or ြ.
    pub(crate) y: bool,
    /// Has ွ, unless it is heard as part of the vowel.
    pub(crate) w: bool,
    /// Has ှ.
    pub(crate) h: bool,
}

/// The vowel part of a syllable, with its final consonant and tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ending {
    pub(crate) rime: Rime,
    pub(crate) tone: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sound {
    pub onset: Onset,
    pub ending: Ending,
}

/// Every vowel part and one way to write it after အ. Used to name endings in
/// files. ဝ changes the vowel after it, so its two endings are written with it.
#[rustfmt::skip]
const WRITTEN: &[(&str, Rime)] = &[
    ("အ", Rime::A), ("အာ", Rime::Ar), ("အီ", Rime::I), ("အူ", Rime::U), ("အေ", Rime::E),
    ("အယ်", Rime::Eh), ("အော်", Rime::Aw), ("အို", Rime::O), ("အည်", Rime::Nya), ("အန်", Rime::An),
    ("အမ်", Rime::Am), ("ဝန်", Rime::Wan), ("အင်", Rime::In), ("အွန်", Rime::Un), ("အိန်", Rime::Ein),
    ("အုန်", Rime::One), ("အောင်", Rime::Aung), ("အိုင်", Rime::Aing), ("အတ်", Rime::At), ("ဝတ်", Rime::Wat),
    ("အက်", Rime::Et), ("အစ်", Rime::It), ("အွတ်", Rime::Ut), ("အိတ်", Rime::Eik), ("အုပ်", Rime::Ote),
    ("အောက်", Rime::Auk), ("အိုက်", Rime::Aik),
];
const SHRUNK_NAME: &str = "အ-";

impl Ending {
    pub const SHRUNK: Self = Self {
        rime: Rime::Shrunk,
        tone: Tone::Low,
    };

    /// Every ending there is, with a name that can be read back.
    pub fn all() -> impl Iterator<Item = (Self, String)> {
        let written = WRITTEN.iter().flat_map(|&(text, rime)| {
            let tones: &[(Tone, &str)] = if rime.is_stopped() {
                &[(Tone::Stopped, "")]
            } else {
                &[(Tone::Low, ""), (Tone::Creaky, "့"), (Tone::Heavy, "း")]
            };
            tones
                .iter()
                .map(move |&(tone, mark)| (Self { rime, tone }, format!("{text}{mark}")))
        });
        std::iter::once((Self::SHRUNK, SHRUNK_NAME.to_owned())).chain(written)
    }
}

impl Rime {
    fn is_stopped(self) -> bool {
        use Rime::*;
        matches!(self, At | Wat | Et | It | Ut | Eik | Ote | Auk | Aik)
    }

    pub(crate) fn is_open(self) -> bool {
        use Rime::*;
        matches!(self, A | Ar | I | U | E | Eh | Aw | O | Nya)
    }
}

impl Onset {
    fn new(base: char, y: bool, w: bool, h: bool) -> Option<Self> {
        let base = match base {
            'ဉ' => 'ည',
            'ဋ' => 'တ',
            'ဌ' => 'ထ',
            'ဍ' | 'ဎ' | 'ဓ' => 'ဒ',
            'ဏ' => 'န',
            'ဠ' => 'လ',
            c => c,
        };
        let takes_y = matches!(
            base,
            'က' | 'ခ'
                | 'ဂ'
                | 'င'
                | 'စ'
                | 'တ'
                | 'ထ'
                | 'ဒ'
                | 'ပ'
                | 'ဖ'
                | 'ဗ'
                | 'ဘ'
                | 'မ'
                | 'ယ'
                | 'လ'
                | 'သ'
        );
        (is_consonant(base) && (!y || takes_y)).then_some(Self { base, y, w, h })
    }

    /// Every consonant part, including some no word uses.
    pub fn all() -> impl Iterator<Item = Self> {
        ('က'..='အ').flat_map(|base| {
            (0..8).filter_map(move |marks: u8| {
                let onset = Self::new(base, marks & 1 != 0, marks & 2 != 0, marks & 4 != 0)?;
                (onset.base == base).then_some(onset)
            })
        })
    }

    /// The consonant part in Burmese letters.
    pub fn name(&self) -> String {
        let mut s = String::from(self.base);
        for (on, mark) in [(self.y, 'ျ'), (self.w, 'ွ'), (self.h, 'ှ')] {
            if on {
                s.push(mark);
            }
        }
        s
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let has = |c| name.contains(c);
        let onset = Self::new(name.chars().next()?, has('ျ'), has('ွ'), has('ှ'))?;
        (onset.name() == name).then_some(onset)
    }
}

impl Sound {
    /// Reads one written syllable. `None` if it isn't a regular one.
    pub fn parse(syllable: &str) -> Option<Self> {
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
                    'တ' | 'ပ' | 'ထ' | 'ဒ' | 'ဓ' | 'ဗ' | 'ဘ' | 'ဋ' | 'ဌ' | 'ဍ' | 'ဎ' | 'ဖ' | 'သ'
                    | 'က' | 'ဂ' | 'စ' | 'ဇ' | 'ဟ',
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
        if rime.is_stopped() {
            tone = Tone::Stopped;
        } else if tone == Tone::Low && matches!(v, "ိ" | "ု") && coda.is_none() {
            tone = Tone::Creaky;
        } else if tone == Tone::Low && v == "ဲ" {
            tone = Tone::Heavy;
        }
        Some(Self {
            onset: Onset::new(base, y, w && !absorbed_w, h)?,
            ending: Ending { rime, tone },
        })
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
        Sound::parse(&s)?;
        out.push(s);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// The sounds of a Burmese word, one per syllable.
pub fn sounds(word: &str) -> Option<Vec<Sound>> {
    syllables(word)?.iter().map(|s| Sound::parse(s)).collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn splits_stacked_and_plain_words() {
        assert_eq!(syllables("မင်္ဂလာပါ").unwrap(), ["မင်", "ဂ", "လာ", "ပာ"]);
        assert_eq!(syllables("တက္ကသိုလ်").unwrap(), ["တက်", "က", "သိုလ်"]);
        assert_eq!(syllables("ကျောင်းသား").unwrap(), ["ကျောင်း", "သား"]);
        assert!(syllables("ယောက်ျား").is_none());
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
    fn names_are_unique_and_read_back() {
        let all: Vec<_> = Ending::all().collect();
        let names: HashSet<_> = all.iter().map(|(_, n)| n).collect();
        assert_eq!(names.len(), all.len());
        for (ending, name) in &all[1..] {
            let read = Sound::parse(name).unwrap().ending;
            assert_eq!(read, *ending, "{name}");
        }
        for s in ["ကျွန်", "လှ", "ရွှေ", "ဌေး", "အောင်"] {
            let onset = Sound::parse(s).unwrap().onset;
            assert_eq!(Onset::from_name(&onset.name()), Some(onset), "{s}");
        }
    }
}
