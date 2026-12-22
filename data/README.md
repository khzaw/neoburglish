# Language data

`fetch.sh` downloads myWord at a fixed version into `raw/`, which isn't committed.

| Source | Used for | Licence |
|---|---|---|
| [myWord](https://github.com/ye-kyaw-thu/myWord) by Ye Kyaw Thu | Word and word-pair counts | MIT |
| `customary.tsv`, written for this project | Spellings fixed by custom | MIT |
| `names.tsv`, counted from [Wikidata](https://www.wikidata.org) labels | Word pairs in names of people and places | CC0 |
| `spelling.tsv`, learned from Wikidata labels | How people spell each sound | CC0 |

`model.bin` is built from the first three and is under the MIT License. Keep the
credit to myWord if you pass it on.

The [myx](myx/README.md) folder holds a separate spelling table under CC BY-SA 4.0.

## Rebuilding the Wikidata files

Names used in `tests/data` are left out of both files, and so are word pairs seen
only once. Wikidata changes over time, so the results vary a little.

```sh
python3 data/wikidata.py fetch
python3 data/wikidata.py names > data/names.tsv
python3 data/wikidata.py latin
cargo run --release --bin learn -- data/spelling.tsv data/raw/latin-*.txt
```

## Test names

`tests/data/people-*.tsv` and `places-*.tsv` come from Wikidata labels, which are
CC0. To rebuild them, run this at <https://query.wikidata.org> and save the
result as TSV, then again with `wdt:P17` in place of `wdt:P27` for places:

```sparql
SELECT DISTINCT ?en ?my WHERE {
  ?x wdt:P27 wd:Q836; rdfs:label ?en, ?my.
  FILTER(LANG(?en)="en") FILTER(LANG(?my)="my")
}
```

```sh
python3 tests/data/make_names.py people.tsv places.tsv
```
