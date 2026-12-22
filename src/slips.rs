//! Slips of the finger: what someone may have meant to type.

use crate::spelling::Cost;

/// Letters next to each other on a QWERTY keyboard, going right and down.
const KEYS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];

/// The letters someone may have meant, with one slip undone.
#[derive(Clone, Debug, PartialEq)]
pub struct Meant {
    pub letters: String,
    /// The slip is within the first this many of `letters`.
    pub within: usize,
    /// How many more letters were typed than meant: -1, 0 or 1.
    pub extra: isize,
    pub cost: Cost,
}

/// Every way to undo one slip in `typed`. `rare` is the cost of a slip.
pub fn undo(typed: &str, rare: Cost) -> Vec<Meant> {
    let t = typed.as_bytes();
    let mut out = Vec::new();
    let mut add = |letters: Vec<u8>, within: usize, cost: Cost| {
        out.push(Meant {
            extra: t.len() as isize - letters.len() as isize,
            letters: String::from_utf8(letters).unwrap_or_default(),
            within,
            cost: rare + cost,
        });
    };
    for i in 0..t.len() {
        let around = [i.checked_sub(1), Some(i + 1)].map(|j| j.and_then(|j| t.get(j)).copied());
        // A key hit twice, or its neighbour hit along with it.
        let doubled = around[0] == Some(t[i]);
        if doubled || around.iter().flatten().any(|&c| neighbours(c, t[i])) {
            let mut v = t.to_vec();
            v.remove(i);
            add(v, i, if doubled { 0.0 } else { 1.5 });
        }
        // Two letters in the wrong order.
        if i + 1 < t.len() && t[i] != t[i + 1] {
            let mut v = t.to_vec();
            v.swap(i, i + 1);
            add(v, i + 2, 0.0);
        }
        // The key next to the right one.
        for c in (b'a'..=b'z').filter(|&c| neighbours(c, t[i])) {
            let mut v = t.to_vec();
            v[i] = c;
            add(v, i + 1, 1.2);
        }
    }
    // A letter that never got typed.
    for i in 0..=t.len() {
        for c in b'a'..=b'z' {
            // Before or after a letter like it, the result is the same.
            if t.get(i) != Some(&c) {
                let mut v = t.to_vec();
                v.insert(i, c);
                add(v, i + 1, 0.0);
            }
        }
    }
    out
}

fn neighbours(a: u8, b: u8) -> bool {
    let place = |c: u8| {
        KEYS.iter()
            .enumerate()
            .find_map(|(row, keys)| Some((row, keys.bytes().position(|k| k == c)?)))
    };
    let (Some((r1, c1)), Some((r2, c2))) = (place(a), place(b)) else {
        return false;
    };
    match r1.abs_diff(r2) {
        0 => c1.abs_diff(c2) == 1,
        // Each row sits half a key to the right of the one above it.
        1 => {
            let (above, below) = if r1 < r2 { (c1, c2) } else { (c2, c1) };
            above == below || above == below + 1
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undoes_each_kind_of_slip() {
        for (typed, meant) in [
            ("kung", "kaung"),
            ("kaaung", "kaung"),
            ("akung", "kaung"),
            ("jaung", "kaung"),
            ("kauing", "kaung"),
        ] {
            let found = undo(typed, 5.0);
            assert!(found.iter().any(|m| m.letters == meant), "{typed}");
        }
        assert!(!undo("kaung", 5.0).iter().any(|m| m.letters == "kaung"));
    }

    #[test]
    fn knows_the_keyboard() {
        for (a, b) in [
            (b'a', b's'),
            (b'a', b'q'),
            (b'g', b't'),
            (b'g', b'b'),
            (b'n', b'j'),
        ] {
            assert!(neighbours(a, b) && neighbours(b, a));
        }
        assert!(!neighbours(b'a', b'l') && !neighbours(b'q', b'z') && !neighbours(b'a', b'a'));
    }
}
