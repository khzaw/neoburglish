//! End-to-end behaviour on a tiny hand-made model, so no download is needed.

use neoburglish::{
    Choice, Engine, Habits, IN_ENGLISH, Model, Options, Person, Segment, Suggestion, model::Word,
    normalize::normalize, sound,
};

fn model() -> Model {
    let counts: &[(&str, f32)] = &[
        ("ok", -8.0),
        ("ကောင်း", -5.0),
        ("ကျပ်", -8.0),
        ("ကျောင်း", -7.0),
        ("ချက်", -7.0),
        ("နေ", -4.0),
        ("ပါ", -3.5),
        ("ဘုရား", -8.0),
        ("မင်း", -6.0),
        ("မင်္ဂလာ", -7.0),
        ("လာ", -5.0),
        ("လား", -5.5),
        ("သား", -7.0),
    ];
    let words: Vec<Word> = counts
        .iter()
        .map(|(t, p)| Word {
            text: normalize(t),
            logp: *p,
            rest: -1.0,
        })
        .collect();
    let id = |t: &str| words.iter().position(|w| w.text == normalize(t)).unwrap() as u32;
    let mut pairs = vec![
        (id("ကောင်း"), id("လား"), -1.5),
        (id("နေ"), id("ကောင်း"), -2.0),
        (id("မင်္ဂလာ"), id("ပါ"), -0.5),
    ];
    pairs.sort_by_key(|p| (p.0, p.1));
    let customary = vec![("kyat".into(), id("ကျပ်")), ("ok".into(), id("ok"))];
    let mut syllables: Vec<(String, f32)> = words
        .iter()
        .flat_map(|w| sound::syllables(&w.text).unwrap_or_default())
        .chain(
            ["ဇော်", "ခေါင်"]
                .into_iter()
                .flat_map(|w| sound::syllables(w).unwrap()),
        )
        .map(|s| (s, -6.0))
        .collect();
    syllables.sort_by(|a, b| a.0.cmp(&b.0));
    syllables.dedup_by(|a, b| a.0 == b.0);
    Model {
        words,
        pairs,
        syllables,
        customary,
    }
}

fn first(input: &str) -> String {
    Engine::new(model())
        .suggest(input, 5)
        .first()
        .map(|s| s.text.clone())
        .unwrap_or_default()
}

#[test]
fn an_early_wrong_split_does_not_win() {
    // The 2009 engine read "ming" first and could not go back.
    assert_eq!(first("mingalarpar"), "မင်္ဂလာပါ");
}

#[test]
fn spaces_case_and_spelling_can_vary() {
    for input in [
        "mingalarpar",
        "mingalaba",
        "min ga lar par",
        "Mingalar Par",
        "MINGALARPAR",
    ] {
        assert_eq!(first(input), "မင်္ဂလာပါ", "{input}");
    }
}

#[test]
fn context_picks_the_tone() {
    assert_eq!(first("lar"), "လာ");
    assert_eq!(first("nay kaung lar"), "နေကောင်းလား");
}

#[test]
fn phrases_are_spaced() {
    assert_eq!(first("nay kaung lar kyaung thar"), "နေကောင်းလား ကျောင်းသား");
    assert_eq!(first("naykaunglarkyaungthar"), "နေကောင်းလား ကျောင်းသား");
    let mut engine = Engine::new(model());
    let found = engine.suggest("nay kaung lar kyaung thar", 10);
    let unspaced: std::collections::HashSet<_> =
        found.iter().map(|s| s.text.replace(' ', "")).collect();
    assert_eq!(
        unspaced.len(),
        found.len(),
        "readings differ in more than spaces"
    );
    engine.set_options(Options {
        spaces: false,
        ..engine.options()
    });
    let text = |input| engine.suggest(input, 1)[0].text.clone();
    assert_eq!(text("nay kaung lar kyaung thar"), "နေကောင်းလားကျောင်းသား");
    assert_eq!(text("ok kaung"), "ok ကောင်း");
}

#[test]
fn shrunk_syllables_and_customary_spellings_are_read() {
    assert_eq!(first("phayar"), "ဘုရား");
    assert_eq!(first("kyat"), "ကျပ်");
}

#[test]
fn shorthand_and_slips_are_read() {
    for input in [
        "ny kg lr",
        "nay kaugn lar",
        "nay kaaung lar",
        "nay kung lar",
    ] {
        assert_eq!(first(input), "နေကောင်းလား", "{input}");
    }
}

#[test]
fn unknown_words_are_spelled_from_syllables() {
    assert_eq!(first("zaw"), "ဇော်");
    assert_eq!(first("khaung"), "ခေါင်");
}

#[test]
fn other_text_passes_through() {
    assert_eq!(first("facebook"), "facebook");
    assert_eq!(first("ok kaung"), "ok ကောင်း");
    assert_eq!(
        first("nay kaung lar? kyat 500 😀"),
        "နေကောင်းလား? ကျပ် 500 😀"
    );
    assert_eq!(first("မင်္ဂလာပါ"), "မင်္ဂလာပါ");
    assert_eq!(first(""), "");
}

#[test]
fn every_input_has_an_answer() {
    let mut habits = Habits::rules();
    // Habits so loose that readings crowd out everything else.
    for spellings in habits.onsets.values_mut() {
        spellings.extend(["b", "k", "l", "t"].map(|s| (s.to_owned(), 3.0)));
    }
    let engine = Engine::with_habits(model(), habits, Options::default());
    for input in ["xqz", "k", "blkt lbkt", "kaung blktlbkt lar", "strengths"] {
        assert!(!engine.suggest(input, 3).is_empty(), "{input}");
    }
}

#[test]
fn segments_cover_the_letters_they_came_from() {
    let input = "nay kaung lar? ok";
    let engine = Engine::new(model());
    let best = &engine.suggest(input, 1)[0];
    let parts: Vec<_> = best
        .segments
        .iter()
        .map(|s| (&input[s.source.clone()], s.text.as_str()))
        .collect();
    assert_eq!(
        parts,
        [
            ("nay", "နေ"),
            ("kaung", "ကောင်း"),
            ("lar", "လား"),
            ("? ", "? "),
            ("ok", "ok")
        ]
    );
}

#[test]
fn unsure_words_are_marked() {
    let engine = Engine::new(model());
    let input = "nay kaung lar? kyat 500";
    let (best, sure) = engine.check(input).unwrap();
    assert_eq!(best, engine.suggest(input, 1)[0]);
    assert_eq!(sure.len(), best.segments.len());
    assert!(sure.iter().all(|p| (0.0..=1.0).contains(p)));
    assert_eq!(
        engine.check(input).unwrap().1,
        sure,
        "same answer each time"
    );
    // "lar" on its own could be လာ or လား, but a greeting settles it.
    let alone = engine.check("lar").unwrap().1[0];
    assert!(alone < sure[2], "{alone} {sure:?}");
}

#[test]
fn one_word_can_be_changed_on_its_own() {
    let input = "nay kaung lar";
    let engine = Engine::new(model());
    let best = &engine.suggest(input, 1)[0];
    let others = engine.alternatives(input, &best.segments[2], 5);
    assert!(others.contains(&"လာ".to_owned()), "{others:?}");
    assert!(!others.contains(&"လား".to_owned()));
}

#[test]
fn suggestions_are_ranked_and_never_repeat() {
    let found = Engine::new(model()).suggest("kyaungthar", 10);
    assert_eq!(found[0].text, "ကျောင်းသား");
    assert!(found.windows(2).all(|w| w[0].score >= w[1].score));
    let unique: std::collections::HashSet<_> = found.iter().map(|s| &s.text).collect();
    assert_eq!(unique.len(), found.len());
}

#[test]
fn spelling_alone_ignores_the_word_list() {
    let engine = Engine::with_habits(
        model(),
        Habits::rules(),
        Options {
            language_data: false,
            slips: false,
            ..Options::default()
        },
    );
    assert!(
        engine
            .suggest("phayar", 10)
            .iter()
            .all(|s| s.text != "ဘုရား")
    );
}

#[test]
fn a_person_teaches_their_own_spelling() {
    let mut engine = Engine::new(model());
    let everyone = engine.habits().clone();
    let read = |engine: &Engine| engine.suggest("nay kaung xar", 1)[0].text.clone();
    assert_ne!(read(&engine), "နေကောင်းလား");
    // This person writes "x" for လ.
    let chosen = Suggestion {
        text: "လား".to_owned(),
        segments: vec![Segment {
            text: "လား".to_owned(),
            source: 0..3,
        }],
        score: 0.0,
    };
    let mut person = Person::default();
    for _ in 0..5 {
        person.confirm(&engine, "xar", &chosen);
    }
    engine.set_habits(person.habits(&everyone));
    assert_eq!(read(&engine), "နေကောင်းလား");
}

#[test]
fn a_word_chosen_once_is_read_first_the_next_time() {
    let mut engine = Engine::new(model());
    let read = |engine: &Engine, input| engine.suggest(input, 1)[0].text.clone();
    let choice = |before: &str, latin: &str, text: &str| Choice {
        before: before.to_owned(),
        latin: latin.to_owned(),
        text: text.to_owned(),
    };
    assert_eq!(read(&engine, "nay kaung lar"), "နေကောင်းလား");
    engine.set_choices(&[choice("ကောင်း", "lar", "လာ")]);
    assert_eq!(read(&engine, "nay kaung lar"), "နေကောင်းလာ");
    // The words around it count: after another word, the usual reading holds.
    engine.set_choices(&[choice("သား", "lar", "လာ")]);
    assert_eq!(read(&engine, "nay kaung lar"), "နေကောင်းလား");
    assert_eq!(read(&engine, "thar lar"), "သားလာ");
    // The letters can be anything, and the word one that isn't in the list.
    engine.set_choices(&[choice("", "zz", "ဇော်"), choice("ဇော်", "xqz", "နေ")]);
    assert_eq!(read(&engine, "zz xqz"), "ဇော်နေ");
    let sure = engine.check("zz xqz").unwrap().1;
    assert!(sure.iter().all(|&p| p > 0.6), "{sure:?}");
    // Words nobody has heard of are left out.
    engine.set_choices(&[choice("", "lar", "ဟဟဟ")]);
    assert_eq!(read(&engine, "nay kaung lar"), "နေကောင်းလား");
    engine.set_choices(&[]);
    assert_eq!(
        engine.suggest("lar", 9),
        Engine::new(model()).suggest("lar", 9)
    );
}

#[test]
fn what_a_person_teaches_is_counts_without_messages() {
    let engine = Engine::new(model());
    let mut person = Person::default();
    person.read(&engine, "nay kaung lar");
    let text = person.to_text();
    assert_eq!(Person::from_text(&text).unwrap().to_text(), text);
    assert!(!text.contains("nay") && !text.contains("kaung"));
    // One message is not enough to change what the engine makes of another.
    let mut own = Engine::new(model());
    own.set_habits(person.habits(engine.habits()));
    assert_eq!(own.suggest("mingalarpar", 1)[0].text, "မင်္ဂလာပါ");
}

#[test]
fn the_rest_is_read_around_a_chosen_word() {
    let engine = Engine::new(model());
    let input = "nay kaung lar";
    let first = &engine.suggest(input, 1)[0];
    let last = first.segments.last().unwrap().clone();
    let (before, _) = first.segments.split_at(first.segments.len() - 1);
    // With the other words kept, only readings of "lar" are left.
    let options = engine.suggest_around(input, before, 5);
    assert_eq!(options[0].text, first.text);
    assert!(options.len() > 1);
    assert!(options.iter().all(|s| s.segments.starts_with(before)));
    // A chosen word stays, however unlikely.
    let other = options[1].segments.last().unwrap().clone();
    assert_ne!(other, last);
    let (readings, sure) = engine.check_around(input, std::slice::from_ref(&other), 5);
    assert!(readings.iter().all(|s| s.segments.contains(&other)));
    assert_eq!(sure.len(), readings[0].segments.len());
    assert_eq!(sure.last(), Some(&1.0));
}

#[test]
fn a_typed_word_can_be_kept_in_latin() {
    let engine = Engine::new(model());
    let input = "nay lar ok";
    let keep = Segment {
        text: "lar".to_owned(),
        source: 4..7,
    };
    let kept = &engine.suggest_around(input, std::slice::from_ref(&keep), 1)[0];
    assert!(kept.segments.contains(&keep), "{kept:?}");
    // Fixed words that don't fit the input are ignored.
    let wrong = Segment {
        text: "lar".to_owned(),
        source: 5..90,
    };
    assert_eq!(
        engine.suggest_around(input, &[wrong], 3),
        engine.suggest(input, 3)
    );
}

#[test]
fn english_words_stay_in_english() {
    let engine = Engine::new(model());
    let read = |input| engine.suggest(input, 1)[0].text.clone();
    for (input, wanted) in [
        ("meeting", "meeting"),
        ("nay kaung lar bro", "နေကောင်းလား bro"),
        ("see you at the office", "see you at the office"),
        ("Don't worry. It’s OK", "Don't worry. It’s ok"),
        ("i'm kaung par", "i'm ကောင်းပါ"),
        ("'nay' kaung", "'နေ' ကောင်း"),
    ] {
        assert_eq!(read(input), wanted);
    }
    let best = &engine.suggest("don’t kaung", 1)[0];
    assert_eq!(best.segments[0].source, 0.."don’t".len());
}

/// The model with a borrowed word in it, which has a spelling of its own.
fn with_photo() -> Model {
    let mut model = model();
    let text = normalize("ဖိုတို");
    let at = model.words.partition_point(|w| w.text < text);
    let (logp, rest) = (-9.0, -1.0);
    model.words.insert(at, Word { text, logp, rest });
    let moved = |id: &mut u32| *id += u32::from(*id >= at as u32);
    for (a, b, _) in &mut model.pairs {
        moved(a);
        moved(b);
    }
    model.customary.iter_mut().for_each(|(_, id)| moved(id));
    model.customary.push(("photo".into(), at as u32));
    model
}

#[test]
fn a_borrowed_word_can_be_written_both_ways() {
    let mut engine = Engine::new(with_photo());
    let photo = normalize("ဖိုတို");
    for input in ["photo", "photo kaung", "nay photo"] {
        let found = engine.suggest(input, 2);
        let has = |text: &str| {
            (found.iter()).any(|s| s.segments.iter().any(|segment| segment.text == text))
        };
        assert!(has("photo") && has(&photo), "{input}: {found:?}");
        // Neither is wrong, so there is nothing to be unsure of.
        let (best, sure) = engine.check(input).unwrap();
        let at = (best.segments.iter()).position(|s| s.text == "photo" || s.text == photo);
        assert!(sure[at.unwrap()] > 0.9, "{input}: {sure:?}");
    }
    // The latest choice holds after any word.
    let choice = |before: &str, text: &str| Choice {
        before: before.to_owned(),
        latin: "photo".to_owned(),
        text: text.to_owned(),
    };
    let mut choices = Vec::new();
    for (before, text) in [("", &*photo), ("သား", "photo"), (IN_ENGLISH, &photo)] {
        choices.push(choice(before, text));
        engine.set_choices(&choices);
        for input in ["photo", "nay photo", "thar photo", "meeting photo kaung"] {
            let best = &engine.suggest(input, 1)[0];
            assert!(best.text.contains(text), "{input}: {}", best.text);
        }
    }
}

#[test]
fn a_word_left_in_english_depends_on_the_words_around_it() {
    let mut engine = Engine::new(model());
    let read = |engine: &Engine, input| engine.suggest(input, 1)[0].text.clone();
    let choice = |before: &str, latin: &str, text: &str| Choice {
        before: before.to_owned(),
        latin: latin.to_owned(),
        text: text.to_owned(),
    };
    // "bar" is an English word too, and "lar" is not.
    assert_eq!(read(&engine, "kaung bar"), "ကောင်းပါ");
    engine.set_choices(&[choice("သား", "bar", "bar"), choice("သား", "lar", "lar")]);
    assert_eq!(read(&engine, "thar bar"), "သား bar");
    assert_eq!(read(&engine, "kaung bar"), "ကောင်းပါ");
    assert_eq!(read(&engine, "nay kaung lar"), "နေကောင်း lar");
    // It is a word of its own only.
    assert_eq!(read(&engine, "naykaunglar"), "နေကောင်းလား");
    // A later choice takes it back, and holds after the same word.
    engine.set_choices(&[choice("သား", "lar", "lar"), choice("ကောင်း", "lar", "လာ")]);
    assert_eq!(read(&engine, "nay kaung lar"), "နေကောင်းလာ");
    assert_eq!(read(&engine, "thar lar"), "သား lar");
    // After an English word is not the same as after nothing.
    engine.set_choices(&[choice(IN_ENGLISH, "lar", "လာ")]);
    assert_eq!(read(&engine, "meeting lar"), "meeting လာ");
    assert_eq!(read(&engine, "nay kaung lar"), "နေကောင်းလား");
}
