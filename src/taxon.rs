//! `binomen` — speaking a 32-byte hash as gastropod taxonomy.
//!
//! Blockle hashes are bare 32-byte values: addresses are
//! `blake2b_256("BlklAddr", mldsa_pubkey)`, with no checksummed text form and
//! no human-readable structure. Hex is a poor carrier for an agent. It has no
//! integrity check, so a transposed pair of characters is still a valid-looking
//! address; it tokenizes into many low-information tokens; and two unrelated
//! hashes that happen to share a prefix look alike in any truncated display.
//!
//! This module gives every hash two names with sharply different contracts:
//!
//! * [`Binomen`] — the **full, reversible** encoding. 256 hash bits plus an
//!   8-bit checksum, rendered as taxonomic binomials. Lossless: the hash can
//!   be recovered exactly, and a corrupted name is rejected rather than
//!   silently decoded.
//! * [`Nickname`] — a **short, lossy** label for recognition in logs and
//!   dialogue. It is *not* an identifier, and the type is built so that it
//!   cannot be used as one (see below).
//!
//! # The one rule that matters
//!
//! A nickname is a few tens of bits. Distinct hashes **will** collide. Any
//! system that compares nicknames to decide whether two things are the same
//! has a vulnerability, not a bug: an attacker grinds a key until its nickname
//! matches the one a human or agent expects to see.
//!
//! So [`Nickname`] deliberately implements neither `PartialEq`, `Eq`, nor
//! `Hash`. `a == b` on two nicknames does not compile, and a nickname cannot
//! be a `HashMap` key. Identity comparison is on the full 32 bytes, always.
//! This is the whole reason the short and full forms are separate types rather
//! than two methods on one.

use blockle_core::hash::blake2b_256_personal;
use thiserror::Error;

use crate::wordlist::{EPITHETS, GENERA};

/// Personalization for the checksum. Distinct from every other Blockle hash
/// domain, so a taxon checksum can never be confused with an address or a
/// block hash.
const CHECKSUM_PERSONAL: &[u8] = b"BlklTaxon";

/// Hash bits carried by a binomen.
pub const HASH_BITS: usize = 256;
/// Checksum bits appended to the hash before encoding.
pub const CHECKSUM_BITS: usize = 8;
/// Total bit stream a binomen encodes.
pub const STREAM_BITS: usize = HASH_BITS + CHECKSUM_BITS; // 264

/// Bits consumed per word, from the wordlist length.
pub const BITS_PER_WORD: usize = GENERA.len().trailing_zeros() as usize;
/// Bits consumed per binomial — a genus and an epithet.
pub const BITS_PER_BINOMIAL: usize = BITS_PER_WORD * 2;
/// Binomials in a full encoding.
pub const BINOMIALS: usize = STREAM_BITS / BITS_PER_BINOMIAL;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TaxonError {
    #[error("expected {BINOMIALS} binomials, found {0}")]
    WrongLength(usize),
    #[error("binomial {0} is malformed: expected `Genus epithet`")]
    MalformedBinomial(usize),
    #[error("unknown genus {0:?}")]
    UnknownGenus(String),
    #[error("unknown epithet {0:?}")]
    UnknownEpithet(String),
    #[error("checksum mismatch — this name is not a valid hash")]
    BadChecksum,
}

/// Compile-time proof that the wordlists and the bit stream fit each other.
///
/// The encoding only works when `STREAM_BITS` divides exactly into binomials;
/// a partial trailing binomial would make the mapping ambiguous. With a
/// 264-bit stream the permissible wordlist sizes are 16, 64, 2048 and 4096 —
/// 256, 512 and 1024 all leave a remainder. This fails the build rather than
/// discovering it at runtime.
#[allow(clippy::manual_is_multiple_of)] // `%` keeps this usable in const context
const _: () = {
    assert!(GENERA.len() == EPITHETS.len());
    assert!(GENERA.len().is_power_of_two());
    assert!(STREAM_BITS % BITS_PER_BINOMIAL == 0);
};

/// The 8-bit checksum over a full hash.
fn checksum(hash: &[u8; 32]) -> u8 {
    blake2b_256_personal(CHECKSUM_PERSONAL, hash)[0]
}

/// Read `n` bits starting at bit `offset`, most-significant bit first.
fn read_bits(stream: &[u8], offset: usize, n: usize) -> u16 {
    let mut acc: u32 = 0;
    for i in 0..n {
        let bit = offset + i;
        let byte = stream[bit / 8];
        let value = (byte >> (7 - (bit % 8))) & 1;
        acc = (acc << 1) | value as u32;
    }
    acc as u16
}

/// Write the low `n` bits of `value` at bit `offset`, most-significant first.
fn write_bits(stream: &mut [u8], offset: usize, n: usize, value: u16) {
    for i in 0..n {
        let bit = offset + i;
        let v = (value >> (n - 1 - i)) & 1;
        if v == 1 {
            stream[bit / 8] |= 1 << (7 - (bit % 8));
        }
    }
}

/// The full, reversible taxonomic name of a hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binomen {
    binomials: Vec<(usize, usize)>,
}

impl Binomen {
    /// Name a hash.
    pub fn encode(hash: &[u8; 32]) -> Self {
        let mut stream = [0u8; 33];
        stream[..32].copy_from_slice(hash);
        stream[32] = checksum(hash);

        let binomials = (0..BINOMIALS)
            .map(|i| {
                let at = i * BITS_PER_BINOMIAL;
                let genus = read_bits(&stream, at, BITS_PER_WORD) as usize;
                let epithet = read_bits(&stream, at + BITS_PER_WORD, BITS_PER_WORD) as usize;
                (genus, epithet)
            })
            .collect();

        Self { binomials }
    }

    /// Recover the hash, rejecting any name whose checksum does not hold.
    pub fn decode(&self) -> Result<[u8; 32], TaxonError> {
        let mut stream = [0u8; 33];
        for (i, &(genus, epithet)) in self.binomials.iter().enumerate() {
            let at = i * BITS_PER_BINOMIAL;
            write_bits(&mut stream, at, BITS_PER_WORD, genus as u16);
            write_bits(&mut stream, at + BITS_PER_WORD, BITS_PER_WORD, epithet as u16);
        }

        let mut hash = [0u8; 32];
        hash.copy_from_slice(&stream[..32]);

        // Checked before returning, so a mistyped name can never masquerade as
        // a different valid address.
        if stream[32] != checksum(&hash) {
            return Err(TaxonError::BadChecksum);
        }
        Ok(hash)
    }

    /// Parse a written name. Case-insensitive on the genus; whitespace between
    /// binomials is not significant.
    pub fn parse(text: &str) -> Result<Self, TaxonError> {
        let words: Vec<&str> = text.split_whitespace().filter(|w| *w != "·").collect();
        if words.len() != BINOMIALS * 2 {
            return Err(TaxonError::WrongLength(words.len() / 2));
        }

        let binomials = words
            .chunks(2)
            .enumerate()
            .map(|(i, pair)| {
                let (g, e) = (pair[0], pair[1]);
                if g.is_empty() || e.is_empty() {
                    return Err(TaxonError::MalformedBinomial(i));
                }
                let genus = GENERA
                    .iter()
                    .position(|c| c.eq_ignore_ascii_case(g))
                    .ok_or_else(|| TaxonError::UnknownGenus(g.to_string()))?;
                let epithet = EPITHETS
                    .iter()
                    .position(|c| c.eq_ignore_ascii_case(e))
                    .ok_or_else(|| TaxonError::UnknownEpithet(e.to_string()))?;
                Ok((genus, epithet))
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self { binomials })
    }

    /// The name as written: `Genus epithet · Genus epithet · …`
    pub fn to_text(&self) -> String {
        self.binomials
            .iter()
            .map(|&(g, e)| format!("{} {}", GENERA[g], EPITHETS[e]))
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Chirality — which way the shell coils. One bit of the checksum, so it is a
/// property of the whole hash rather than of its prefix.
#[derive(Debug, Clone, Copy)]
pub enum Chirality {
    /// Right-handed, as most gastropods are.
    Dextral,
    /// Left-handed, the rarer form.
    Sinistral,
}

impl Chirality {
    pub fn as_str(self) -> &'static str {
        match self {
            Chirality::Dextral => "dextral",
            Chirality::Sinistral => "sinistral",
        }
    }
}

/// A short label for recognition. **Never an identifier** — see the module
/// documentation. Implements no equality trait, by design.
#[derive(Debug, Clone)]
pub struct Nickname {
    genus: usize,
    epithet: usize,
    chirality: Chirality,
    whorls: u8,
}

impl Nickname {
    /// Derive a nickname from a hash.
    ///
    /// The binomial comes from the leading bits, but chirality and whorl count
    /// come from the checksum over the *whole* hash. That matters: two hashes
    /// sharing a prefix still read differently, so a truncated-prefix attack
    /// does not produce a matching label.
    pub fn of(hash: &[u8; 32]) -> Self {
        let genus = read_bits(hash, 0, BITS_PER_WORD) as usize;
        let epithet = read_bits(hash, BITS_PER_WORD, BITS_PER_WORD) as usize;
        let c = checksum(hash);
        Self {
            genus,
            epithet,
            chirality: if c >> 7 == 1 { Chirality::Dextral } else { Chirality::Sinistral },
            whorls: ((c >> 3) & 0x0f) + 1,
        }
    }

    pub fn chirality(&self) -> Chirality {
        self.chirality
    }

    /// Whorl count, 1–16.
    pub fn whorls(&self) -> u8 {
        self.whorls
    }

    /// `Conus textile, dextral, 9 whorls`
    pub fn to_text(&self) -> String {
        format!(
            "{} {}, {}, {} whorls",
            GENERA[self.genus],
            EPITHETS[self.epithet],
            self.chirality.as_str(),
            self.whorls
        )
    }
}
