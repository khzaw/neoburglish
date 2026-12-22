//! Learns spelling habits from untranslated Burglish.
//!
//! Each file is one person's or one place's writing, one line per message. In a
//! file with columns only the first is read, so answers are never seen.

use neoburglish::learn::{Settings, learn};
use neoburglish::{Habits, Model, Options};
use std::{env, error::Error, fs, time::Instant};

const USAGE: &str = "\
Usage: learn [--model FILE] [--start FILE] [SETTING=NUMBER]... OUTPUT TEXT...

  --model FILE    default: data/model.bin
  --start FILE    improve a learned table instead of the hand-written rules
  settings        rounds, trust, voice, stretch, surprise, shorthand,
                  readings";

/// Spellings that cost more than this are not worth their space in the file.
const RAREST: f32 = 7.0;

fn main() -> Result<(), Box<dyn Error>> {
    let mut model = "data/model.bin".to_owned();
    let mut start = Habits::rules();
    let mut settings = Settings {
        threads: std::thread::available_parallelism()?.get(),
        ..Settings::default()
    };
    let mut files = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), arg.split_once('=')) {
            ("--model", _) => model = args.next().ok_or(USAGE)?,
            ("--start", _) => {
                start = Habits::from_text(&fs::read_to_string(args.next().ok_or(USAGE)?)?)?;
            }
            (_, Some(("rounds", n))) => settings.rounds = n.parse()?,
            (_, Some(("trust", n))) => settings.trust = n.parse()?,
            (_, Some(("voice", n))) => settings.voice = n.parse()?,
            (_, Some(("stretch", n))) => settings.stretch = n.parse()?,
            (_, Some(("surprise", n))) => settings.surprise = n.parse()?,
            (_, Some(("shorthand", n))) => settings.shorthand = n.parse()?,
            (_, Some(("readings", n))) => settings.readings = n.parse()?,
            _ => files.push(arg),
        }
    }
    let Some((output, files)) = files.split_first().filter(|x| !x.1.is_empty()) else {
        return Err(USAGE.into());
    };
    let model = Model::from_bytes(&fs::read(model)?)?;
    let sources = files
        .iter()
        .map(|f| {
            let text = fs::read_to_string(f)?;
            Ok(text
                .lines()
                .map(|l| l.split('\t').next().unwrap_or_default().to_owned())
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .collect())
        })
        .collect::<Result<Vec<Vec<String>>, std::io::Error>>()?;
    let clock = Instant::now();
    // A slip is no one's habit, so there is nothing to learn from it.
    let options = Options {
        slips: false,
        ..Options::default()
    };
    let mut habits = learn(&model, &start, &sources, options, settings);
    habits.trim(RAREST);
    let text = habits.to_text();
    fs::write(output, &text)?;
    println!(
        "{output}: learned from {} lines in {:.1} s, {:.0} kB",
        sources.iter().map(Vec::len).sum::<usize>(),
        clock.elapsed().as_secs_f64(),
        text.len() as f64 / 1e3
    );
    Ok(())
}
