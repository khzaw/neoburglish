# Language data

`fetch.sh` downloads these at fixed versions into `raw/`, which isn't committed.

| Source | Used for | Licence |
|---|---|---|
| [myWord](https://github.com/ye-kyaw-thu/myWord) by Ye Kyaw Thu | Word and word-pair counts | MIT |
| `customary.tsv`, written for this project | Spellings fixed by custom | MIT |

`model.bin` is built from both and is also under the MIT License. Keep the
credit to myWord if you pass it on.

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
