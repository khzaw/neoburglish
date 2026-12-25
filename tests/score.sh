#!/usr/bin/env bash
# Scores the engine, and fails if it does worse than before on any kind of text.
# Each line has the least share of first choices that must be right, in percent.
# Raise it when a change makes the engine better. Build the model first.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f data/raw/chat-test.tsv ] || python3 tests/data/make_chat.py

worse=0
while read -r least file; do
  cargo run --quiet --release -- --least "$least" eval "$file" < /dev/null || worse=1
done <<'SCORES'
94 tests/data/phrases.tsv
90 tests/data/mixed.tsv
50 data/raw/chat-test.tsv
46 tests/data/people-test.tsv
24.5 tests/data/places-test.tsv
SCORES
exit "$worse"
