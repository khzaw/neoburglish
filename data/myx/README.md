# myX spelling pack

`spelling.tsv` in this folder replaces `data/spelling.tsv`:

```sh
cargo run --release -- --spelling data/myx/spelling.tsv
```

It was learned by `src/bin/learn.rs` from two sources:

- the Latin side of half of the
  [myX Myanmar to Myanglish corpus](https://huggingface.co/datasets/DatarrX/myX-myanmar-to-myanglish-corpus)
  by Khant Sint Heinn, published by DatarrX under
  [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)
- Latin names and titles from Wikidata (CC0)

The corpus was changed: only the statistics of how each sound is spelled were
kept. This folder is under CC BY-SA 4.0, apart from the rest of the repository.
