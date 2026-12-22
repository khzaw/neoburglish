# Language data

`fetch.sh` downloads myWord at a fixed version into `raw/`, which isn't committed.

| Source | Used for | Licence |
|---|---|---|
| [myWord](https://github.com/ye-kyaw-thu/myWord) by Ye Kyaw Thu | Word and word-pair counts | MIT |
| `customary.tsv`, written for this project | Spellings fixed by custom | MIT |
| `names.tsv`, counted from [Wikidata](https://www.wikidata.org) labels | Word pairs in names of people and places | CC0 |

`model.bin` is built from all three and is under the MIT License. Keep the
credit to myWord if you pass it on.

## Names

`names.tsv` lists which word follows which in Burmese names, and how often. Names
used in `tests/data` are left out, and so are pairs seen only once. To rebuild it,
run this at <https://query.wikidata.org> and save the result as TSV, then again
with `wdt:P17` in place of `wdt:P27` for places:

```sparql
SELECT ?x ?l WHERE {
  ?x wdt:P27 wd:Q836; rdfs:label|skos:altLabel ?l.
  FILTER(LANG(?l) IN ("en", "my"))
}
```

```sh
python3 data/count_names.py data/raw/unigram-word.txt people=people.tsv places=places.tsv > data/names.tsv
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
