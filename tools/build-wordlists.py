import json, glob, re, sys, hashlib

def load(pat, field):
    out = []
    for f in sorted(glob.glob(pat)):
        try:
            d = json.load(open(f))
        except Exception as e:
            print("skip", f, e, file=sys.stderr); continue
        for r in d.get("results", []):
            v = r.get(field)
            if v: out.append(v)
    return out

GEN_RE = re.compile(r'^[A-Z][a-z]{3,13}$')
EPI_RE = re.compile(r'^[a-z]{4,14}$')

genera = sorted({g for g in load("gbif/GENUS_*.json", "canonicalName") if GEN_RE.match(g)})
species = load("gbif/SPECIES_*.json", "canonicalName")
epithets = sorted({p[1] for p in (s.split() for s in species) if len(p) == 2 and EPI_RE.match(p[1])})

def select(pool, n):
    # one candidate per 4-char prefix: the shortest, ties broken alphabetically
    best = {}
    for w in pool:
        k = w[:4].lower()
        if k not in best or (len(w), w) < (len(best[k]), best[k]):
            best[k] = w
    cands = sorted(best.values())
    if len(cands) < n:
        return None, len(cands)
    # even stride, so the result keeps alphabetic spread and is deterministic
    idx = [round(i * (len(cands) - 1) / (n - 1)) for i in range(n)]
    picked = sorted({cands[i] for i in idx})
    j = 0
    while len(picked) < n:            # stride collisions, if any
        if cands[j] not in picked: picked.append(cands[j])
        j += 1
    return sorted(picked)[:n], len(cands)

print("raw genera   :", len(genera))
print("raw epithets :", len(epithets))
G, gp = select(genera, 2048)
E, ep = select(epithets, 2048)
print("distinct 4-prefixes -> genera:", gp, " epithets:", ep)
if G is None or E is None:
    print("INSUFFICIENT POOL"); sys.exit(1)

for name, L in (("GENERA", G), ("EPITHETS", E)):
    assert len(L) == 2048 == len(set(L))
    assert len({w[:4].lower() for w in L}) == 2048, name + " prefix collision"
    assert L == sorted(L)
    print("%-9s ok  n=%d  shortest=%s  longest=%s  sha=%s" % (
        name, len(L), min(L, key=len), max(L, key=len),
        hashlib.sha256("\n".join(L).encode()).hexdigest()[:16]))

json.dump({"genera": G, "epithets": E}, open("lists.json", "w"))
print("wrote lists.json")
