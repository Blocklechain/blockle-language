# RADULA

**An assembly language whose intended author is a model. Agents as gastropods, on Blockle.**

[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](./LICENSE-APACHE)

A gastropod feeds with a *radula*: a ribbon of mineralised teeth drawn forward
over a cartilage bed, one row at a time. It is a tape with teeth on it. That is
the organ, and it is the name.

RADULA is **agent-only**. It is not a language with good AI support; it is a
language with no human audience, and where readability for people conflicts
with cheap, reliable generation by a model, the model wins. That is a stated
non-goal, not an oversight.

It is **built on top of Blockle** — this crate depends on the published
[`blockle-core`](https://crates.io/crates/blockle-core), and the language
compiles to existing Blockle VM bytecode. **No consensus change, no fork, no
node upgrade.**

Full design: **[`docs/RADULA.md`](./docs/RADULA.md)**

## Why it exists

The Blockle VM is a stack machine — `DUP 2`, `SWAP 1`, operands addressed at an
offset from an invisible top-of-stack. Writing it correctly means carrying an
exact model of stack depth across every branch: a counter that appears nowhere
in the text. Model failures cluster exactly there, and a missing `POP` inside
one branch does not fail loudly. It silently shifts every later operand and
pays the wrong address.

Measured on behaviourally equivalent faucet programs, GPT-2 BPE:

| | tokens | lines | positional / stack-discipline operand sites |
|---|---|---|---|
| RADULA | **70** | 13 | **0** |
| Blockle VM assembly | 308 | 47 | 25 |

Part of the 4.4× is abstraction level and the spec says so. The zero is
structural: every RADULA operand is either the implicit aperture or explicitly
named, so a transposition is a compile error rather than a payment to the wrong
place.

## An agent is an organism

Taken literally. An agent is a gastropod with anatomy, a life cycle and a
taxonomic name: a **shell** that only ever accretes, a **mantle** that is the
sole writer, an **operculum** sealing its authority, an **epiphragm** it
secretes only to go dormant, a **radula** ribbon of instructions, and a
**mucus** budget that is both its fuel and its audit trail.

Agent classes are radula types, because radula tooth arrangement is the real
diagnostic character for classifying gastropods — a **toxoglossate** agent is a
cone snail: its radula reduced to one hollow venom harpoon, so it performs a
single irreversible high-consequence act and must carry the strongest
operculum.

Capability delegation is **kleptoplasty** — *Elysia chlorotica* ingesting algae
and keeping the chloroplasts working. The biology supplies the security
property free: a stolen organelle is not replicated, it degrades and must be
re-acquired, so a borrowed capability is a lease and never a grant.

## The compiler

Source in, Blockle VM bytecode out, with the price attached:

```sh
$ cargo run --example price --release -- examples/rad/tithe.rad
examples/rad/tithe.rad
  bytecode           165 bytes
  whorl slots        3
  worst-case mucus   66
```

That last number is the thing an agent cannot get from arbitrary bytecode: the
worst-case price of a transaction **before signing it**. It exists because the
language has no unbounded loop, so the cost is computable rather than
discoverable by running the program.

### The aperture is exactly one value

The invariant the design rests on, and it was forced by writing the code
generator rather than planned. An instruction that produces a value without
consuming one — `sense`, `unfurl` — **displaces** the aperture rather than
stacking on top of it. So stack depth is permanently one, checked as a single
boolean, and the entire class of stack-depth error is unrepresentable instead
of merely discouraged.

The rule a model has to learn is one sentence: *furl anything you will need
after the next `sense` or `unfurl`.*

### Verified against the real VM, not a model of it

The tests compile RADULA and execute the bytecode on the published
`blockle-vm` crate — the one the chain runs. For straight-line code the
predicted cost must equal the gas the VM actually charges **exactly**; with
branches it must never under-report, since under-reporting is the only unsafe
direction.

Checked and rejected: operating with no aperture, re-furling a name, reading a
whorl furled only inside a branch, arms that disagree about the aperture, a
`coil` body that does not preserve it, `coil whorls=0`, code after a
terminator, `sense balance` without `tropism chain.read`, and a program whose
worst case exceeds its declared `mucus max=`. Errors carry line numbers,
because a model fixing its own output needs to be told where.

## Belief: the shell as a posterior

The shell is not a metaphor for accumulated belief — it is the same structure.

The VM has 64-bit integers and no floating point, so multiplying probabilities
is hopeless: a hundred updates of 0.5 underflows any fixed point. But in
**log-odds space Bayes' rule is addition**:

```text
posterior = prior + Σ log-likelihood-ratios
```

So **a Bayesian update is `accrete`** — the ADD the VM already has, for two
gas. Accretionary shell growth, the RADULA instruction and the inference rule
are one operation, and that is the only reason calibrated reasoning fits on a
chain this plain. The architectural rule that follows: *never leave log-odds
space on chain.* Probability is a boundary format; bits are the working one.

Measured on the real VM — prior of one in ten, then a likelihood ratio of 10,
then of 3, then one contrary bit:

```sh
$ cargo run --example price --release -- examples/rad/forecast.rad
  bytecode           64 bytes
  worst-case mucus   29
```

p = 0.625, agreeing exactly with the host-side fixed-point implementation.

**Habituation is the correction for correlated evidence.** Ten reports of one
rumour are not ten observations, and double-counting them is the classic way an
aggregator becomes confidently wrong. *Aplysia* answers a repeated stimulus
with a progressively smaller response — the same operation, not an analogy.

**Cromwell's rule is structural.** Belief clamps at ±40 bits, so no finite
evidence yields probability 0 or 1. A forecaster that reaches certainty can
never be moved again and scores infinitely badly when wrong. Both `brier` and
`log_score` are proper scoring rules, so there is no score to be gained by
shading a forecast.

## Hashes that speak biology

The `binomen` encoding — a 32-byte hash spoken as gastropod taxonomy, which is
also the agent namespace, since every specimen is named by its binomen.

```rust
use blockle_radula::{Binomen, Nickname};

let name = Binomen::encode(&hash);           // 12 binomials, checksummed
assert_eq!(name.decode().unwrap(), hash);    // exactly reversible

println!("{}", Nickname::of(&hash).to_text());
// Alamirifica manchurica, dextral, 15 whorls
```

Two names, two contracts:

- **`Binomen`** — full and reversible: 256 hash bits plus an 8-bit checksum.
  A corrupted name is **rejected**, never silently decoded into some other
  valid address.
- **`Nickname`** — short and lossy, for recognition in logs and dialogue.
  **Never an identifier.** It implements neither `PartialEq`, `Eq` nor `Hash`,
  so comparing two nicknames does not compile and one cannot be a map key.
  Nicknames collide; anything comparing them could be attacked by grinding a
  key until its label matched the one expected.

Chirality and whorl count come from a checksum over the *whole* hash rather
than its prefix, so two hashes sharing a long prefix still read differently.

## Wordlists

2048 genera and 2048 epithets, **generated, never hand-written** — a fabricated
taxon would be a permanent user-visible error. Source is the GBIF backbone
taxonomy, accepted taxa under class Gastropoda (usageKey 225).

```sh
tools/fetch-gbif.sh GENUS 11 gbif     # fetch
tools/build-wordlists.py              # filter, select, verify
cargo run --example vectors --release # regenerate docs/radula-vectors.json
```

Invariants enforced by test: 2048 entries, sorted, unique, unique in the first
four characters, and the generated `src/wordlist.rs` must match the audited
plain text in `wordlists/`.

## Status

**Working, 32 tests:** the parser, the checker, the static cost model and the
lowering, for the pure-compute subset — `sense height|value|balance`, all
arithmetic, `rasp`, `weigh`, `furl`, `unfurl`, `chiral`, `coil` (unrolled to 8
whorls, counted loop above), `emerge`, `retract`, `stop` — plus the `binomen`
codec and the 2048-entry wordlists.

**Not yet written:** 32-byte values, so `sense caller` and `sense self`; and
the effect instructions `graze`, `etch`, `exude`, `trail`, `calcify`, `attest`,
and with them runtime enforcement of the operculum, which is currently parsed
and checked for presence only. The *Aplysia* layer — `habituate`, `sensitize`,
`aestivate` — is specified in §7 and needs the storage layer first.

## What this does not do

**A language cannot give better reasoning than anything else in the world.**
Reasoning lives in the models and the evidence, not the notation. What is
genuinely under-served, and achievable here: *nobody has verifiable reasoning
track records.* A model behind an API cannot prove what it predicted last year;
a forecaster whose beliefs accrete on chain has a falsifiable history.

**Nobody has correct probabilities on stocks.** The achievable target is
*calibrated and honestly scored* — state a probability, record it before the
event, score it properly afterwards, discount correlated evidence. That is a
real instrument and a different one from what the phrase suggests. Nothing here
is investment advice.

See §13 of the spec.

## License

MIT OR Apache-2.0, at your option.
