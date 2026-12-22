# neoburglish

Type Burmese in Latin letters and get Unicode Burmese.

```
mingalarpar      ->  မင်္ဂလာပါ
nay kaung lar    ->  နေကောင်းလား
```

The engine looks at every way to split what you typed, then ranks the readings
by how likely the spelling is, how common the words are, and which words usually
follow each other. It handles different spellings of the same word, shorthand
such as `ny kg lr`, and typing slips. It works out tones, and needs no capitals
for stacked consonants. Output is in Unicode.

## Try it

Needs Rust 1.85 or newer, `curl` and `sha256sum`.

```sh
data/fetch.sh
cargo run --release --bin build-model -- data/raw data/customary.tsv data/names.tsv data/model.bin
cargo run --release
```

Then type a line and press Enter. With `--sure`, it shows how sure it is of each
word:

```
> bar loke nay le
ဘာ 99%  လုပ် 100%  နေ 100%  လဲ 51%
```

## The web page

The page converts as you type. Tap a word to see other choices for it, or keep
it in English; the words around it are read again to fit. The engine runs in the
browser, so what you type stays on the device.

After building the model as above:

```sh
rustup target add wasm32-unknown-unknown
web/build.sh
python3 -m http.server --directory web/dist
```

Then open <http://localhost:8000>. `web/dist` holds plain files that any web
server can serve.

## How it works

| File | Job |
|---|---|
| `src/sound.rs` | Splits Burmese words into sounds |
| `src/habits.rs` | How people spell: the chance of each Latin spelling, given the sound |
| `src/learn.rs` | Works out those chances from Burglish nobody has translated |
| `src/person.rs` | What one person's own writing teaches |
| `src/spelling.rs` | Hand-written rules, the first guess that learning starts from |
| `src/slips.rs` | Slips of the finger: missing, doubled, swapped and neighbouring letters |
| `src/decode.rs` | Finds the best readings of a whole phrase |
| `src/certainty.rs` | How sure the engine is of each word |
| `src/normalize.rs` | Gives Burmese text one consistent Unicode form |
| `src/model.rs` | Compact file format for the language data |
| `web/src/lib.rs` | Lets the web page call the engine |
| `web/page` | The web page |
| `src/bin/build_model.rs` | Turns the downloaded word lists into `data/model.bin` |
| `data/spelling.tsv` | The learned chances the engine uses |
| `data/customary.tsv` | Spellings that don't follow the rules, such as `kyat` |
| `data/names.tsv` | Which words follow each other in names of people and places |

Spelling alone can't tell which reading is a real word, because one spelling fits
many sounds. To see the difference, add `--no-words`.

## Learning from plain Burglish

The engine teaches itself how people spell. It treats Burglish as a code for
Burmese: starting from the hand-written rules, it reads each line as well as it
can, notes which letters it took for which sound, and uses the notes to read
better in the next round. It never needs a translation.

`data/spelling.tsv` was learned this way from Latin names and titles. To learn
from other text, give it Burglish with one message per line:

```sh
cargo run --release --bin learn -- spelling.tsv messages.txt
cargo run --release -- --spelling spelling.tsv
```

Give each writer or source a file of its own, so that nobody's habits count for
more than anyone else's.

## Learning one person's spelling

Everyone spells in their own way. With `--person`, the engine leans towards
yours as you type. If the right reading isn't the first one, type its number to
choose it:

```sh
cargo run --release -- --person me.tsv
```

`me.tsv` stays on your device. It holds counts of how you spell each sound, and
none of your messages.

## Testing

```sh
cargo test --workspace
cargo run --release -- eval --misses tests/data/phrases.tsv
```

`tests/data` also has names of Burmese people and places, with Latin spellings
chosen by other people. Use the `-dev` files to improve the engine. Keep the
`-test` files for scoring only, so the score stays honest.

## Licence

The code is under the [MIT License](LICENSE). The language data it downloads is
also under the MIT License; [data/README.md](data/README.md) lists the sources.
The web page uses the Noto Sans Myanmar font, under the
[SIL Open Font License](web/page/NotoSansMyanmar-OFL.txt).
The optional [myX spelling pack](data/myx/README.md) is under CC BY-SA 4.0.
