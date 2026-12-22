# Language data

`fetch.sh` downloads these at fixed versions into `raw/`, which isn't committed.

| Source | Used for | Licence |
|---|---|---|
| [myWord](https://github.com/ye-kyaw-thu/myWord) by Ye Kyaw Thu | Word and word-pair counts | MIT |
| [myG2P 2.0](https://github.com/ye-kyaw-thu/myG2P) by Ye Kyaw Thu and others | Pronunciations | CC BY-NC-SA 4.0 |
| `customary.tsv`, written for this project | Spellings fixed by custom | Same as the code |

`model.bin` is built from all three. Because it includes myG2P data, treat it as
CC BY-NC-SA 4.0: credit the sources, non-commercial use only, share alike.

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
