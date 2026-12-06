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

## What is implemented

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

Implemented and tested (10 tests): the codec, the wordlists, the type-level
safety rule. **The compiler is specified but not written** — parser, type
checker, lowering, and static mucus accounting are §§4–10 and §11 of the spec.

## License

MIT OR Apache-2.0, at your option.
