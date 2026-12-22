#!/usr/bin/env bash
# Downloads the language data at fixed versions and checks every file.
# Sources and licences are listed in data/README.md.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p raw

myword=https://raw.githubusercontent.com/ye-kyaw-thu/myWord/cae7aa9d38c6283356dc2afc599c62416e8107d1/dict_ver1
myg2p=https://raw.githubusercontent.com/ye-kyaw-thu/myG2P/54b5c76bb5a87fdbaaeddc1892e6ebd8f97ee225/ver2

get() { curl -sSfL --retry 3 -o "raw/$1" "$2"; }
get unigram-word.txt "$myword/unigram-word.txt" &
get bigram.aa "$myword/bigram-word.txt.small.aa" &
get bigram.ab "$myword/bigram-word.txt.small.ab" &
get bigram.ac "$myword/bigram-word.txt.small.ac" &
get myg2p.txt "$myg2p/myg2p.ver2.0.txt" &
for job in $(jobs -p); do wait "$job"; done

(cd raw && sha256sum --check --quiet) <<'SUMS'
924e7ce189c161d8ab67e25085e6c7c38b0cccff50eadbfb756f3bcf118a2e8b  unigram-word.txt
bc9a5110aff6250252e252ba3206ff0084c4d281e438abdbb5e223377a0103c2  bigram.aa
a48cd988f6d56fd173c3ff0b51144746c14df7ec2d424bf44614d5399b029bca  bigram.ab
77ad184de0557eb0d8dfee060cdb4e9beefaa7e410ec6757da12a4ad9475fdd1  bigram.ac
19353bb3b8bbbdd24feb8beca4a82c39b7764b6ca8b8f60dcb6965df1f23bd3d  myg2p.txt
SUMS
cat raw/bigram.aa raw/bigram.ab raw/bigram.ac > raw/bigram-word.txt
rm raw/bigram.aa raw/bigram.ab raw/bigram.ac
echo "data/raw is ready"
