"""What Voice of America's news teaches: where Burmese writers put spaces, and
how common each English word is.

  voa.py fetch                       download into data/raw (440 MB)
  voa.py spaces > data/spaces.tsv    how readily a space comes after and before
                                     each word; needs data/raw from fetch.sh
  voa.py english > data/english.tsv  the most common English words

VOA's articles are in the public domain. They come from Multilingual Open Text,
https://github.com/bltlab/mot, a collection under CC BY 4.0.
"""
import collections
import hashlib
import json
import math
import re
import sys
import tarfile
import urllib.request
from concurrent.futures import ProcessPoolExecutor

from wikidata import RAW, split, tidy

URL = "https://github.com/bltlab/mot/releases/download/v1.11/"
# The English is for people who are learning it, so it uses everyday words.
BURMESE_NEWS = "mya_burmese_voanews.tgz"
ENGLISH_NEWS = "eng_learningenglish_voanews.tgz"
SHA256 = {
    BURMESE_NEWS: "be8f184fea811c0a3f88a8a38266ab8afedba127f60eb24a8565f3444c17e3f8",
    ENGLISH_NEWS: "be1ead183a10e59937f1d1d5ba7707495bfa8ccbe8d70594f7f2ba8665806bb8",
}
# Paragraphs left out, to score the table with.
HELD_OUT = 3000
# Rarer words count as any other word.
RARE = 80

# Everyday words that news hardly uses, and words that are used the same way.
LIKE = {
    **dict.fromkeys(("နော်", "ကွယ်", "ဟယ်", "ဟေ့", "ကွ", "ကွာ", "ဗျို့"), "ပေါ့"),
    **{"ငါ": "သူ", "ငါ့": "သူ့", "နင်": "သူ", "နင့်": "သူ့"},
    "နေကောင်း": "အဆင်ပြေ",
}

# Older articles are in Zawgyi, which puts other letters in the same places.
ZAWGYI = re.compile(
    r"(?:^|[^\u1000-\u102a\u103b-\u103f\u1050-\u1055\u105a-\u105d\u1061\u1065\u1066\u106e-\u1070\u1075-\u1081\u108e])\u1031"
    r"|\u1039(?![\u1000-\u1021])|[\u1033\u1034\u1060-\u1064\u1066-\u1071\u1085-\u1097]|\u103a[\u102d-\u1032\u103b-\u103e]"
)
BURMESE = re.compile(r"[\u1000-\u103f]+(?: [\u1000-\u103f]+)*")
# A mark ends a phrase too. Someone who leaves it out would put a space.
MARK = re.compile(r" ?[၊။][၊။ ]*(?=[\u1000-\u103f])")


def fetch():
    for name, wanted in SHA256.items():
        with urllib.request.urlopen(URL + name) as reply:
            data = reply.read()
        if hashlib.sha256(data).hexdigest() != wanted:
            sys.exit(f"{name} has changed")
        (RAW / name).write_bytes(data)


def articles(name):
    """Every paragraph of a collection."""
    with tarfile.open(RAW / name, "r|gz") as files:
        for file in files:
            if file.isfile() and "/article/" in file.name:
                yield from json.load(files.extractfile(file)).get("paragraphs") or []


def paragraphs():
    """Unicode paragraphs that are nearly all Burmese, in no special order."""
    found = set()
    for text in articles(BURMESE_NEWS):
        text = tidy(" ".join(text.split()))
        letters = len(re.findall(r"[\u1000-\u109f]", text))
        if letters >= 40 and letters >= 0.7 * len(text) and not ZAWGYI.search(text):
            found.add(text)
    return sorted(found, key=lambda t: hashlib.sha256(t.encode()).hexdigest())


def unigrams():
    words = collections.Counter()
    for line in (RAW / "unigram-word.txt").read_text(encoding="utf8").splitlines():
        word, n = line.split("\t")
        words[tidy(word)] += int(n)
    return words


def name_words():
    """The words that are far more common in people's names than in text."""
    names, words = collections.Counter(), unigrams()
    for line in (RAW.parent / "names.tsv").read_text(encoding="utf8").splitlines():
        kind, word, _, n = line.split("\t")
        if kind == "people" and word:
            names[word] += int(n)
    share = sum(names.values()) / sum(words.values())
    return {word for word, n in names.items() if n > 10 * share * words[word]}


def count(texts):
    """(word, next word) -> [times together, times with a space between]"""
    words = unigrams()
    total = sum(words.values())
    pairs = collections.defaultdict(lambda: [0, 0])
    for text in texts:
        for run in BURMESE.findall(MARK.sub(" ", text)):
            spaces, at = set(), 0
            for part in run.split():
                at += len(part)
                spaces.add(at)
            chosen = split(run.replace(" ", ""), words, total) or []
            at = 0
            for a, b in zip(chosen, chosen[1:]):
                at += len(a)
                pairs[a, b][at in spaces] += 1
    return dict(pairs)


def fit(pairs):
    """Logistic regression: usual + after[a] + before[b], by Newton's method."""
    seen = [collections.Counter(), collections.Counter()]
    for pair, n in pairs.items():
        for side in (0, 1):
            seen[side][pair[side]] += sum(n)
    known = [{w for w, n in s.items() if n >= RARE} for s in seen]
    cases = collections.defaultdict(lambda: [0, 0])
    for pair, n in pairs.items():
        case = cases[tuple(w if w in known[side] else "" for side, w in enumerate(pair))]
        case[0] += n[0]
        case[1] += n[1]
    usual, weights = 0.0, [collections.defaultdict(float), collections.defaultdict(float)]
    for step in range(45):
        slope, curve = collections.Counter(), collections.Counter()
        for pair, (without, spaced) in cases.items():
            p = 1 / (1 + math.exp(-usual - weights[0][pair[0]] - weights[1][pair[1]]))
            word = pair[step % 3] if step % 3 < 2 else None
            slope[word] += spaced - p * (without + spaced)
            curve[word] += p * (1 - p) * (without + spaced)
        if step % 3 == 2:
            usual += slope[None] / curve[None]
            continue
        side = weights[step % 3]
        for word in slope:
            if word:
                side[word] += max(-2, min(2, (slope[word] - side[word]) / (curve[word] + 1)))
    return usual, *weights


def spaces():
    texts = paragraphs()[HELD_OUT:]
    with ProcessPoolExecutor() as jobs:
        counts = list(jobs.map(count, [texts[i : i + 3000] for i in range(0, len(texts), 3000)]))
    train = collections.defaultdict(lambda: [0, 0])
    for part in counts:
        for pair, n in part.items():
            train[pair][0] += n[0]
            train[pair][1] += n[1]
    usual, after, before = fit(train)
    for word, other in LIKE.items():
        after[word], before[word] = after[other], before[other]
    names = name_words()
    print("# How readily a space comes after and before a word: <word><tab><after><tab><before>")
    print("# `*` is any other word, and `name` marks words that are mostly parts of people's names.")
    print("# Learned by data/voa.py from Voice of America's Burmese news (public domain).")
    print(f"*\t{usual:.1f}\t0")
    for word in sorted(after.keys() | before.keys()):
        weights = [round(side.get(word, 0), 1) + 0.0 for side in (after, before)]
        if word and (word in names or max(map(abs, weights)) >= 0.3):
            print(word, *(f"{x:g}" for x in weights), *["name"] * (word in names), sep="\t")


# How many English words to list, and the ones that aren't English.
ENGLISH_WORDS = 10000
NOT_ENGLISH = {"kyat", "kyats"}
# Words in lowercase, as those with a capital are often names, and I, I'm, I'll.
ENGLISH = re.compile(r"(?<![\w'-])(?:[a-z]+|I)(?:'(?:t|m|d|re|ve|ll))?(?![\w'-])")


def english():
    words = collections.Counter()
    for text in articles(ENGLISH_NEWS):
        words.update(word.lower() for word in ENGLISH.findall(text.replace("\u2019", "'")))
    total = sum(words.values())
    for word in list(words):
        if word in NOT_ENGLISH or (len(word) == 1 and word not in "ai"):
            del words[word]
    print("# How rare each English word is: <word><tab><-ln of its share of all words>")
    print("# Counted by data/voa.py in Voice of America's Learning English (public domain).")
    for word, n in sorted(words.most_common(ENGLISH_WORDS)):
        print(f"{word}\t{-math.log(n / total):.1f}")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["fetch"]:
            fetch()
        case ["spaces"]:
            spaces()
        case ["english"]:
            english()
        case _:
            sys.exit(__doc__)
