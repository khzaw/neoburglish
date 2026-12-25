# neoburglish

Type Burmese in Latin letters and get Unicode Burmese.

```
mingalarpar      ->  မင်္ဂလာပါ
nay kaung lar    ->  နေကောင်းလား
wifi ma kaung    ->  wifi မကောင်း
```

The engine looks at every way to split what you typed, then ranks the readings
by how likely the spelling is, how common the words are, and which words usually
follow each other. It handles different spellings of the same word, shorthand
such as `ny kg lr`, and typing slips. It works out tones, and needs no capitals
for stacked consonants. It puts spaces between phrases, where Burmese writers
tend to put them, unless you turn that off. English words in a message stay in
English. Output is in Unicode.

[neoburglish-web](https://github.com/khzaw/neoburglish-web) is a web page that
uses it.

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

`--no-spaces` leaves out the spaces between phrases. In code, that is
`Options { spaces: false, .. }`.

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
| `src/english.rs` | How common English words are |
| `src/spaces.rs` | Where to put spaces |
| `src/certainty.rs` | How sure the engine is of each word |
| `src/normalize.rs` | Gives Burmese text one consistent Unicode form |
| `src/model.rs` | Compact file format for the language data |
| `src/bin/build_model.rs` | Turns the downloaded word lists into `data/model.bin` |
| `data/spelling.tsv` | The learned chances the engine uses |
| `data/customary.tsv` | Spellings that don't follow the rules, such as `kyat`, and words borrowed from English |
| `data/english.tsv`, `data/chat.txt` | English words, from the news and from chats |
| `data/names.tsv` | Which words follow each other in names of people and places |
| `data/spaces.tsv` | How readily writers put a space after and before each word |

Spelling alone can't tell which reading is a real word, because one spelling fits
many sounds. To see the difference, add `--no-words`.

## English in a message

People mix English into Burmese, and many letters could be either: `shop` is also
how to type ရှုပ်. The engine weighs how common the English word is against the
best Burmese reading, along with the words around it. Burmese gets the benefit of
the doubt, but less so right after another English word. So `di shop` is ဒီ shop,
`shop nay tal` is ရှုပ်နေတယ်, and `see you at the office` stays as it is.

A borrowed word such as `photo` is right in English and as ဖိုတို. The engine
offers both and doesn't count that as being unsure.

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

`me.tsv` holds counts of how you spell each sound.

In code, `Engine::set_choices` also takes the words someone chose over the
engine's own reading, in Burmese or in English. The engine then reads those
letters the same way after the same word, and more readily elsewhere. Choosing
between `photo` and ဖိုတို counts everywhere.

## Testing

```sh
cargo test
cargo run --release -- eval --misses tests/data/phrases.tsv tests/data/mixed.tsv
```

`tests/data` also has names of Burmese people and places, with Latin spellings
chosen by other people. `python3 tests/data/make_chat.py` adds chat messages to
`data/raw`, from the [myX corpus](data/myx/README.md). Use the `-dev` files to
improve the engine. Keep the `-test` files for scoring only, so the score stays
honest.

`tests/score.sh` scores them all, and fails if the engine does worse than it did
before. It runs on every push.

## Licence

The code is under the [MIT License](LICENSE). The language data it downloads is
also under the MIT License; [data/README.md](data/README.md) lists the sources.
The optional [myX spelling pack](data/myx/README.md) is under CC BY-SA 4.0.
