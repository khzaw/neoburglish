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
cargo run --release --bin build-model -- data/raw data/customary.tsv data/model.bin
cargo run --release
```

Then type a line and press Enter.

## How it works

| File | Job |
|---|---|
| `src/spelling.rs` | The rules: which Latin spellings each Burmese sound can have, and how natural each one is |
| `src/decode.rs` | Finds the best readings of a whole phrase |
| `src/normalize.rs` | Gives Burmese text one consistent Unicode form |
| `src/model.rs` | Compact file format for the language data |
| `src/bin/build_model.rs` | Turns the downloaded word lists into `data/model.bin` |
| `data/customary.tsv` | Spellings that don't follow the rules, such as `kyat` |

The rules alone can't tell which reading is a real word, because one spelling
fits many sounds. To see the difference, add `--rules-only`.

## Testing

```sh
cargo test
cargo run --release -- eval --misses tests/data/phrases.tsv
```

`tests/data` also has names of Burmese people and places, with Latin spellings
chosen by other people. Use the `-dev` files to improve the rules. Keep the
`-test` files for scoring only, so the score stays honest.

## Licence

The code is under the [MIT License](LICENSE). The language data it downloads has
its own terms, and the built `data/model.bin` is for non-commercial use only. See
[data/README.md](data/README.md).
