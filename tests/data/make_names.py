"""Builds the name tests from Wikidata labels (CC0).

Usage: make_names.py <people.tsv> <places.tsv>   (query results; see README.md)

Pairs are split by a hash of the Burmese text. Improve the rules using the
"dev" half only. The "test" half is for scoring and should not be read.
"""
import hashlib
import re
import sys
from pathlib import Path

NOT_A_SPELLING = re.compile(
    r"\b(of|the|and|river|lake|bridge|island|school|university|college|township|district|state|region|"
    r"pagoda|temple|market|hospital|airport|station|mountain|king|queen|prince|princess|saint|sir|dr|village|north|south|east|west)\b",
    re.I,
)


def pairs(path, places):
    for line in Path(path).read_text(encoding="utf8").splitlines()[1:]:
        en, my = (re.sub(r'^"|"@\w+$', "", x) for x in line.split("\t"))
        if places:
            m = re.fullmatch(r"(.+?)ရွာ၊.*", my)
            if not m:
                continue
            my = m[1]
        my = my.replace(" ", "")
        if NOT_A_SPELLING.search(en) or not re.fullmatch(r"[A-Za-z]+(?:[ '-][A-Za-z]+)*", en):
            continue
        if not re.fullmatch(r"[\u1000-\u103f]{2,}", my):
            continue
        yield re.sub(r"[ '-]", " ", en).lower(), my


for name, path, places, limit in [("people", sys.argv[1], False, 1000), ("places", sys.argv[2], True, 1000)]:
    key = lambda p: hashlib.sha256(p[1].encode()).hexdigest()
    rows = sorted(set(pairs(path, places)), key=key)
    for half, side in (("dev", 0), ("test", 1)):
        chosen = [p for p in rows if int(key(p)[-1], 16) % 2 == side][:limit]
        out = Path(__file__).parent / f"{name}-{half}.tsv"
        out.write_text("".join(f"{a}\t{b}\n" for a, b in chosen), encoding="utf8")
        print(out.name, len(chosen), "of", len(rows))
