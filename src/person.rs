//! What one person's own writing teaches, on their own device.
//!
//! Everyone has their own code. A `Person` starts from everyone's habits and
//! leans towards their own as they write. It keeps counts of how they spell
//! each sound, and never the messages.

use crate::decode::{Engine, Suggestion};
use crate::habits::{Habits, Spellings};
use crate::learn::{Groups, Settings, Sightings, note, read, revise, widen};
use crate::spelling::Cost;
use std::collections::BTreeMap;

const SETTINGS: Settings = Settings {
    rounds: 1,
    trust: 40.0,
    voice: f64::INFINITY,
    stretch: 1.7,
    surprise: 0.05,
    shorthand: 0.02,
    readings: 5,
    threads: 1,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    seen: Sightings,
}

impl Person {
    /// Learns from a message as typed, going by what the engine makes of it.
    pub fn read(&mut self, engine: &Engine, message: &str) {
        read(engine, message, SETTINGS.readings, &mut self.seen);
    }

    /// Learns from a message whose reading the person has chosen.
    pub fn confirm(&mut self, engine: &Engine, message: &str, chosen: &Suggestion) {
        // The answer is known, so any letters in it can be a new spelling.
        let groups = Groups::seen_in(&[vec![message.to_owned()]], engine.habits(), 1);
        let habits = widen(engine.habits(), &groups, SETTINGS);
        note(engine, &habits, message, chosen, 1.0, &mut self.seen);
    }

    /// This person's habits, given everyone's.
    pub fn habits(&self, everyone: &Habits) -> Habits {
        let mut groups = everyone.groups();
        let own = |lists: &mut dyn Iterator<Item = &String>, known: &mut Vec<String>| {
            for s in lists {
                if let Err(i) = known.binary_search(s) {
                    known.insert(i, s.clone());
                }
            }
        };
        let Sightings { onsets, endings } = &self.seen;
        own(
            &mut onsets.values().flat_map(|x| x.keys()),
            &mut groups.onsets,
        );
        own(
            &mut endings.values().flat_map(|x| x.keys()),
            &mut groups.endings,
        );
        let first = widen(everyone, &groups, SETTINGS);
        revise(&first, &self.seen, SETTINGS.trust)
    }

    /// The counts, in the format of a spelling table.
    pub fn to_text(&self) -> String {
        fn lists<K: Ord + Copy>(
            seen: &BTreeMap<K, BTreeMap<String, f64>>,
        ) -> BTreeMap<K, Spellings> {
            seen.iter()
                .map(|(sound, counts)| {
                    let worth_keeping = counts.iter().filter(|x| *x.1 >= 0.05);
                    let list = worth_keeping.map(|(s, n)| (s.clone(), *n as Cost));
                    (*sound, list.collect::<Spellings>())
                })
                .filter(|x| !x.1.is_empty())
                .collect()
        }
        Habits {
            onsets: lists(&self.seen.onsets),
            endings: lists(&self.seen.endings),
        }
        .to_text()
    }

    pub fn from_text(text: &str) -> Result<Self, String> {
        fn counts(list: Spellings) -> impl Iterator<Item = (String, f64)> {
            list.into_iter()
                .map(|(s, n)| (s, f64::from(n)))
                .filter(|x| x.1 > 0.0)
        }
        let Habits { onsets, endings } = Habits::from_text(text)?;
        Ok(Self {
            seen: Sightings {
                onsets: (onsets.into_iter())
                    .map(|(k, v)| (k, counts(v).collect()))
                    .collect(),
                endings: (endings.into_iter())
                    .map(|(k, v)| (k, counts(v).collect()))
                    .collect(),
            },
        })
    }
}
