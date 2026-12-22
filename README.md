# neoburglish

Type Burmese in Latin letters and get Unicode Burmese.

```
mingalarpar      ->  မင်္ဂလာပါ
nay kaung lar    ->  နေကောင်းလား
```

The engine looks at every way to split what you typed, then ranks the readings
by how natural the spelling is, how common the words are, and which words
usually follow each other. It handles different spellings of the same word,
works out tones, and needs no capitals for stacked consonants. Output is in
Unicode.

## Try it

Needs Rust 1.85 or newer, `curl` and `sha256sum`.

```sh
data/fetch.sh
cargo run --release --bin build-model -- data/raw data/customary.tsv data/names.tsv data/model.bin
cargo run --release
```

Then type a line and press Enter.

## How it works

| File | Job |
|---|---|
| `src/sound.rs` | Splits Burmese words into sounds |
| `src/spelling.rs` | Hand-written rules: the Latin spellings of each sound, and how natural each one is |
| `src/habits.rs` | How people spell: the chance of each Latin spelling, given the sound |
| `src/learn.rs` | Works out those chances from Burglish nobody has translated |
| `src/decode.rs` | Finds the best readings of a whole phrase |
| `src/normalize.rs` | Gives Burmese text one consistent Unicode form |
| `src/model.rs` | Compact file format for the language data |
| `src/bin/build_model.rs` | Turns the downloaded word lists into `data/model.bin` |
| `data/customary.tsv` | Spellings that don't follow the rules, such as `kyat` |
| `data/names.tsv` | Which words follow each other in names of people and places |

The rules alone can't tell which reading is a real word, because one spelling
fits many sounds. To see the difference, add `--rules-only`.

## Learning from plain Burglish

The engine can teach itself how people spell. Give it Burglish, one message per
line, with no translations:

```sh
cargo run --release --bin learn -- spelling.tsv messages.txt
cargo run --release -- --spelling spelling.tsv
```

It treats Burglish as a code for Burmese. It starts from the hand-written rules,
reads each line as well as it can, notes which letters it took for which sound,
and uses the notes to spell better in the next round. Give each writer or source
a file of its own, so that nobody's habits count for more than anyone else's.

## Testing

```sh
cargo test
cargo run --release -- eval --misses tests/data/phrases.tsv
```

`tests/data` also has names of Burmese people and places, with Latin spellings
chosen by other people. Use the `-dev` files to improve the rules. Keep the
`-test` files for scoring only, so the score stays honest.

## Licence

The code is under the [MIT License](LICENSE). The language data it downloads is
also under the MIT License; [data/README.md](data/README.md) lists the sources.
