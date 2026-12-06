//! # RADULA — the Blockle agent language
//!
//! A gastropod feeds with a *radula*: a ribbon of mineralised teeth drawn
//! forward over a cartilage bed, one row at a time. It is a tape with teeth on
//! it. That is the organ, and it is the name.
//!
//! RADULA is an assembly language whose intended author is a model rather than
//! a person. It is built **on top of** Blockle — it depends on the published
//! `blockle-core` crate and compiles to existing Blockle VM bytecode, so it
//! changes no consensus rule and needs no fork.
//!
//! The full design lives in `docs/RADULA.md`. What follows is the part a Rust
//! reader needs: why the language exists, and what an agent *is*.
//!
//! ## Why
//!
//! The Blockle VM is a stack machine — `DUP 2`, `SWAP 1`, operands at an
//! offset from an invisible top-of-stack. Writing it correctly means carrying
//! an exact model of stack depth across every branch, a counter that appears
//! nowhere in the text. Model failures cluster precisely where correctness
//! depends on invisible state rather than on the visible token stream, and a
//! missing `POP` in one branch does not fail loudly: it silently shifts every
//! later operand and pays the wrong address.
//!
//! Measured on behaviourally equivalent faucet programs, GPT-2 BPE: 70 tokens
//! and **zero** positional operand sites for RADULA, against 308 tokens and
//! **25** such sites for hand-written Blockle VM assembly. Some of the token
//! gap is abstraction level; the zero is structural.
//!
//! ## An agent is an organism, not a process
//!
//! This is the part to take literally. An agent built on RADULA **is a
//! gastropod**: it has anatomy, a life cycle, and a taxonomic name. Its
//! faculties are organs, and each organ is chosen because the biological
//! mechanism and the computational one are the same mechanism.
//!
//! | Organ | The agent's faculty |
//! |---|---|
//! | **shell** | its state — append-only, one whorl per growth increment |
//! | **mantle** | the only tissue that appends; nothing else may write |
//! | **aperture** | the writable frontier, and the only one |
//! | **columella** | the axis the whorls wind on — its identity spine |
//! | **operculum** | the permanent seal over the aperture: a capability |
//! | **epiphragm** | a temporary seal, secreted only for dormancy |
//! | **radula** | its instruction ribbon |
//! | **odontophore** | the bed the ribbon is drawn over — fetch and decode |
//! | **foot** | locomotion: how it moves between contexts |
//! | **mucus** | what movement costs, and the trail it leaves behind |
//! | **rhinophores** | chemosensors — the `sense` instructions |
//! | **osphradium** | samples the incoming flow: input validation |
//! | **statocyst** | orientation: invariant checking |
//! | **ganglia** | identified control units, as they are in *Aplysia* |
//!
//! The operculum and the epiphragm are different organs doing different jobs,
//! and the distinction is load-bearing. An operculum is permanent, carried by
//! prosobranchs; an epiphragm is a temporary plate a pulmonate secretes across
//! the aperture when it goes dormant and discards on waking. So: a capability
//! is an operculum, a dormancy checkpoint is an epiphragm, and the type system
//! should never let one stand in for the other.
//!
//! ### Agent classes are radula types
//!
//! Radula tooth arrangement is *the* diagnostic character for classifying
//! gastropods — the formula is written out like `2-1-1-1-2`, counting teeth
//! per row. So it classifies agents, and an agent's declared capability
//! profile **is** its radula formula:
//!
//! | Class | In the animal | The agent it describes |
//! |---|---|---|
//! | **docoglossate** | limpets; few teeth, goethite-tipped, the hardest known biological material | simple, durable, high-force bulk work |
//! | **rhipidoglossate** | abalone and top shells; many fine teeth in fans | broad, parallel, fine-grained gathering |
//! | **taenioglossate** | most caenogastropods; seven teeth per row | the generalist |
//! | **rachiglossate** | whelks and murexes; three teeth, drills through shell | targeted extraction |
//! | **toxoglossate** | cone snails; the radula reduced to a single hollow harpoon delivering venom | one precise, irreversible, high-consequence act |
//!
//! That last row sets a privilege rule rather than describing one. A
//! toxoglossate agent exists to perform a single irreversible action, so it
//! must carry the strongest operculum, and the compiler can insist on it:
//! conotoxins are among the most specific ion-channel blockers known, which is
//! exactly the profile of a payload that must not miss.
//!
//! ### Life cycle
//!
//! * **egg mass** — deployed, not yet activated.
//! * **veliger** — the planktonic larval stage, swimming on a ciliated velum.
//!   A probationary agent: it senses and computes but may cause no effect.
//! * **torsion** — the 180° rotation of the visceral mass during development.
//!   It happens once and cannot be undone, which is precisely the contract of
//!   a one-time initialisation or migration.
//! * **settlement** — metamorphosis out of the plankton. The agent commits to
//!   a context and gains its effects.
//! * **growth** — whorl by whorl. Varices, the thickened ridges left where
//!   growth paused, are checkpoints legible in the record afterwards.
//! * **aestivation** — dormancy behind an epiphragm, state preserved.
//! * **death** — the shell persists. The record outlives the animal.
//!
//! ### Kleptoplasty: capabilities are leased, not owned
//!
//! Sacoglossan sea slugs such as *Elysia chlorotica* ingest algae and retain
//! the chloroplasts in working order, becoming photosynthetic. Nudibranchs
//! sequester nematocysts from cnidarian prey into cnidosacs and fire them as
//! their own. Both are literally: absorb a faculty from another organism and
//! run it as yours.
//!
//! That is capability delegation between agents, and the biology supplies the
//! security property for free: **a stolen organelle is not replicated.** It
//! degrades, and must be re-acquired. So a kleptoplastic capability expires by
//! construction — a lease, never a grant. The expiry is not a restriction
//! imposed on the metaphor; it is what the metaphor already says.
//!
//! ### Chirality decides who can couple
//!
//! Dextral and sinistral snails of the same species frequently cannot mate:
//! the genitalia do not align. Chirality is therefore wire-format handedness.
//! Two agents of opposite chirality cannot couple directly and need a
//! translator between them.
//!
//! ### Hermaphroditism means peers, not clients
//!
//! Most pulmonates are simultaneous hermaphrodites, carrying both roles at
//! once. Agents are peers: either side of an exchange may take either role,
//! and there is no client and no server.
//!
//! ## What is implemented here
//!
//! [`taxon`] — the biological naming of 32-byte hashes, which is also the
//! agent namespace, since every specimen is named by its binomen. The compiler
//! described in the spec is not written yet, and this crate does not pretend
//! otherwise.

pub mod ast;
pub mod colony;
pub mod infer;
pub mod ingest;
pub mod parse;
pub mod score;
pub mod shell;
pub mod taxis;

/// Lowering to Blockle VM bytecode — one optional backend, not the point.
#[cfg(feature = "blockle")]
pub mod compile;
/// Spoken taxonomic names for 32-byte hashes, and hash-seeded initialisation.
#[cfg(feature = "blockle")]
pub mod seed;
#[cfg(feature = "blockle")]
pub mod taxon;
#[cfg(feature = "blockle")]
pub mod wordlist;

pub use parse::{parse, ParseError};

#[cfg(feature = "blockle")]
pub use compile::{compile, CompileError, Compiled};
#[cfg(feature = "blockle")]
pub use taxon::{Binomen, Chirality, Nickname, TaxonError};

#[cfg(all(test, feature = "blockle"))]
mod tests {
    use super::*;
    use blockle_core::hash::blake2b_256_personal;

    fn hash_n(n: u64) -> [u8; 32] {
        blake2b_256_personal(b"BlklTaxonTst", &n.to_le_bytes())
    }

    /// The generated `wordlist.rs` must agree exactly with the plain-text
    /// lists in `wordlists/`, which are the auditable artefact. This is what
    /// stops the two representations drifting apart after a hand edit.
    #[test]
    fn generated_lists_match_the_audited_text() {
        let genera: Vec<&str> = include_str!("../wordlists/genera.txt").lines().collect();
        let epithets: Vec<&str> = include_str!("../wordlists/epithets.txt").lines().collect();
        assert_eq!(genera, wordlist::GENERA.to_vec(), "genera drifted from wordlists/genera.txt");
        assert_eq!(epithets, wordlist::EPITHETS.to_vec(), "epithets drifted");
    }

    #[test]
    fn wordlists_hold_their_invariants() {
        for list in [&wordlist::GENERA[..], &wordlist::EPITHETS[..]] {
            // The bit arithmetic trusts WORDLIST_LEN; the lists must match it.
            assert_eq!(list.len(), wordlist::WORDLIST_LEN);
            assert!(list.len().is_power_of_two());

            let mut sorted = list.to_vec();
            sorted.sort_unstable();
            assert_eq!(&sorted[..], list, "list must be stored sorted");

            let mut unique = list.to_vec();
            unique.dedup();
            assert_eq!(unique.len(), list.len(), "entries must be unique");

            let mut prefixes: Vec<String> =
                list.iter().map(|w| w.chars().take(4).collect::<String>().to_lowercase()).collect();
            prefixes.sort();
            let before = prefixes.len();
            prefixes.dedup();
            assert_eq!(before, prefixes.len(), "four-character prefixes must be unique");
        }
    }

    #[test]
    fn canonical_shape_is_twelve_binomials() {
        assert_eq!(taxon::BITS_PER_WORD, 11);
        assert_eq!(taxon::BITS_PER_BINOMIAL, 22);
        assert_eq!(taxon::BINOMIALS, 12);
        assert_eq!(taxon::BINOMIALS * taxon::BITS_PER_BINOMIAL, taxon::STREAM_BITS);
    }

    #[test]
    fn roundtrips_through_the_name() {
        for n in 0..512 {
            let h = hash_n(n);
            let name = Binomen::encode(&h);
            assert_eq!(name.decode().expect("own name must decode"), h);

            let reparsed = Binomen::parse(&name.to_text()).expect("own text must parse");
            assert_eq!(reparsed, name);
            assert_eq!(reparsed.decode().unwrap(), h);
        }
    }

    #[test]
    fn parsing_is_case_insensitive_on_the_genus() {
        let h = hash_n(7);
        let text = Binomen::encode(&h).to_text();
        assert_eq!(Binomen::parse(&text.to_uppercase()).unwrap().decode().unwrap(), h);
    }

    #[test]
    fn a_corrupted_name_is_rejected_not_decoded() {
        let h = hash_n(11);
        let text = Binomen::encode(&h).to_text();
        let mut words: Vec<String> = text.split(" · ").map(str::to_string).collect();

        let first: Vec<&str> = words[0].split(' ').collect();
        let wrong = wordlist::EPITHETS.iter().find(|e| **e != first[1]).unwrap();
        words[0] = format!("{} {}", first[0], wrong);

        let corrupted = Binomen::parse(&words.join(" · ")).expect("still well-formed");
        assert_eq!(corrupted.decode(), Err(TaxonError::BadChecksum));
    }

    #[test]
    fn unknown_words_are_named_in_the_error() {
        let h = hash_n(3);
        let text = Binomen::encode(&h).to_text();
        let broken = text.replacen(text.split(' ').next().unwrap(), "Nautilus", 1);
        assert_eq!(
            Binomen::parse(&broken),
            Err(TaxonError::UnknownGenus("Nautilus".to_string()))
        );
    }

    #[test]
    fn wrong_length_is_rejected() {
        assert!(matches!(Binomen::parse("Conus textile"), Err(TaxonError::WrongLength(1))));
    }

    /// Chirality and whorl count come from a checksum over the whole hash, not
    /// from its prefix, so two hashes sharing a long prefix still read
    /// differently. A prefix-derived label would not have this property, and a
    /// lookalike address would be indistinguishable on sight.
    #[test]
    fn nicknames_separate_hashes_that_share_a_prefix() {
        let base = hash_n(42);
        let mut found = None;
        for n in 0..4096u64 {
            let mut other = base;
            other[3..11].copy_from_slice(&n.to_le_bytes());
            if other != base && Nickname::of(&other).to_text() != Nickname::of(&base).to_text() {
                found = Some(other);
                break;
            }
        }
        let other = found.expect("a differing label must exist");
        assert_eq!(other[..3], base[..3], "prefix is shared");
        assert_ne!(Nickname::of(&other).to_text(), Nickname::of(&base).to_text());
    }

    #[test]
    fn whorl_count_stays_in_range() {
        for n in 0..1024 {
            let w = Nickname::of(&hash_n(n)).whorls();
            assert!((1..=16).contains(&w), "whorls out of range: {w}");
        }
    }
}
