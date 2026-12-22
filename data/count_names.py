"""Counts which words follow each other in Burmese names from Wikidata (CC0).

Usage: count_names.py <unigram-word.txt> <kind>=<labels.tsv>... > names.tsv

Each labels file is the result of a Wikidata query for ?x ?l, with English and
Burmese labels together; see README.md. Every item that shares a name with a
file in tests/data is left out, so the tests stay fair. Pairs seen only once are
left out too.
"""
import collections
import math
import re
import sys
from pathlib import Path

SYLLABLE = re.compile(r"[\u1000-\u102a\u103f](?:\u103a?\u1039[\u1000-\u1021])*[\u102b-\u1038\u103b-\u103e]*(?:[\u1000-\u1021]\u1037?\u103a[\u1037\u1038]*(?!\u1039))*")
TITLE = re.compile(r"^(ဦး|ဒေါ်|မောင်|ကို|မ|ဒေါက်တာ|ဗိုလ်|သခင်)(?=.{3})")


def tidy(text):
    text = re.sub(r"[\u200b-\u200d\u2060\ufeff]", "", text).replace("\u103a\u1037", "\u1037\u103a")
    return text.replace("ဥ်", "ဉ်").replace("ဦ", "ဦ")


def key(text):
    return re.sub(r"[^a-z\u1000-\u109f]", "", TITLE.sub("", tidy(text)).lower())


def main():
    words = {}
    for line in Path(sys.argv[1]).read_text(encoding="utf8").splitlines():
        word, n = line.split("\t")
        words[tidy(word)] = words.get(tidy(word), 0) + int(n)
    total = sum(words.values())
    tests = Path(__file__).parent.parent / "tests/data"
    held_out = {key(x) for f in tests.glob("p*-*.tsv") for l in f.read_text(encoding="utf8").splitlines() for x in l.split("\t")}

    def split(name):
        """The most likely words of a name; None if it isn't plain Burmese."""
        parts = SYLLABLE.findall(name)
        if not parts or "".join(parts) != name:
            return None
        best = [(0.0, None)]
        for end in range(1, len(parts) + 1):
            options = []
            for start in range(max(0, end - 5), end):
                word = "".join(parts[start:end])
                if word in words:
                    cost = -math.log(words[word] / total)
                elif end - start == 1:
                    cost = 20.0
                else:
                    continue
                options.append((best[start][0] + cost, start))
            best.append(min(options))
        out, end = [], len(parts)
        while end:
            start = best[end][1]
            out.append("".join(parts[start:end]))
            end = start
        return out[::-1]

    for arg in sys.argv[2:]:
        kind, files = arg.split("=")
        labels = collections.defaultdict(set)
        for file in files.split(","):
            for line in Path(file).read_text(encoding="utf8").splitlines()[1:]:
                item, label = line.split("\t")
                labels[item].add(re.sub(r'^"|"@\w+$', "", label))
        names = set()
        for item, texts in labels.items():
            if any(key(re.sub("ရွာ၊.*", "", t)) in held_out for t in texts):
                continue
            for text in texts:
                if kind == "places":
                    if "ရွာ၊" not in text:
                        continue
                    text = text.split("ရွာ၊")[0]
                names.add((item, tidy(text)))
        pairs = collections.Counter()
        for _, name in sorted(names):
            chosen = [split(part) for part in name.split()]
            if not chosen or None in chosen:
                continue
            chain = [""] + [w for part in chosen for w in part] + [""]
            pairs.update(zip(chain, chain[1:]))
        print(kind, len(names), "names,", len(pairs), "pairs", file=sys.stderr)
        for (a, b), n in sorted(pairs.items()):
            if n > 1:
                print(kind, a, b, n, sep="\t")


main()
