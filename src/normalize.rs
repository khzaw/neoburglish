//! One canonical spelling for Burmese text.
//!
//! The same visible word can be stored with its marks in different orders.
//! Left alone, that splits word counts and shows duplicate suggestions.

/// Position of a mark within a syllable. Asat (U+103A) is handled separately,
/// because words such as ယောက်ျား legitimately place it before a medial.
fn rank(c: char) -> Option<u8> {
    Some(match c {
        '\u{103B}' => 1,              // ျ
        '\u{103C}' => 2,              // ြ
        '\u{103D}' => 3,              // ွ
        '\u{103E}' => 4,              // ှ
        '\u{1031}' => 5,              // ေ
        '\u{102D}' | '\u{102E}' => 6, // ိ ီ
        '\u{1032}' => 7,              // ဲ
        '\u{102F}' | '\u{1030}' => 8, // ု ူ
        '\u{102B}' | '\u{102C}' => 9, // ါ ာ
        '\u{1036}' => 10,             // ံ
        '\u{1037}' => 11,             // ့
        '\u{1038}' => 12,             // း
        _ => return None,
    })
}

pub fn is_burmese(c: char) -> bool {
    ('\u{1000}'..='\u{109F}').contains(&c)
}

pub fn normalize(input: &str) -> String {
    let mut out: Vec<char> = Vec::with_capacity(input.len() / 3);
    for c in input.chars() {
        if matches!(
            c,
            '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}'
        ) {
            continue;
        }
        out.push(c);
        // Insertion sort of the mark just added against the marks before it.
        let mut i = out.len() - 1;
        while i > 0 {
            let (a, b) = (out[i - 1], out[i]);
            let swap = match (a, b) {
                ('\u{103A}', '\u{1037}') => true,
                ('\u{1038}', '\u{103A}') => true,
                _ => matches!((rank(a), rank(b)), (Some(x), Some(y)) if x > y),
            };
            if !swap {
                break;
            }
            out.swap(i - 1, i);
            i -= 1;
        }
        if i > 0 && out[i - 1] == out[i] && (rank(out[i]).is_some() || out[i] == '\u{103A}') {
            out.remove(i);
        }
    }
    let s: String = out.into_iter().collect();
    s.replace("ဥ်", "ဉ်")
        .replace("ဦ", "ဦ")
        .replace("သြော်", "ဪ")
        .replace("သြ", "ဩ")
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn asat_and_dot_have_one_order() {
        assert_eq!(normalize("သည\u{103A}\u{1037}"), "သည\u{1037}\u{103A}");
        assert_eq!(normalize("သည\u{1037}\u{103A}"), "သည\u{1037}\u{103A}");
    }

    #[test]
    fn vowels_are_reordered_and_deduplicated() {
        assert_eq!(normalize("က\u{102F}\u{102D}"), "က\u{102D}\u{102F}");
        assert_eq!(
            normalize("ရ\u{1036}\u{102F}\u{1038}"),
            "ရ\u{102F}\u{1036}\u{1038}"
        );
        assert_eq!(normalize("လ\u{102C}\u{102C}\u{1038}"), "လ\u{102C}\u{1038}");
    }

    #[test]
    fn contractions_keep_asat_before_medial() {
        assert_eq!(normalize("ယောက်ျား"), "ယောက်ျား");
        assert_eq!(normalize("ကျွန်ုပ်"), "ကျွန်ုပ်");
    }

    #[test]
    fn is_idempotent() {
        for w in ["မင်္ဂလာပါ", "တက္ကသိုလ်", "နေ့", "ဦး", "ကြောင့်", "သြဂုတ်"]
        {
            let once = normalize(w);
            assert_eq!(normalize(&once), once);
        }
    }
}
