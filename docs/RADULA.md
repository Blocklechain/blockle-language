# RADULA

**An assembly language whose intended author is a model.**

A gastropod feeds with a *radula*: a ribbon of mineralised teeth drawn forward
over a cartilage bed, one row at a time. It is a tape with teeth on it. That is
the organ, and it is the name.

RADULA compiles to existing Blockle VM bytecode. **It changes no consensus
rule.** Nothing here requires a fork, a new opcode, or a node upgrade.

**It is agent-only.** Not a language with good AI support — a language with no
human audience. Where readability for people conflicts with cheap, reliable
generation by a model, the model wins. That is a stated non-goal rather than an
oversight, and it is what licenses most of the decisions below: a human would
want fewer keywords and more inference, and would be wrong to.

The three things being optimised are *generation* (a model emitting a correct
program first time), *use* (an agent reading and executing one), and *creation*
(an agent authoring another agent). They pull in the same direction, which is
toward making every dependency visible in the token stream.

---

## 1. Why this exists

The Blockle VM is a stack machine. `DUP 2`, `SWAP 1`, `POP`, and every operand
addressed as an offset from an invisible top-of-stack. Writing it correctly
means carrying an exact model of stack depth across every branch — a counter
that appears nowhere in the text.

That is close to the worst possible shape for a language model. Model failures
cluster where correctness depends on invisible global state rather than on the
visible token stream, and a missing `POP` inside one branch does not fail
loudly — it silently shifts every subsequent operand by one. The program still
assembles. It still runs. It pays the wrong address.

RADULA removes the counter rather than asking for better bookkeeping.

### Measured, not asserted

Two behaviourally equivalent programs — a faucet that pays 5 BLOCK at most once
per 600 blocks per claimant — tokenised with the GPT-2 BPE tokeniser:

| | tokens | lines | positional / stack-discipline operand sites |
|---|---|---|---|
| RADULA | **70** | 13 | **0** |
| Blockle VM assembly | 308 | 47 | 25 |

Part of the 4.4× is abstraction level rather than encoding, and that should be
said plainly: RADULA is a higher-level surface, so some of the gap is simply
that one line does more. The number that is *purely* structural is the last
column. Twenty-five sites where a transposed or omitted operand changes
behaviour silently, against zero — because every RADULA operand is either the
implicit aperture or explicitly named.

A transposed named operand is a compile error. A transposed positional one is a
payment to the wrong place.

---

## 2. Biology that carries weight

Each metaphor is used because the biological mechanism and the computational
one share a structure. Where that is not true, the metaphor is not used.

| RADULA | Gastropod | Why it is the same thing |
|---|---|---|
| append-only values | shell accretion at the aperture | growth adds; earlier whorls are never rewritten |
| `retract` (abort) | withdrawal into the shell | the defensive response to a noxious stimulus |
| `calcify` (hash) | calcification of nacre | a one-way hardening |
| mucus (gas) | locomotion mucus | famously the dominant metabolic cost of moving |
| operculum (capability) | the trapdoor sealing the aperture | one object that closes one opening |
| `coil whorls=n` | whorls of the shell | growth in a finite, countable number of turns |
| chirality (branch) | dextral vs sinistral coiling | a genuine one-bit body plan |
| `aestivate` (suspend) | aestivation | dormancy that preserves state |
| `habituate` | *Aplysia* gill-withdrawal habituation | a repeated stimulus stops provoking work |

### Why the gastropod, specifically

*Aplysia californica* is a sea slug, and it is the animal in which the cellular
basis of learning and memory was established — habituation, sensitization and
classical conditioning in an identified neural circuit.

An agentic language needs exactly those two primitives: **stop repeating work
that produced the same result**, and **raise caution after harm**. RADULA takes
them from the animal that taught them to us. The choice of clade is not
decoration; it is where the control-flow model comes from.

### An agent is an organism, not a process

Take this literally. An agent built on RADULA **is a gastropod**. It has
anatomy, a life cycle, and a taxonomic name, and its faculties are organs —
each chosen because the biological mechanism and the computational one are the
same mechanism.

| Organ | The agent's faculty |
|---|---|
| **shell** | its state — append-only, one whorl per growth increment |
| **mantle** | the only tissue that appends; nothing else may write |
| **aperture** | the writable frontier, and the only one |
| **columella** | the axis the whorls wind on — its identity spine |
| **operculum** | the permanent seal over the aperture: a capability |
| **epiphragm** | a temporary seal, secreted only for dormancy |
| **radula** | its instruction ribbon |
| **odontophore** | the bed the ribbon is drawn over — fetch and decode |
| **foot** | locomotion: how it moves between contexts |
| **mucus** | what movement costs, and the trail it leaves behind |
| **rhinophores** | chemosensors — the `sense` instructions |
| **osphradium** | samples the incoming flow: input validation |
| **statocyst** | orientation: invariant checking |
| **ganglia** | identified control units, as they are in *Aplysia* |

The operculum and the epiphragm are different organs doing different jobs, and
the distinction is load-bearing rather than ornamental. An operculum is
permanent, carried by prosobranchs. An epiphragm is a temporary plate a
pulmonate secretes across the aperture when it goes dormant and discards on
waking. So a capability is an operculum, a dormancy checkpoint is an epiphragm,
and the type system must never let one stand in for the other — because a
capability that evaporates on waking is a bug, and a dormancy seal that
persists as authority is a vulnerability.

### Agent classes are radula types

Radula tooth arrangement is *the* diagnostic character for classifying
gastropods. The formula is written out as counts per row, like `2-1-1-1-2`. So
it classifies agents too, and an agent's declared capability profile **is** its
radula formula.

| Class | In the animal | The agent it describes |
|---|---|---|
| **docoglossate** | limpets; few teeth, goethite-tipped — the hardest known biological material | simple, durable, high-force bulk work |
| **rhipidoglossate** | abalone and top shells; many fine teeth in fans | broad, parallel, fine-grained gathering |
| **taenioglossate** | most caenogastropods; seven teeth per row | the generalist |
| **rachiglossate** | whelks and murexes; three teeth, drills through shell | targeted extraction |
| **toxoglossate** | cone snails; the radula reduced to a single hollow harpoon delivering venom | one precise, irreversible, high-consequence act |

That last row sets a privilege rule rather than merely describing one. A
toxoglossate agent exists to perform a single irreversible action, so it must
carry the strongest operculum and the compiler can insist on it. Conotoxins are
among the most specific ion-channel blockers known — which is exactly the
profile of a payload that must not miss.

### Life cycle

* **egg mass** — deployed, not yet activated.
* **veliger** — the planktonic larval stage, swimming on a ciliated velum. A
  probationary agent: it senses and computes but may cause no effect.
* **torsion** — the 180° rotation of the visceral mass during development. It
  happens once and cannot be undone, which is precisely the contract of a
  one-time initialisation or migration.
* **settlement** — metamorphosis out of the plankton. The agent commits to a
  context and gains its effects.
* **growth** — whorl by whorl. Varices, the thickened ridges left where growth
  paused, are checkpoints legible in the record afterwards.
* **aestivation** — dormancy behind an epiphragm, state preserved.
* **death** — the shell persists. The record outlives the animal.

### Kleptoplasty: capabilities are leased, never granted

Sacoglossan sea slugs such as *Elysia chlorotica* ingest algae and retain the
chloroplasts in working order, becoming photosynthetic. Nudibranchs sequester
nematocysts from cnidarian prey into cnidosacs and fire them as their own. Both
are literally this: absorb a faculty from another organism and run it as yours.

That is capability delegation between agents, and the biology supplies the
security property for free. **A stolen organelle is not replicated.** It
degrades and must be re-acquired. So a kleptoplastic capability expires by
construction — a lease, never a grant. The expiry is not a restriction imposed
on the metaphor; it is what the metaphor already says, and it is the correct
default for delegated authority.

### Chirality decides who can couple

Dextral and sinistral snails of the same species frequently cannot mate: the
genitalia do not align. Chirality is therefore wire-format handedness. Two
agents of opposite chirality cannot couple directly and require a translator
between them.

### Hermaphroditism means peers, not clients

Most pulmonates are simultaneous hermaphrodites, carrying both roles at once.
Agents are peers: either side of an exchange may take either role, and there is
no client and no server.

---

## 3. The shell: accretionary dataflow

A shell grows only at the aperture. Each instruction likewise **appends exactly
one value**, and nothing is ever reassigned.

This is single-assignment form, reached from the biology rather than bolted on.
It eliminates aliasing and stale-mutation errors as a category — not reduces
them, eliminates them, because there is no syntax for overwriting a value.

#### The aperture is exactly one value

This is the invariant everything else rests on, and it was forced by writing
the code generator rather than designed in advance.

If an instruction that *produces* a value without consuming one — `sense`,
`unfurl` — simply added to a stack, then a `coil` body would grow the stack
every turn and the whole "no depth to track" claim would collapse. So such an
instruction **displaces** the aperture: the previous one is discarded unless it
was furled first.

The result is that **stack depth is permanently one**. Not "shallow", not
"usually balanced" — one, checked by the compiler as a single boolean. The
entire class of stack-depth error is unrepresentable rather than merely
discouraged, and `coil` bodies are balanced by construction.

The rule it implies is the one a model must learn, and it is exactly one
sentence: *furl anything you will need after the next `sense` or `unfurl`.*

- **The aperture** is the most recently appended value. Every instruction reads
  it implicitly unless given an explicit source.
- `furl as=<name>` names the aperture so it can be reached later.
- `unfurl <name>` appends a copy of a named whorl, which becomes the aperture.

The common case therefore carries no operand bookkeeping at all. Values are
named only when genuinely needed again. Sequential dataflow is what a
left-to-right generator is actually good at, and this is the whole reason the
default is linear rather than register- or stack-addressed.

---

## 4. Instruction set

One instruction per line. `verb` then operands, each either the single implicit
literal or `name=value`. `;` begins a comment. Verbs are lowercase — the
existing Blockle VM assembly is uppercase, so the two can never be confused by
eye or by grep.

### Sensing — pure reads, no effect

| Instruction | Appends |
|---|---|
| `sense caller` | the 32-byte caller address |
| `sense value` | BLOCK sent with the call |
| `sense height` | current block height |
| `sense balance` | the contract's own balance |
| `sense self` | the contract's own id |
| `taste at=<n> len=<n>` | calldata slice |
| `graze <key>` | storage value at `<key>` — requires `chain.read` |

### Shaping — pure computation

| Instruction | Meaning |
|---|---|
| `accrete <n>` / `erode <n>` | add / subtract |
| `scale <n>` / `sift <n>` | multiply / divide |
| `remainder <n>` | modulo |
| `mask <n>` / `blend <n>` / `invert` | and / or / not |
| `rasp left=<n>` / `rasp right=<n>` | shift |
| `weigh eq\|lt\|gt\|zero <n>` | compare, appending 0 or 1 |

### Calcifying — one-way work

| Instruction | Meaning |
|---|---|
| `calcify <name>` | blake2b-256 of a named byte range |
| `attest proof=<name> inputs=<name>` | verify a shielded-pool proof |

### Effects — require a declared tropism and an operculum

| Instruction | Meaning |
|---|---|
| `etch <key>` | write the aperture to storage |
| `exude <amount> to=<name>` | pay out of the contract balance |
| `trail <name>` | emit a log entry |

`exude` is the mucus trail: the thing a gastropod leaves behind it, and the only
instruction that moves value outward.

### Terminating

| Instruction | Meaning |
|---|---|
| `emerge <name>` | return successfully with data |
| `retract <name>` | revert with data — all effects discarded |
| `aestivate <name>` | suspend, checkpointing the shell for a later transaction |
| `stop` | halt with no data |

---

## 5. Control flow: no jumps at all

### Chirality — the branch

A shell coils left or right. So does control.

```
chiral                  ; branch on the aperture
dextral                 ; taken when non-zero
    accrete 1
sinistral               ; taken when zero
    erode 1
seal
```

Either arm may be omitted. `seal` closes any block — the operculum shutting the
aperture.

### Coil — the only loop

```
coil whorls=8
    ...
seal
```

`whorls` must be a literal. There is no backward jump in the source language
and no unbounded iteration anywhere in it.

Three contracts the compiler enforces:

* **`chiral` consumes the aperture** — it lowers to `JUMPI`, which pops the
  condition. Both arms therefore begin with no aperture.
* **The arms must agree** on whether they leave one. If one ends holding a
  value and the other does not, the code after `seal` would be reading
  whichever arm happened to run, so it is rejected.
* **A `coil` body must leave the aperture as it found it**, which the single
  aperture makes easy to state and to check.

Bodies of **8 whorls or fewer are unrolled**; above that a counted loop is
emitted, with the counter in its own whorl slot. Unrolling keeps the cost exact
and the code linear in `whorls`; the loop keeps the code small at a little more
cost per turn. Both are statically bounded, which is the only property that
matters here.

A whorl furled inside any block is **not visible outside it**. Without that
rule, reading a whorl that only the untaken arm furled would quietly read zero
— which is precisely the kind of silent wrong answer the language exists to
prevent.

### The consequence, which is the point

**RADULA is not Turing-complete, deliberately.** Every program terminates, and
the compiler reports an exact worst-case mucus cost before the program runs.

For an agent this is the single most valuable property in the design: it can
know the price of a transaction before signing it. No analysis of arbitrary
Blockle VM bytecode can tell it that, because `JUMP` makes the halting question
undecidable and the real cost discoverable only by execution.

Work that genuinely needs unbounded iteration uses `aestivate` and resumes
across transactions. This is the same trade Bitcoin Script makes, for the same
reason, and it is a trade — stated here so nobody discovers it as a limitation
later.

### Bounded per whorl, unbounded over a life

There is an apparent contradiction between "no unbounded loops" and wanting a
thinker of unbounded magnitude. It dissolves in the biology, which is why the
biology was worth taking seriously.

A shell grows in **finite increments** and has **no fixed final size**. Each
whorl is a bounded, priced piece of growth; the animal accretes for as long as
it lives. RADULA is the same: every step is total and quotable, and the shell
accretes across transactions without limit through `aestivate`.

So magnitude is unbounded by **unbounded accretion**, not by unbounded
iteration. That is the stronger arrangement, not a compromise: an agent that
could loop forever can neither price its next step nor be trusted to stop,
while an agent that accretes forever can do both and still never finish
growing.

---

## 6. Tropisms and opercula: effects and capabilities

Gastropods exhibit tropisms — chemotaxis, phototaxis, geotaxis. A RADULA
program declares what it is drawn toward, in a header, before any instruction:

```
radula 1

tropism chain.read
tropism chain.write  operculum=0x7f3a…
mucus max=20000
```

- An effect instruction whose tropism is undeclared is a **compile error**, not
  a runtime failure.
- `chain.write`, `chain.pay` and `chain.log` each require an **operculum** — a
  capability token. No ambient authority: possessing the code is not
  possessing the right to spend.
- `mucus max=` is the author's declared ceiling. The compiler computes the true
  worst case and **fails the build if the computed cost exceeds the
  declaration.** Declared intent is checked against computed reality rather
  than trusted.

### Decided: opercula are attenuating certificates, not stored tokens

The question was whether a capability is a 32-byte token in storage or a
signature over the call. Decided on the stated basis — that the purpose is
agents building and running models — and the use case settles it.

An ensemble forecaster spawns sub-agents: one per hypothesis, per data source,
per horizon. That is **fan-out delegation**, dozens of narrow grants and
revocations. A stored capability costs a transaction per grant, which makes the
pattern unaffordable and therefore makes the pattern not happen. A signed
certificate delegates offline and free.

So an operculum is a certificate chain rooted in the agent's own ML-DSA-44 key
— its columella, the axis its whorls wind on. Three rules:

1. **Attenuation only.** A delegation may narrow scope — fewer tropisms, a
   lower mucus ceiling, a shorter expiry — and may never widen it. Checked by
   comparing a child's declared scope against its parent's, so authority can
   only shrink as it travels.
2. **Expiry is mandatory.** There is no perpetual grant. This is the
   kleptoplasty rule from §2 arriving where it is load-bearing: a borrowed
   organelle is not replicated, it degrades, and it must be re-acquired.
3. **Verification is habituated.** An ML-DSA-44 signature is about 2,420 bytes
   and verifying a depth-*d* chain is *d* verifications, which is genuinely
   expensive. It is also *statically quotable*, and `habituate` caches a
   verified chain by its hash — so a repeated grant is paid for once. The cost
   is real and stated rather than waved away.

---

## 7. The *Aplysia* layer

This is the agentic core, and the part with no equivalent in the existing VM.

### `habituate` — stop repeating identical work

```
habituate on=claimant ttl=600
    exude 5 to=claimant
    trail claimant
seal
```

If the named stimulus has been seen within `ttl` blocks, the block is skipped
and the recorded aperture restored. The gill does not withdraw a second time.

**Honest accounting.** This is memoisation keyed by content hash, lowered to a
storage read plus a storage write under a reserved key prefix. It is therefore
only a win when the guarded block costs more than that read and write — and
the compiler, knowing both costs statically, says so at build time when it is
not.

### `sensitize` — raise caution after harm

A noxious stimulus in *Aplysia* heightens the withdrawal response to all
subsequent stimuli, not just the one that caused it. `sensitize` increments a
stored caution level; while raised, effect instructions demand a
higher-privileged operculum or refuse outright.

### What this is not

It is not learning in any adaptive sense, and calling it that would be
overclaiming. It is memoisation plus a failure-triggered guard, with a
biological structure that happens to be the right one for agents — which is a
more modest and more defensible claim than "the language learns".

---

## 8. Hashes that speak biology

Blockle hashes are bare 32-byte values. Addresses are
`blake2b_256("BlklAddr", mldsa_pubkey)` with no checksummed text form.

Hex is a poor carrier for an agent: no integrity check, so a transposed pair of
characters is still a valid-looking address; many low-information tokens; and
two unrelated hashes sharing a prefix look alike in any truncated display.

Every hash therefore gets **two names with sharply different contracts**, plus
an optional third thing that is not a name at all.

### `binomen` — full, reversible, canonical

256 hash bits plus an 8-bit checksum, rendered as taxonomic binomials. Lossless;
a corrupted name is **rejected rather than silently decoded into a different
valid address.**

The arithmetic constrains the wordlist size. With a 264-bit stream, the stream
must divide into whole binomials, which permits wordlists of 16, 64, 2048 or
4096 entries — 256, 512 and 1024 all leave a remainder. The canonical size is
**2048**, giving 22 bits per binomial and exactly **12 binomials** for a hash.

This is structurally BIP-39 with a taxonomic wordlist and words paired into
binomials, and that is a feature: the entropy packing is a proven design, 24
words for 256 bits. The novelty is the pairing and the separation of contracts
below, not the bit-stuffing.

Wordlists must be sorted, a power of two in length, and **unique in their first
four characters** so a four-letter prefix identifies a word — the property
BIP-39 has, kept for the same reason.

The shipped lists are **2048 genera and 2048 epithets, generated and never
hand-written** — a fabricated taxon would be a permanent, user-visible error.
The source is the GBIF backbone taxonomy, accepted taxa under class Gastropoda
(usageKey 225), rebuilt by `tools/fetch-gbif.sh` and `tools/build-wordlists.py`.

Selection is deterministic and documented so the list can be reproduced rather
than trusted: of 10,018 accepted genera surviving a filter to plain ASCII of
4–14 characters, the shortest name is kept for each distinct four-character
prefix, giving 4,216 candidates, from which 2,048 are drawn by even stride to
preserve alphabetic spread. Epithets are selected identically from 9,317
species epithets.

The plain-text lists in `wordlists/` are the auditable artefact, and a test
asserts the generated `src/wordlist.rs` still matches them — which is what stops
the two drifting apart after a hand edit.

### `nickname` — short, lossy, for recognition only

```
Aplysia nobilis, dextral, 15 whorls
```

The binomial comes from the leading bits; **chirality and whorl count come from
a checksum over the whole hash.** That matters: two hashes sharing a prefix
still read differently, so a truncated-prefix lookalike does not produce a
matching label.

#### The one rule that matters

A nickname is a few tens of bits. Distinct hashes **will** collide. Any system
that compares nicknames to decide whether two things are the same has a
vulnerability, not a bug — an attacker grinds a key until its nickname matches
the one a human or agent expects to see.

So in the implementation, `Nickname` **implements neither `PartialEq`, `Eq`, nor
`Hash`.** Writing `a == b` on two nicknames does not compile, and a nickname
cannot be a `HashMap` key. Identity comparison is on the full 32 bytes, always.
This is the entire reason the short and full forms are separate types rather
than two methods on one object: the type system refuses the dangerous use.

### `morphology` — chain facts, not hash bits

Deriving "traits" from hash bits only re-encodes randomness; it tells you
nothing about the referent. Morphology is therefore **not derived from the hash
at all.** It carries live chain state — whether an address is a contract or a
user, confirmation depth, which lane mined a block — so that one rendered string
can carry identity *and* status without pretending the former implies the
latter.

### Real vectors

Pinned in `docs/radula-vectors.json`, generated by
`cargo run --example vectors --release`. Mainnet genesis:

```
hash     069209f0e9e7cb0188975b2bfa0dfa1f7b0a76c0c3ac1da6e091afd263954b4e
nickname Alamirifica manchurica, dextral, 15 whorls
binomen  12 binomials — see docs/radula-vectors.json
```

An earlier draft of this document reported genesis as `Aplysia nobilis` and
noted the pleasing coincidence of the chain naming itself after the memory
organism. That was an artefact of a 64-word development list and is not true of
the canonical encoding. It is recorded here because a coincidence that
evaporates when the data is corrected is worth remembering as a warning.

---

## 9. Worked example

```
radula 1

tropism chain.read
tropism chain.pay    operculum=0x7f3a…
tropism chain.log
mucus max=20000

; A faucet that habituates. A claimant already served within 600 blocks
; provokes no response at all.

sense caller
furl as=claimant

sense balance
weigh gt 5
chiral
sinistral
    retract claimant        ; dry — nothing to give
seal

habituate on=claimant ttl=600
    exude 5 to=claimant
    trail claimant
seal

emerge claimant
```

Thirteen instructions, no stack depth to track, no jump targets, and a
worst-case cost the compiler prints at build time.

---

## 10. Lowering to Blockle VM bytecode

RADULA is a compiler front end; the target is today's instruction set.

| RADULA | Blockle VM |
|---|---|
| `sense caller` | `PUSH <off>` · `CALLER` |
| `sense height` | `HEIGHT` |
| `accrete n` | `PUSH n` · `ADD` |
| `weigh gt n` | `PUSH n` · `GT` |
| `calcify v` | `PUSH dst` · `PUSH len` · `PUSH src` · `BLAKE2B` |
| `etch k` | `PUSH vlen` · `PUSH voff` · `PUSH koff` · `SSTORE` |
| `exude a to=w` | `PUSH a` · `PUSH woff` · `SEND` |
| `chiral` / arms | `JUMPI` to the dextral arm, fallthrough to sinistral, `JUMPDEST` at `seal` |
| `coil whorls=n` | the body emitted `n` times, or a counted loop with a compile-time bound |
| `retract v` | `PUSH len` · `PUSH off` · `REVERT` |
| `emerge v` | `PUSH len` · `PUSH off` · `RETURN` |

Whorls become fixed memory slots assigned at compile time, which is what makes
single assignment free: no register allocator, because nothing is ever
reassigned and every lifetime is known.

`habituate` lowers to `calcify` of the stimulus, an `SLOAD` of the recorded
height under a reserved prefix, a height comparison, a `JUMPI` over the guarded
block, and an `SSTORE` on the taken path.

---

## 11. Status

Stated plainly, because the rest of this document describes a design and only
part of it is built.

**Implemented and tested** — this repository, crate `blockle-radula`, built on
the published `blockle-core` from crates.io rather than a path dependency:

- the `binomen` codec: encode, decode, parse, checksum rejection
- the `Nickname` type, with equality deliberately absent
- the canonical 2048-entry wordlists, generated from GBIF, with the generator
  committed so they can be rebuilt and audited
- wordlist invariants enforced by test (2048, sorted, unique, four-character
  prefix uniqueness, generated-matches-audited) and the stream-divisibility
  rule enforced at compile time
- 10 tests passing; golden vectors in `docs/radula-vectors.json`

**The compiler, for the pure-compute subset** — parser, checker, static cost
and lowering, all verified by executing the emitted bytecode on the published
`blockle-vm` crate rather than on a model of it:

- `sense height|value|balance`, all arithmetic, `rasp`, `weigh`, `furl`,
  `unfurl`, `chiral`, `coil`, `emerge`, `retract`, `stop`
- the single-aperture check, single assignment, lexical whorl scope, the
  arms-agree rule, the coil-preservation rule, unreachable-code detection, and
  the `chain.read` tropism requirement for `sense balance`
- static worst-case cost checked against `mucus max=`. For straight-line code a
  test asserts the prediction equals the gas the real VM charges **exactly**;
  with branches it must never under-report, since under-reporting is the only
  direction that is unsafe
- 32 tests

**Specified here, not yet written:**

- 32-byte values, so `sense caller` and `sense self`
- the effect instructions: `graze`, `etch`, `exude`, `trail`, `calcify`,
  `attest` — and with them the operculum, which is currently parsed and
  checked for presence but not yet enforced at runtime
- `habituate` / `sensitize` storage layout and their reserved key prefix
- `aestivate` checkpoint encoding

**Open questions worth deciding before building the compiler:**

1. Does `coil` unroll, or emit a counted loop? Unrolling makes cost accounting
   trivial and code size linear in `whorls`; a counted loop inverts both.
2. Is the operculum a 32-byte token in storage, or a signature over the call?
   The second is better for agents, which hold keys rather than storage.
3. Should `sensitize` decay with height? Permanent sensitization eventually
   bricks a contract, which is a safety property or a denial of service
   depending on who raised it.
4. `taste` needs a bounds story that stays a compile error rather than becoming
   a runtime trap.

---

## 12. Belief: the shell as a posterior

The shell is not a metaphor for accumulated belief. It is the same structure.

### In log-odds space, Bayes' rule is addition

The Blockle VM has 64-bit integers and no floating point. Multiplying
probabilities on it is hopeless: twenty updates of 0.5 is 1e-6, a hundred
underflows any fixed point, and renormalising costs a division every step.

But in log-odds space:

```text
posterior = prior + Σ log-likelihood-ratios
```

No multiplication, no normalisation, no underflow, every update exact. **A
Bayesian update is `accrete`** — the ADD the VM already has, for two gas. The
accretionary shell, the RADULA instruction and the inference rule turn out to
be one operation.

That coincidence is the whole reason calibrated reasoning fits on a chain this
plain, and it yields an architectural rule: **never leave log-odds space on
chain.** Evidence accumulates by addition; converting to a probability is a
boundary operation, done only to report or score a belief.

Evidence is measured in **bits** — log base 2 of the odds ratio, so one bit
doubles the odds. Representation is Q32.32 signed.

Measured, on the real VM: a prior of one in ten, updated by a likelihood ratio
of 10, then of 3, then one contrary bit, giving p = 0.625 — **64 bytes of
bytecode and 29 mucus**, agreeing exactly with the host-side implementation
(`examples/rad/forecast.rad`).

### Habituation is the correction for correlated evidence

Double-counting correlated evidence is *the* classic way an aggregator becomes
confidently wrong: ten reports of one rumour are not ten independent
observations. The correction is to discount repeated evidence before adding it.

*Aplysia* answers a repeated identical stimulus with a progressively smaller
response. That is not an analogy for the statistical correction — it is the
same operation, and `discount` implements it.

### Cromwell's rule, structural

Belief is clamped to ±40 bits. No finite quantity of evidence can produce
probability exactly 0 or 1. A forecaster that reaches certainty can never again
be moved by evidence, and its surprisal on being wrong is infinite — so the
clamp is Cromwell's rule made part of the type rather than left to discipline.
A saturated belief is still movable by contrary evidence, which a test asserts.

### Scoring is proper or it is worthless

Both `brier` and `log_score` are **proper** scoring rules: each is minimised by
stating your actual belief, so there is no score to be gained by shading a
forecast toward what is rewarded. They differ in the one way that matters —
Brier caps the penalty for confident error, surprisal does not — and that is
why the clamp above exists.

---

## 13. What this does not do

Written down because the gap between what the design delivers and what might be
hoped from it is the most useful thing in the document.

**A language cannot give better reasoning than anything else in the world.**
Reasoning quality lives in the models and the evidence, not in the notation.
What RADULA can do is make reasoning **auditable, priced and composable**, and
there is a real and under-served claim in that: *nobody has verifiable
reasoning track records.* A model behind an API cannot prove what it predicted
last year. A forecaster whose beliefs accrete on chain — timestamped,
immutable, scored by a proper rule — has a falsifiable history, and that is
achievable here rather than aspirational. Over time auditability is itself what
produces calibration, because a record you cannot quietly edit is a record you
must learn from.

**Nobody has correct probabilities on stocks.** Markets are close enough to
efficient that "correct" is the wrong target, and a system claiming it would be
mis-sold. The achievable target is *calibrated* and *honestly scored*: state a
probability, record it before the event, score it by a proper rule afterwards,
and discount correlated evidence so the aggregate does not drift into
confidence it has not earned. That is a real instrument, and it is a different
instrument from the one the phrase suggests. Nothing here constitutes
investment advice.

**The substrate is general-purpose; the judgement is not supplied.** Log-odds
accretion applies equally to an election, a protocol upgrade, a weather
outcome, or an equity. What the chain contributes is the ledger of what was
believed, when, at what cost, and how it scored — not the belief itself.
