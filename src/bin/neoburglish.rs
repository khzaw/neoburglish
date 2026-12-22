//! Command-line tool for trying and scoring the engine.

use neoburglish::{Engine, Habits, Model, Options, normalize::normalize};
use std::io::{BufRead, IsTerminal, Write, stdin, stdout};
use std::{env, error::Error, fs, time::Instant};

const USAGE: &str = "\
Usage: neoburglish [OPTION]... [COMMAND]

  (no command)          type Burglish, one line at a time
  say TEXT...           show suggestions for TEXT
  eval FILE...          score against lines of <latin><tab><burmese>
      --misses          also list the lines that weren't the first choice

  --model FILE          default: data/model.bin
  --spelling FILE       a table made by `learn`; default: data/spelling.tsv
  --hand-rules          spell by the hand-written rules instead
  --sure                show how sure the engine is of each word
  --no-words            ignore the word list and counts";

fn main() -> Result<(), Box<dyn Error>> {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let mut flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .map(|i| args.remove(i))
            .is_some()
    };
    let (no_words, hand_rules) = (flag("--no-words"), flag("--hand-rules"));
    let (misses, sure) = (flag("--misses"), flag("--sure"));
    if flag("--help") || flag("-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let mut value = |name: &str| match args.iter().position(|a| a == name) {
        Some(i) if i + 1 < args.len() => Ok(args.drain(i..i + 2).nth(1)),
        Some(_) => Err(USAGE),
        None => Ok(None),
    };
    let path = value("--model")?.unwrap_or_else(|| "data/model.bin".to_owned());
    let spelling = value("--spelling")?;
    let bytes = fs::read(&path).map_err(|e| {
        format!(
            "can't read {path}: {e}\nRun data/fetch.sh and build the model first; see README.md."
        )
    })?;
    let habits = match spelling {
        Some(file) => Habits::from_text(&fs::read_to_string(&file)?)
            .map_err(|e| format!("can't read {file}: {e}"))?,
        None if hand_rules => Habits::rules(),
        None => Habits::learned(),
    };
    let engine = Engine::with_habits(
        Model::from_bytes(&bytes)?,
        habits,
        Options {
            language_data: !no_words,
            ..Options::default()
        },
    );

    match args.split_first() {
        None => repl(&engine, sure),
        Some((c, rest)) if c == "say" && !rest.is_empty() => {
            show(&engine, &rest.join(" "), sure);
            Ok(())
        }
        Some((c, rest)) if c == "eval" && !rest.is_empty() => {
            rest.iter().try_for_each(|f| eval(&engine, f, misses))
        }
        _ => Err(USAGE.into()),
    }
}

fn show(engine: &Engine, line: &str, sure: bool) {
    if sure {
        let (best, sure) = engine.check(line).unwrap_or_default();
        let words = best.segments.iter().zip(sure);
        let words = words.map(|(s, p)| format!("{} {:.0}%", s.text, 100.0 * p));
        println!("{}", words.collect::<Vec<_>>().join("  "));
        return;
    }
    for (i, s) in engine.suggest(line, 5).iter().enumerate() {
        println!("{}. {}", i + 1, s.text);
    }
}

fn repl(engine: &Engine, sure: bool) -> Result<(), Box<dyn Error>> {
    let interactive = stdin().is_terminal();
    loop {
        if interactive {
            print!("> ");
            stdout().flush()?;
        }
        let mut line = String::new();
        if stdin().lock().read_line(&mut line)? == 0 {
            return Ok(());
        }
        show(engine, line.trim(), sure);
    }
}

struct Outcome {
    line: String,
    rank: Option<usize>,
    readable: bool,
    first: String,
    millis: f64,
}

fn eval(engine: &Engine, file: &str, misses: bool) -> Result<(), Box<dyn Error>> {
    let text = fs::read_to_string(file)?;
    let mut cases = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (latin, burmese) = line
            .split_once('\t')
            .ok_or_else(|| format!("{file}:{}: expected two columns", i + 1))?;
        cases.push((latin, normalize(burmese).replace(' ', "")));
    }
    if cases.is_empty() {
        return Err(format!("{file}: no test lines").into());
    }
    let threads = std::thread::available_parallelism()?.get().min(cases.len());
    let outcomes: Vec<Outcome> = std::thread::scope(|scope| {
        let jobs: Vec<_> = cases
            .chunks(cases.len().div_ceil(threads))
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|(latin, burmese)| {
                            let t = Instant::now();
                            let found = engine.suggest(latin, 10);
                            let millis = t.elapsed().as_secs_f64() * 1e3;
                            let letters: String = latin
                                .chars()
                                .filter(char::is_ascii_alphabetic)
                                .collect::<String>()
                                .to_lowercase();
                            Outcome {
                                line: format!("{latin}\t{burmese}"),
                                rank: found
                                    .iter()
                                    .position(|s| s.text.replace(' ', "") == *burmese),
                                readable: engine.habits().explain(&letters, burmese).is_some(),
                                first: found.first().map(|s| s.text.clone()).unwrap_or_default(),
                                millis,
                            }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    if misses {
        for o in outcomes.iter().filter(|o| o.rank != Some(0)) {
            let place = o.rank.map_or("-".to_owned(), |r| (r + 1).to_string());
            println!(
                "{place}\t{}\tgot {}{}",
                o.line,
                o.first,
                if o.readable {
                    ""
                } else {
                    "\t(unknown spelling)"
                }
            );
        }
    }
    let n = outcomes.len();
    let share = |k: usize| format!("{:.1}% ({k}/{n})", 100.0 * k as f64 / n as f64);
    let within = |r: usize| {
        outcomes
            .iter()
            .filter(|o| o.rank.is_some_and(|x| x < r))
            .count()
    };
    let mut ms: Vec<f64> = outcomes.iter().map(|o| o.millis).collect();
    ms.sort_by(f64::total_cmp);
    println!("{file}");
    println!("  first choice   {}", share(within(1)));
    println!("  in top 5       {}", share(within(5)));
    println!("  in top 10      {}", share(within(10)));
    println!(
        "  spelling known {}",
        share(outcomes.iter().filter(|o| o.readable).count())
    );
    println!(
        "  time           median {:.1} ms, 99th percentile {:.1} ms",
        ms[n / 2],
        ms[(n * 99 / 100).min(n - 1)]
    );
    Ok(())
}
