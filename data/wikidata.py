"""Names and titles from Wikidata (CC0), as language data for the engine.

  wikidata.py fetch                      download into data/raw
  wikidata.py names > data/names.tsv     which word follows which in Burmese names
  wikidata.py latin [--without FILE...]  the Latin side alone, to learn spelling
                                         from: data/raw/latin-*.txt

Everything that shares a name with a file in tests/data is left out, so that the
tests stay fair. --without leaves out the first column of more files.
"""
import collections
import hashlib
import math
import re
import sys
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).parent
RAW = HERE / "raw"
WHAT = {
    "people": "?x wdt:P27 wd:Q836.",
    "places": "?x wdt:P17 wd:Q836.",
    "titles": "{?x wdt:P495 wd:Q836} UNION {?x wdt:P407 wd:Q9228} UNION {?x wdt:P364 wd:Q9228}.",
}
QUERY = "SELECT ?x ?l WHERE {{ {} ?x rdfs:label|skos:altLabel ?l. FILTER(LANG(?l) IN ('en', 'my')) }}"
# Most lines of one kind to learn from.
MOST = 4000

NOT_BURGLISH = re.compile(
    r"\b(of|the|and|in|at|for|by|on|to|with|river|lake|bridge|islands?|school|university|college|township|district|state|"
    r"region|pagoda|temple|market|hospital|airport|station|mountain|king|queen|prince|princess|saint|sir|dr|village|north|"
    r"south|east|west|burma|myanmar|burmese|railway|national|park|point|bay|house|hotel|road|street|church|cathedral|"
    r"museum|rupees?|kyats?|cents|army|party|football|club|league|awards?|company|bank|journal|weekly|times|news|john|"
    r"william|george|james|mary|david|thomas|charles|robert|peter|paul|joseph|henry|richard|edward|michael)\b",
    re.I,
)
SYLLABLE = re.compile(r"[\u1000-\u102a\u103f](?:\u103a?\u1039[\u1000-\u1021])*[\u102b-\u1038\u103b-\u103e]*(?:[\u1000-\u1021]\u1037?\u103a[\u1037\u1038]*(?!\u1039))*")
TITLE = re.compile(r"^(ဦး|ဒေါ်|မောင်|ကို|မ|ဒေါက်တာ|ဗိုလ်|သခင်)(?=.{3})")


def tidy(text):
    text = re.sub(r"[\u200b-\u200d\u2060\ufeff]", "", text).replace("\u103a\u1037", "\u1037\u103a")
    return text.replace("ဥ်", "ဉ်").replace("ဦ", "ဦ")


def key(text):
    return re.sub(r"[^a-z\u1000-\u109f]", "", TITLE.sub("", tidy(text)).lower())


def fetch():
    def get(kind):
        url = "https://query.wikidata.org/sparql?" + urllib.parse.urlencode({"query": QUERY.format(WHAT[kind])})
        headers = {"Accept": "text/tab-separated-values", "User-Agent": "neoburglish-data/0.1"}
        with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=100) as reply:
            (RAW / f"wikidata-{kind}.tsv").write_bytes(reply.read())

    RAW.mkdir(exist_ok=True)
    with ThreadPoolExecutor() as jobs:
        list(jobs.map(get, WHAT))


def labels(kind):
    """(item, text, language) for every label."""
    for line in (RAW / f"wikidata-{kind}.tsv").read_text(encoding="utf8").splitlines()[1:]:
        item, label = line.split("\t")
        text, _, language = label.rpartition("@")
        yield item, text.strip('"'), language


def held_out(files):
    files = [*(HERE.parent / "tests/data").glob("p*-*.tsv"), *map(Path, files)]
    lines = [line for f in files for line in f.read_text(encoding="utf8").splitlines()]
    return {key(x) for line in lines for x in line.split("\t")}


def latin(files):
    banned = held_out(files)
    for kind in WHAT:
        found = set()
        for _, text, language in labels(kind):
            text = " ".join(re.sub(r"[.'’-]", " ", re.sub(r"[(\[].*?[)\]]", "", text)).split()).lower()
            plain = language == "en" and re.fullmatch(r"[a-z]+(?: [a-z]+)*", text)
            if plain and not NOT_BURGLISH.search(text) and key(text) not in banned and 3 <= len(key(text)) <= 60:
                found.add(text)
        chosen = sorted(found, key=lambda t: hashlib.sha256(t.encode()).hexdigest())[:MOST]
        (RAW / f"latin-{kind}.txt").write_text("\n".join(sorted(chosen)) + "\n")
        print(kind, len(chosen), "of", len(found), "lines", file=sys.stderr)


def split(name, words, total):
    """The most likely words of a name; None if it isn't plain Burmese."""
    parts = SYLLABLE.findall(name)
    if not parts or "".join(parts) != name:
        return None
    best = [(0.0, 0)]
    for end in range(1, len(parts) + 1):
        options = []
        for start in range(max(0, end - 5), end):
            word = "".join(parts[start:end])
            if word in words:
                options.append((best[start][0] - math.log(words[word] / total), start))
            elif end - start == 1:
                options.append((best[start][0] + 20.0, start))
        best.append(min(options))
    out, end = [], len(parts)
    while end:
        start = best[end][1]
        out.append("".join(parts[start:end]))
        end = start
    return out[::-1]


def names():
    words = collections.Counter()
    for line in (RAW / "unigram-word.txt").read_text(encoding="utf8").splitlines():
        word, n = line.split("\t")
        words[tidy(word)] += int(n)
    total = sum(words.values())
    banned = held_out([])
    for kind in ("people", "places"):
        items = collections.defaultdict(set)
        for item, text, _ in labels(kind):
            items[item].add(text)
        pairs = collections.Counter()
        for texts in items.values():
            if any(key(re.sub("ရွာ၊.*", "", t)) in banned for t in texts):
                continue
            if kind == "places":
                texts = {t.split("ရွာ၊")[0] for t in texts if "ရွာ၊" in t}
            for text in {tidy(t) for t in texts}:
                chosen = [split(part, words, total) for part in text.split()]
                if chosen and None not in chosen:
                    chain = ["", *(w for part in chosen for w in part), ""]
                    pairs.update(zip(chain, chain[1:]))
        for (a, b), n in sorted(pairs.items()):
            # A pair seen only once says more about one name than about names.
            if n > 1:
                print(kind, a, b, n, sep="\t")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["fetch"]:
            fetch()
        case ["names"]:
            names()
        case ["latin", *rest] if not rest or rest[0] == "--without":
            latin(rest[1:])
        case _:
            sys.exit(__doc__)
