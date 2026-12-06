#!/usr/bin/env python3
"""Generate the binomen wordlists from the GBIF backbone taxonomy.

    tools/fetch-gbif.sh GENUS   11 gbif
    tools/fetch-gbif.sh SPECIES 14 gbif
    tools/build-wordlists.py

Writes `wordlists/genera.txt`, `wordlists/epithets.txt` and `src/wordlist.rs`.
The text files are the auditable artefact; a test asserts the generated Rust
still matches them.

These lists are generated and never hand-written. A fabricated taxon would be
a permanent, user-visible error, so the authority is the register rather than
anybody's memory.

Selection is deterministic, so the output can be reproduced rather than
trusted:
  1. keep accepted taxa whose name is plain ASCII of 4-14 characters,
  2. for each distinct four-character prefix keep the shortest name, ties
     broken alphabetically — the prefix property BIP-39 has, for the same
     reason: four letters should identify a word,
  3. draw exactly 2048 by even stride, preserving alphabetic spread,
  4. sort, and assert every invariant before writing anything.
"""

import glob
import hashlib
import json
import os
import re
import sys

WANT = 2048
GEN_RE = re.compile(r"^[A-Z][a-z]{3,13}$")
EPI_RE = re.compile(r"^[a-z]{4,14}$")
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def load(pattern, field):
    out = []
    for path in sorted(glob.glob(pattern)):
        try:
            with open(path) as fh:
                page = json.load(fh)
        except Exception as exc:                      # a half-written page
            print("skip %s: %s" % (path, exc), file=sys.stderr)
            continue
        for rec in page.get("results", []):
            value = rec.get(field)
            if value:
                out.append(value)
    return out


def select(pool, want):
    """One candidate per four-character prefix, then an even stride."""
    best = {}
    for word in pool:
        key = word[:4].lower()
        if key not in best or (len(word), word) < (len(best[key]), best[key]):
            best[key] = word
    cands = sorted(best.values())
    if len(cands) < want:
        raise SystemExit("only %d distinct prefixes, need %d" % (len(cands), want))
    idx = [round(i * (len(cands) - 1) / (want - 1)) for i in range(want)]
    picked = sorted(set(cands[i] for i in idx))
    spare = 0
    while len(picked) < want:                         # stride collisions
        if cands[spare] not in picked:
            picked.append(cands[spare])
        spare += 1
    return sorted(picked)[:want], len(cands)


def check(name, words):
    assert len(words) == WANT, "%s: %d entries" % (name, len(words))
    assert len(set(words)) == WANT, "%s: duplicates" % name
    assert words == sorted(words), "%s: not sorted" % name
    prefixes = set(w[:4].lower() for w in words)
    assert len(prefixes) == WANT, "%s: four-character prefix collision" % name


def rust_array(name, words):
    rows = ""
    for i in range(0, len(words), 4):
        rows += "    " + " ".join('"%s",' % w for w in words[i : i + 4]) + "\n"
    return "pub static %s: [&str; %d] = [\n%s];\n" % (name, len(words), rows)


HEADER = '''//! Wordlists for the `binomen` hash encoding — 2048 entries each.
//!
//! **Generated, never hand-written.** Source: the GBIF backbone taxonomy,
//! accepted taxa under class Gastropoda (GBIF usageKey 225). Rebuild with
//! `tools/build-wordlists.py`; the plain-text originals are in `wordlists/`
//! and a test asserts this file still matches them.
//!
//! A fabricated taxon here would be a permanent, user-visible error, which is
//! why this file comes from an authoritative register rather than from memory.
//!
//! Selection is deterministic: of all accepted gastropod genera surviving a
//! filter to plain ASCII of 4-14 characters, the shortest name is kept for
//! each distinct four-character prefix, and 2048 are drawn by even stride so
//! the list keeps its alphabetic spread. Epithets are selected the same way
//! from gastropod species names.
//!
//! Invariants, all enforced by test: exactly 2048 entries, sorted, unique, and
//! unique in the first four characters so a four-letter prefix identifies a
//! word unambiguously.

/// Entries per wordlist.
///
/// A `const` so the bit arithmetic in `taxon` stays compile-time, while the
/// lists themselves are `static`: a `const` array of this size is inlined at
/// every use site, duplicating 2048 string references each time. A test
/// asserts the two agree.
pub const WORDLIST_LEN: usize = 2048;

'''


def main():
    genera_pool = sorted({g for g in load("gbif/GENUS_*.json", "canonicalName") if GEN_RE.match(g)})
    species = load("gbif/SPECIES_*.json", "canonicalName")
    epithet_pool = sorted(
        {p[1] for p in (s.split() for s in species) if len(p) == 2 and EPI_RE.match(p[1])}
    )
    if not genera_pool or not epithet_pool:
        raise SystemExit("no input — run tools/fetch-gbif.sh first")

    print("pool: %d genera, %d epithets" % (len(genera_pool), len(epithet_pool)))
    genera, gp = select(genera_pool, WANT)
    epithets, ep = select(epithet_pool, WANT)
    print("distinct four-character prefixes: %d genera, %d epithets" % (gp, ep))

    check("genera", genera)
    check("epithets", epithets)

    for name, words in (("genera", genera), ("epithets", epithets)):
        text = "\n".join(words) + "\n"
        with open(os.path.join(ROOT, "wordlists", "%s.txt" % name), "w") as fh:
            fh.write(text)
        print("%-9s sha256 %s" % (name, hashlib.sha256(text.encode()).hexdigest()))

    with open(os.path.join(ROOT, "src", "wordlist.rs"), "w") as fh:
        fh.write(HEADER + rust_array("GENERA", genera) + "\n" + rust_array("EPITHETS", epithets))
    print("wrote src/wordlist.rs")
    print("now run: cargo test --release && cargo run --example vectors --release")


if __name__ == "__main__":
    main()
