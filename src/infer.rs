//! Belief as an accreting shell: integer-only Bayesian updating.
//!
//! # Why log-odds, and why that makes the whole thing possible
//!
//! The Blockle VM has 64-bit integers and no floating point. Multiplying
//! probabilities on it is hopeless — twenty updates of 0.5 is 1e-6, a hundred
//! underflows whatever fixed point you chose, and renormalising costs a
//! division every step.
//!
//! In **log-odds space Bayes' rule is addition**:
//!
//! ```text
//! posterior = prior + Σ log-likelihood-ratios
//! ```
//!
//! No multiplication, no normalisation, no underflow, and every update exact.
//! Which means a Bayesian update *is* `accrete` — the same ADD the VM already
//! has, costing 2 gas. The accretionary shell, the RADULA instruction and the
//! inference rule turn out to be one operation, and that coincidence is what
//! lets a chain this plain carry calibrated reasoning at all.
//!
//! The architectural consequence is a rule: **never leave log-odds space on
//! chain.** Evidence accumulates by addition; conversion to a probability is a
//! boundary operation, done only when a belief is reported or scored.
//!
//! # Units and representation
//!
//! Q32.32 signed fixed point in an `i64`. Evidence is measured in **bits** —
//! log base 2 of the odds ratio — so one bit of evidence doubles the odds, and
//! the unit is the same one information theory uses.
//!
//! # Cromwell's rule, enforced by the type
//!
//! Accumulated belief is clamped to ±[`MAX_BITS`] bits. No finite quantity of
//! evidence can therefore produce probability exactly 0 or 1. This is not a
//! numerical convenience: a forecaster that reaches certainty can never be
//! moved by any later evidence, and its log score on being wrong is infinite.
//! The clamp is Cromwell's rule made structural.

/// One, in Q32.32.
pub const ONE: i64 = 1 << 32;

/// Belief is clamped to ±40 bits of odds, about 1 part in 1.1e12. Wide enough
/// for any real forecast, narrow enough that accumulation cannot overflow.
pub const MAX_BITS: i64 = 40 * ONE;

/// `2^(2^-k)` for k = 1..=32, in Q32.32.
const EXP2_TAB: [u64; 32] = [
    6074001000, 5107605667, 4683695048, 4485121744, 4389014833, 4341736423,
    4318288544, 4306612134, 4300785774, 4297875550, 4296421177, 4295694175,
    4295330720, 4295149004, 4295058149, 4295012722, 4294990009, 4294978653,
    4294972974, 4294970135, 4294968716, 4294968006, 4294967651, 4294967473,
    4294967385, 4294967340, 4294967318, 4294967307, 4294967302, 4294967299,
    4294967297, 4294967297,
];

/// `2^f` for a fraction `f` in `[0, ONE)`, by shift-and-multiply over the
/// table: `f` is a sum of negative powers of two, so `2^f` is the product of
/// the corresponding roots.
fn exp2_frac(f: u64) -> u64 {
    let mut acc = ONE as u64;
    for k in 1..=32u32 {
        if f & (1u64 << (32 - k)) != 0 {
            acc = ((acc as u128 * EXP2_TAB[(k - 1) as usize] as u128) >> 32) as u64;
        }
    }
    acc
}

/// `2^z` in Q32.32, widened so large exponents cannot overflow.
fn exp2_wide(z: i64) -> u128 {
    let z = z.clamp(-MAX_BITS, MAX_BITS);
    let k = z.div_euclid(ONE);
    let f = z.rem_euclid(ONE) as u64;
    let base = exp2_frac(f) as u128;
    if k >= 0 {
        base << (k as u32)
    } else {
        let s = (-k) as u32;
        if s >= 96 {
            0
        } else {
            base >> s
        }
    }
}

/// `log2(x)` for `x > 0` in Q32.32, by the classic square-and-compare: each
/// squaring resolves one more bit of the fraction.
fn log2_fix(x: u64) -> i64 {
    debug_assert!(x > 0);
    let msb = 63 - x.leading_zeros() as i64;
    let int_part = msb - 32;
    let mut m = if msb >= 32 { x >> (msb - 32) as u32 } else { x << (32 - msb) as u32 };

    let mut frac = 0u64;
    for k in 1..=32u32 {
        m = ((m as u128 * m as u128) >> 32) as u64;
        if m >= (2 * ONE) as u64 {
            m >>= 1;
            frac |= 1u64 << (32 - k);
        }
    }
    int_part * ONE + frac as i64
}

/// A probability in Q32.32, strictly inside `(0, ONE)`, expressed as bits of
/// odds. Clamped, so this never returns an infinity.
///
/// **Precision note.** The limit here is the Q32.32 representation of `p`
/// itself, not the logarithm: `p = 1e-6` occupies about twelve significant
/// bits, giving roughly 3e-4 bits of error, while `p = 0.01` and above are
/// good to around 3e-8. For an extreme prior use [`bits_from_ratio`], which
/// never forms the probability and so keeps full precision. This is the
/// architecture asserting itself — probability is a boundary format, and bits
/// are the working one.
pub fn bits_from_prob(p: i64) -> i64 {
    if p <= 0 {
        return -MAX_BITS;
    }
    if p >= ONE {
        return MAX_BITS;
    }
    (log2_fix(p as u64) - log2_fix((ONE - p) as u64)).clamp(-MAX_BITS, MAX_BITS)
}

/// Bits of odds from a count ratio — `bits_from_ratio(1, 10)` is a one-in-ten
/// prior. `den` must be non-zero and `num < den`.
pub fn bits_from_ratio(num: u64, den: u64) -> i64 {
    if den == 0 || num == 0 {
        return -MAX_BITS;
    }
    if num >= den {
        return MAX_BITS;
    }
    // Deliberately not via `bits_from_prob`: forming the probability would
    // quantise a one-in-a-million prior down to twelve significant bits. Taken
    // as a ratio of counts, log2(num) - log2(den - num) keeps every one.
    let (mut a, mut b) = (num, den - num);
    while a >= 1 << 32 || b >= 1 << 32 {
        // Only reachable for astronomical counts; halving both preserves the
        // ratio and therefore the answer.
        a = (a >> 1).max(1);
        b = (b >> 1).max(1);
    }
    (log2_fix(a << 32) - log2_fix(b << 32)).clamp(-MAX_BITS, MAX_BITS)
}

/// Back to a probability in Q32.32. The boundary operation: do this to report
/// or score a belief, never inside an update loop.
pub fn prob_from_bits(z: i64) -> i64 {
    let e = exp2_wide(z);
    let p = ((e << 32) / (e + ONE as u128)) as i64;
    p.clamp(1, ONE - 1)
}

/// One Bayesian update: add the evidence. Saturating, so a long chain of
/// updates cannot wrap, and clamped, so it cannot reach certainty.
pub fn update(prior_bits: i64, llr_bits: i64) -> i64 {
    prior_bits.saturating_add(llr_bits).clamp(-MAX_BITS, MAX_BITS)
}

/// Discount evidence by a weight in `[0, ONE]` before adding it.
///
/// This is habituation doing real work rather than standing in for it.
/// Repeated or correlated evidence must not move a posterior as far as
/// independent evidence would; double-counting correlated evidence is the
/// classic way an aggregator becomes confidently wrong. *Aplysia* answers a
/// repeated identical stimulus with a progressively smaller response, which is
/// exactly the correction required — so the biological mechanism and the
/// statistical one are the same mechanism, not an analogy.
pub fn discount(llr_bits: i64, weight: i64) -> i64 {
    let w = weight.clamp(0, ONE);
    ((llr_bits as i128 * w as i128) >> 32) as i64
}

/// Brier score of a forecast against an outcome, in Q32.32. Zero is perfect,
/// `ONE` is maximally wrong. A proper scoring rule: it is minimised by stating
/// your true belief.
pub fn brier(prob: i64, outcome: bool) -> i64 {
    let o = if outcome { ONE } else { 0 };
    let d = (prob - o) as i128;
    ((d * d) >> 32) as i64
}

/// Surprisal in bits: `-log2(p)` for the branch that happened. Also proper,
/// and unlike Brier it punishes confident errors without bound — which is why
/// the clamp in [`update`] matters.
pub fn log_score(prob: i64, outcome: bool) -> i64 {
    let p = if outcome { prob } else { ONE - prob };
    let p = p.clamp(1, ONE);
    -log2_fix(p as u64)
}
