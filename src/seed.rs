//! Deterministic initialisation, optionally seeded by a Blockle hash.
//!
//! This is the whole of the chain's role in the language: a 32-byte hash is a
//! perfectly good public, timestamped, unforgeable seed, so if one is to hand
//! it may as well be reused. Nothing here is necessary — [`Seeds::from_bytes`]
//! takes any 32 bytes — and the language has no chain dependency without the
//! `blockle` feature.
//!
//! Why it is worth the few lines: a model's initialisation is part of its
//! result, and "seeded by block 115,000's hash" is a claim anyone can check,
//! where "seeded by 42" is a claim about nothing. It makes an initialisation
//! *attestable* rather than merely reproducible.

/// A deterministic stream of 64-bit values from a 32-byte seed.
///
/// SplitMix64, which is a well-studied finaliser rather than anything
/// improvised here. It is **not** cryptographic and is not meant to be: the
/// unpredictability, where it matters, comes from the hash being fixed before
/// anyone chose to use it.
pub struct Seeds {
    state: u64,
}

impl Seeds {
    /// From any 32 bytes.
    pub fn from_bytes(seed: &[u8; 32]) -> Self {
        // Fold the whole hash in, so every byte affects the stream.
        let mut s = 0x9E3779B97F4A7C15u64;
        for chunk in seed.chunks_exact(8) {
            s ^= u64::from_le_bytes(chunk.try_into().unwrap());
            s = s.wrapping_mul(0xBF58476D1CE4E5B9);
        }
        Self { state: s }
    }

    /// From a Blockle hash — an address, a block hash, anything 32 bytes.
    pub fn from_hash(hash: &blockle_core::hash::Hash32) -> Self {
        Self::from_bytes(hash)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`, using 53 bits — the most an `f64` can hold without
    /// a gap.
    pub fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in `[-limit, limit)`, the usual shape of a weight
    /// initialisation.
    pub fn next_symmetric(&mut self, limit: f64) -> f64 {
        (self.next_unit() * 2.0 - 1.0) * limit
    }
}
