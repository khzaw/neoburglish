//! The language data the engine ships with, and its compact file format.
//!
//! Only words, counts and pronunciations that differ from the spelling are
//! stored. Latin spellings are derived from the rules at load time.

use std::fmt;

const MAGIC: &[u8; 4] = b"NBG1";
/// Log probabilities are stored in steps of 1/16 nat, from 0 down to -15.94.
const STEP: f32 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub logp: f32,
    /// myG2P phonemes, one per syllable, when they add to the written form.
    pub sound: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// Sorted by text.
    pub words: Vec<Word>,
    /// (previous word, next word, ln P(next | previous)), sorted.
    pub pairs: Vec<(u32, u32, f32)>,
    /// Valid syllables and how common they are, for words not in the list.
    pub syllables: Vec<(String, f32)>,
    /// Customary Latin spellings that don't follow the sound rules.
    pub customary: Vec<(String, u32)>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct BadModel(&'static str);

impl fmt::Display for BadModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unreadable model file: {}", self.0)
    }
}
impl std::error::Error for BadModel {}

fn quantize(logp: f32) -> u8 {
    (-logp * STEP).round().clamp(0.0, 255.0) as u8
}

struct Writer(Vec<u8>);

impl Writer {
    fn num(&mut self, mut n: u32) {
        while n >= 0x80 {
            self.0.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.0.push(n as u8);
    }
    fn text(&mut self, s: &str) {
        // Burmese letters take one byte each; ASCII is offset past them.
        let bytes: Vec<u8> = s
            .chars()
            .map(|c| match c as u32 {
                n @ 0x1000..=0x107F => (n - 0x1000) as u8,
                n @ 0x00..=0x7F => n as u8 | 0x80,
                n => panic!("model text must be Burmese or ASCII, found U+{n:04X}"),
            })
            .collect();
        self.num(bytes.len() as u32);
        self.0.extend(bytes);
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, BadModel> {
        let (&b, rest) = self.0.split_first().ok_or(BadModel("file ends early"))?;
        self.0 = rest;
        Ok(b)
    }
    fn num(&mut self) -> Result<u32, BadModel> {
        let mut n = 0u32;
        for shift in (0..35).step_by(7) {
            let b = self.byte()?;
            n |= u32::from(b & 0x7F)
                .checked_shl(shift)
                .ok_or(BadModel("number too large"))?;
            if b & 0x80 == 0 {
                return Ok(n);
            }
        }
        Err(BadModel("number too large"))
    }
    fn text(&mut self) -> Result<String, BadModel> {
        let n = self.num()? as usize;
        if n > self.0.len() {
            return Err(BadModel("file ends early"));
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head
            .iter()
            .map(|&b| {
                if b & 0x80 != 0 {
                    (b & 0x7F) as char
                } else {
                    char::from_u32(0x1000 + u32::from(b)).unwrap()
                }
            })
            .collect())
    }
    fn logp(&mut self) -> Result<f32, BadModel> {
        Ok(-f32::from(self.byte()?) / STEP)
    }
}

impl Model {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer(MAGIC.to_vec());
        w.num(self.words.len() as u32);
        for x in &self.words {
            w.text(&x.text);
            w.0.push(quantize(x.logp));
            w.text(&x.sound.join(" "));
        }
        w.num(self.pairs.len() as u32);
        let (mut a0, mut b0) = (0, 0);
        for &(a, b, p) in &self.pairs {
            if a != a0 {
                b0 = 0;
            }
            w.num(a - a0);
            w.num(b - b0);
            w.0.push(quantize(p));
            (a0, b0) = (a, b);
        }
        w.num(self.syllables.len() as u32);
        for (s, p) in &self.syllables {
            w.text(s);
            w.0.push(quantize(*p));
        }
        w.num(self.customary.len() as u32);
        for (s, id) in &self.customary {
            w.text(s);
            w.num(*id);
        }
        w.0
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BadModel> {
        let mut r = Reader(
            bytes
                .strip_prefix(MAGIC)
                .ok_or(BadModel("not a neoburglish model"))?,
        );
        let mut m = Model::default();
        for _ in 0..r.num()? {
            let (text, logp) = (r.text()?, r.logp()?);
            let sound = r
                .text()?
                .split_ascii_whitespace()
                .map(str::to_owned)
                .collect();
            m.words.push(Word { text, logp, sound });
        }
        let (mut a, mut b) = (0u32, 0u32);
        for _ in 0..r.num()? {
            let da = r.num()?;
            if da != 0 {
                b = 0;
            }
            a = a.wrapping_add(da);
            b = b.wrapping_add(r.num()?);
            let p = r.logp()?;
            if a.max(b) as usize >= m.words.len() {
                return Err(BadModel("word pair out of range"));
            }
            m.pairs.push((a, b, p));
        }
        for _ in 0..r.num()? {
            let s = r.text()?;
            m.syllables.push((s, r.logp()?));
        }
        for _ in 0..r.num()? {
            let s = r.text()?;
            let id = r.num()?;
            if id as usize >= m.words.len() {
                return Err(BadModel("customary spelling out of range"));
            }
            m.customary.push((s, id));
        }
        if !r.0.is_empty() {
            return Err(BadModel("unexpected data at the end"));
        }
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Model {
        let word = |t: &str, logp, s: &[&str]| Word {
            text: t.into(),
            logp,
            sound: s.iter().map(|x| x.to_string()).collect(),
        };
        Model {
            words: vec![
                word("ကောင်း", -4.5, &[]),
                word("ဘုရား", -8.0, &["hpa-", "ja:"]),
                word("ok", -9.0, &[]),
            ],
            pairs: vec![(0, 1, -2.0), (0, 2, -3.5), (2, 0, -1.0)],
            syllables: vec![("ကောင်း".into(), -5.0)],
            customary: vec![("ok".into(), 2)],
        }
    }

    #[test]
    fn round_trips() {
        let m = sample();
        assert_eq!(Model::from_bytes(&m.to_bytes()).unwrap(), m);
    }

    #[test]
    fn damaged_files_are_rejected_without_panicking() {
        let bytes = sample().to_bytes();
        for n in 0..bytes.len() {
            assert!(Model::from_bytes(&bytes[..n]).is_err(), "cut at {n}");
        }
        for i in 0..bytes.len() {
            let mut b = bytes.clone();
            b[i] ^= 0xFF;
            let _ = Model::from_bytes(&b);
        }
    }
}
