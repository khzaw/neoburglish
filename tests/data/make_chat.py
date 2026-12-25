"""Builds the chat tests from the myX corpus (CC BY-SA 4.0), which isn't kept here.

Usage: make_chat.py

Downloads the corpus at a fixed version into data/raw. Pairs are split by a hash
of the Burmese text, like the names. Improve the engine using the "dev" half
only. The "test" half is for scoring and should not be read.
"""
import csv
import hashlib
import io
import re
import urllib.request
from pathlib import Path

CORPUS = (
    "https://huggingface.co/datasets/DatarrX/myX-myanmar-to-myanglish-corpus"
    "/resolve/af5e7f856b8172d439ad41cf4136d217dee7c4c0/data.csv"
)
SHA256 = "6f3adba4cd43dd5e9e9cd79fb64a17bad806a4cfcf2d6225fc2fa2edc5a42383"
RAW = Path(__file__).parents[2] / "data/raw"

data = urllib.request.urlopen(CORPUS, timeout=60).read()
if hashlib.sha256(data).hexdigest() != SHA256:
    raise SystemExit("the corpus isn't the expected version")

pairs = set()
for row in csv.DictReader(io.StringIO(data.decode("utf-8-sig"))):
    latin, burmese = (re.sub(r"\s+", " ", row[x]).strip() for x in ("myanglish", "myanmar"))
    if latin and burmese:
        pairs.add((latin, burmese))

RAW.mkdir(parents=True, exist_ok=True)
key = lambda pair: hashlib.sha256(pair[1].encode()).hexdigest()
for half, side in (("dev", 0), ("test", 1)):
    chosen = [p for p in sorted(pairs, key=lambda p: (key(p), p)) if int(key(p)[-1], 16) % 2 == side]
    out = RAW / f"chat-{half}.tsv"
    out.write_text("".join(f"{a}\t{b}\n" for a, b in chosen), encoding="utf8")
    print(out.name, len(chosen), "of", len(pairs))
