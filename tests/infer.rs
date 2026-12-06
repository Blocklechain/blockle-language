//! The fixed-point inference layer, checked against f64.
//!
//! Integer math that is nearly right is worse than useless for calibration, so
//! every function here is compared with a floating-point reference across its
//! range, and the statistical identities are asserted rather than assumed.

use blockle_radula::infer::*;

fn f(q: i64) -> f64 {
    q as f64 / (1u64 << 32) as f64
}

fn q(x: f64) -> i64 {
    (x * (1u64 << 32) as f64) as i64
}

#[test]
fn probability_and_bits_round_trip() {
    // Measured error is dominated by the Q32.32 quantisation of `p`, so the
    // tolerance tracks the magnitude of `p` rather than being one flat number.
    for &(p, tol) in &[
        (1e-4, 1e-5),
        (0.001, 1e-6),
        (0.01, 1e-7),
        (0.1, 1e-8),
        (0.25, 1e-8),
        (0.5, 1e-9),
        (0.75, 1e-8),
        (0.9, 1e-8),
        (0.99, 1e-7),
    ] {
        let bits = bits_from_prob(q(p));
        let back = f(prob_from_bits(bits));
        assert!((back - p).abs() < tol, "p={p} -> bits={} -> {back}", f(bits));

        let want = (p / (1.0 - p)).log2();
        assert!((f(bits) - want).abs() < tol, "bits for {p}: got {} want {want}", f(bits));
    }
}

/// An extreme prior must survive, because a forecaster needs one-in-a-million
/// and the probability form cannot carry it.
#[test]
fn extreme_priors_keep_their_precision_as_ratios() {
    for &(num, den) in &[(1u64, 1_000_000u64), (1, 10_000), (1, 100), (3, 7)] {
        let got = f(bits_from_ratio(num, den));
        let want = (num as f64 / (den - num) as f64).log2();
        assert!((got - want).abs() < 1e-8, "{num}/{den}: got {got} want {want}");
    }
}

#[test]
fn bits_are_antisymmetric_about_one_half() {
    assert_eq!(bits_from_prob(q(0.5)), 0, "even odds is zero bits");
    for &p in &[0.01, 0.2, 0.37, 0.49] {
        let a = bits_from_prob(q(p));
        let b = bits_from_prob(q(1.0 - p));
        // Measured worst case is 146 units (3.4e-8 bits), from `p` and `1 - p`
        // quantising to values one unit apart.
        assert!((a + b).abs() < 1024, "logit({p}) should be -logit({})", 1.0 - p);
    }
}

#[test]
fn one_bit_of_evidence_doubles_the_odds() {
    let prior = bits_from_prob(q(0.5)); // odds 1:1
    let post = update(prior, ONE); // +1 bit
    let p = f(prob_from_bits(post));
    assert!((p - 2.0 / 3.0).abs() < 1e-7, "odds 2:1 is p=2/3, got {p}");
}

/// The textbook update, done in integers.
///
/// Prior 1-in-10, then evidence with a likelihood ratio of 10. Posterior odds
/// are (1/9) x 10 = 10/9, so p = 10/19.
#[test]
fn the_worked_bayes_example() {
    let prior = bits_from_ratio(1, 10);
    assert!((f(prior) - (1.0f64 / 9.0).log2()).abs() < 1e-6);

    let llr = q(10.0f64.log2()); // a likelihood ratio of 10, in bits
    let post = update(prior, llr);

    let p = f(prob_from_bits(post));
    let want = 10.0 / 19.0;
    assert!((p - want).abs() < 1e-7, "got {p}, want {want}");
}

#[test]
fn updating_is_addition_so_order_cannot_matter() {
    let prior = bits_from_ratio(3, 7);
    let a = q(1.5);
    let b = q(-0.75);
    let c = q(2.25);
    assert_eq!(update(update(prior, a), b), update(update(prior, b), a));
    assert_eq!(
        update(update(update(prior, a), b), c),
        update(update(update(prior, c), a), b),
        "evidence commutes, which is what makes a shell order-independent"
    );
}

#[test]
fn habituation_discounts_correlated_evidence() {
    let llr = q(4.0);
    assert_eq!(discount(llr, ONE), llr, "full weight changes nothing");
    assert_eq!(discount(llr, 0), 0, "fully habituated evidence moves nothing");
    assert!((f(discount(llr, ONE / 2)) - 2.0).abs() < 1e-7, "half weight halves the bits");

    // Ten repeats of the same evidence, each half as persuasive as the last,
    // converge instead of marching off to certainty.
    let mut belief = bits_from_prob(q(0.5));
    let mut w = ONE;
    for _ in 0..10 {
        belief = update(belief, discount(llr, w));
        w /= 2;
    }
    let p = f(prob_from_bits(belief));
    assert!(p < 0.9999, "geometric discounting must not reach certainty, got {p}");
    assert!(p > 0.9, "but it should still be persuaded, got {p}");
}

#[test]
fn cromwells_rule_holds_under_any_amount_of_evidence() {
    let mut belief = bits_from_prob(q(0.5));
    for _ in 0..10_000 {
        belief = update(belief, q(10.0));
    }
    assert_eq!(belief, MAX_BITS, "belief must clamp, not wrap");
    let p = prob_from_bits(belief);
    assert!(p < ONE, "probability must never reach one");
    assert!(p > 0, "nor zero");
    // And the clamp is reversible: contrary evidence still moves it.
    let moved = update(belief, q(-80.0));
    assert!(moved < belief, "a saturated belief must still be movable");
}

#[test]
fn brier_is_zero_when_right_and_one_when_wrong() {
    assert_eq!(brier(ONE - 1, true) >> 20, 0, "a confident correct call scores ~0");
    assert!((f(brier(q(0.5), true)) - 0.25).abs() < 1e-7);
    assert!((f(brier(q(0.0), true)) - 1.0).abs() < 1e-6, "maximally wrong is 1");
    // symmetry: predicting p for an event is as good as 1-p for its negation
    // Two units apart, because q(0.3) and ONE - q(0.7) differ by one.
    assert!((brier(q(0.3), true) - brier(q(0.7), false)).abs() < 16);
}

#[test]
fn log_score_is_one_bit_at_even_odds() {
    assert!((f(log_score(q(0.5), true)) - 1.0).abs() < 1e-7, "a coin flip costs one bit");
    assert!(f(log_score(q(0.99), true)) < 0.02, "being right confidently is cheap");
    assert!(f(log_score(q(0.01), true)) > 6.0, "being wrong confidently is dear");
    // The asymmetry is the point: Brier caps the penalty, surprisal does not.
    assert!(
        f(log_score(q(0.001), true)) > f(log_score(q(0.01), true)),
        "more confident and still wrong must cost strictly more"
    );
}

#[test]
fn everything_is_monotone() {
    let mut last = i64::MIN;
    let mut p = 0.001;
    while p < 0.999 {
        let bits = bits_from_prob(q(p));
        assert!(bits > last, "bits must increase with probability at p={p}");
        last = bits;
        p += 0.001;
    }

    let mut last_p = -1;
    let mut z = -30.0;
    while z < 30.0 {
        let pr = prob_from_bits(q(z));
        assert!(pr >= last_p, "probability must not decrease with bits at z={z}");
        last_p = pr;
        z += 0.01;
    }
}

#[test]
fn accuracy_holds_across_the_whole_range() {
    let mut worst = 0.0f64;
    let mut z = -35.0;
    while z < 35.0 {
        let got = f(prob_from_bits(q(z)));
        let want = 1.0 / (1.0 + (-z * std::f64::consts::LN_2).exp());
        worst = worst.max((got - want).abs());
        z += 0.05;
    }
    assert!(worst < 1e-8, "worst sigmoid error {worst} is too large");
}
