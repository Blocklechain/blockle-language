//! Properness, verified numerically rather than asserted.
//!
//! The central claim is that the certified rules reward honesty and the
//! improper ones do not. Both halves are tested: if `AbsoluteError` quietly
//! passed `verify_proper`, the distinction the type system enforces would be
//! meaningless.

use blockle_radula::score::*;

#[test]
fn the_certified_rules_reward_honesty() {
    verify_proper(&LogScore, 200).expect("log score must be proper");
    verify_proper(&Brier, 200).expect("Brier must be proper");
    verify_proper(&Spherical, 200).expect("spherical must be proper");
}

/// The other half of the claim, and it has two distinct halves of its own.
/// Absolute error is not even proper: lying beats honesty outright.
#[test]
fn absolute_error_rewards_lying_outright() {
    let v = verify_proper(&AbsoluteError, 100).expect_err("absolute error is improper");
    println!("absolute error: {v}");

    // The defining defect, stated directly rather than through wherever the
    // scan happens to find its first violation: below even odds you do at
    // least as well claiming impossibility as telling the truth, and above it
    // claiming certainty.
    for &truth in &[0.1, 0.2, 0.3, 0.4] {
        let honest = AbsoluteError.expected_loss(truth, truth);
        let deny = AbsoluteError.expected_loss(truth, 0.0);
        assert!(deny <= honest, "truth={truth}: denial {deny} should beat honesty {honest}");
    }
    for &truth in &[0.6, 0.7, 0.8, 0.9] {
        let honest = AbsoluteError.expected_loss(truth, truth);
        let insist = AbsoluteError.expected_loss(truth, 1.0);
        assert!(insist <= honest, "truth={truth}: certainty {insist} should beat honesty {honest}");
    }
}

/// Accuracy's defect is subtler and much more common, and the tests found it
/// rather than the other way round: **accuracy is proper.** Honesty is never
/// beaten. It is not *strictly* proper, because every forecast on the correct
/// side of one half ties with the truth — so it exerts no pressure at all
/// toward a calibrated number, and it is flat almost everywhere so there is no
/// gradient either. That is why the sealed marker is strictness, not
/// properness.
#[test]
fn accuracy_is_proper_but_not_strictly_so() {
    verify_proper(&Accuracy, 100).expect("accuracy is in fact proper — honesty is never beaten");

    let v = verify_strictly_proper(&Accuracy, 100)
        .expect_err("but it is indifferent, so not strictly proper");
    println!("accuracy: {v}");

    // The indifference, directly: believing 0.6 and claiming 0.99 scores the
    // same, so nothing in the objective objects to recklessness.
    let honest = Accuracy.expected_loss(0.6, 0.6);
    let reckless = Accuracy.expected_loss(0.6, 0.99);
    assert!((honest - reckless).abs() < 1e-12, "{honest} vs {reckless} should tie exactly");
}

/// And the certified rules clear the stronger bar.
#[test]
fn the_certified_rules_are_strictly_proper() {
    verify_strictly_proper(&LogScore, 100).expect("log score");
    verify_strictly_proper(&Brier, 100).expect("Brier");
    verify_strictly_proper(&Spherical, 100).expect("spherical");
}

/// Brier is the Savage rule for `G(p) = -p(1-p)`. If this identity failed, the
/// construction would not be the thing it claims to be.
#[test]
fn savage_reproduces_brier_from_its_generator() {
    let s = Savage::checked(|p| -p * (1.0 - p), |p| 2.0 * p - 1.0, "Brier via Savage")
        .expect("that generator is convex");

    for &q in &[0.05, 0.2, 0.5, 0.77, 0.95] {
        for &y in &[true, false] {
            let a = s.loss(q, y);
            let b = Brier.loss(q, y);
            assert!((a - b).abs() < 1e-12, "q={q} y={y}: savage {a} vs brier {b}");
        }
    }
    verify_proper(&s, 200).expect("and it is proper");
}

/// The log score is the Savage rule for negative entropy.
#[test]
fn savage_reproduces_the_log_score_from_negative_entropy() {
    let s = Savage::checked(
        |p| p * p.ln() + (1.0 - p) * (1.0 - p).ln(),
        |p| (p / (1.0 - p)).ln(),
        "log score via Savage",
    )
    .expect("negative entropy is convex");

    for &q in &[0.05, 0.2, 0.5, 0.77, 0.95] {
        for &y in &[true, false] {
            let a = s.loss(q, y);
            let b = LogScore.loss(q, y);
            assert!((a - b).abs() < 1e-9, "q={q} y={y}: savage {a} vs log {b}");
        }
    }
}

/// A generator nobody has named, proper because of its shape alone. This is
/// the point of the construction: extensibility that cannot introduce a hole.
#[test]
fn an_arbitrary_convex_generator_gives_a_proper_rule() {
    // G(p) = p^4 + (1-p)^4, convex on (0,1).
    let s = Savage::checked(
        |p| p.powi(4) + (1.0 - p).powi(4),
        |p| 4.0 * p.powi(3) - 4.0 * (1.0 - p).powi(3),
        "quartic",
    )
    .expect("quartic generator is convex");
    verify_proper(&s, 200).expect("and so the rule is proper, without anyone checking it");
}

#[test]
fn a_concave_generator_is_refused() {
    // G(p) = p(1-p) is concave — the sign error that would silently produce an
    // improper rule.
    let e = Savage::checked(|p| p * (1.0 - p), |p| 1.0 - 2.0 * p, "wrong sign")
        .expect_err("must be refused");
    assert!(matches!(e, NotProper::NotConvex { .. }), "got {e}");
    println!("{e}");
}

/// A convex generator with the wrong derivative still breaks properness, and
/// is the easier mistake to make, so it is checked separately.
#[test]
fn a_mismatched_derivative_is_refused() {
    let e = Savage::checked(
        |p| -p * (1.0 - p),
        |p| 2.0 * p, // missing the -1
        "bad derivative",
    )
    .expect_err("must be refused");
    assert!(matches!(e, NotProper::DerivativeMismatch { .. }), "got {e}");
    println!("{e}");
}

/// Properness is about the objective; calibration is what you observe. Both
/// are needed, because a proper objective does not by itself prove the model
/// converged.
#[test]
fn reliability_separates_a_calibrated_forecaster_from_an_overconfident_one() {
    // A calibrated forecaster: when it says 0.3, it happens 30% of the time.
    let mut calibrated = Vec::new();
    for b in 1..10 {
        let p = b as f64 / 10.0;
        for i in 0..1000 {
            calibrated.push((p, (i as f64 / 1000.0) < p));
        }
    }
    for bucket in reliability(&calibrated, 10).iter().filter(|b| b.count > 0) {
        assert!(
            (bucket.stated - bucket.observed).abs() < 0.02,
            "calibrated: stated {} vs observed {}",
            bucket.stated,
            bucket.observed
        );
    }

    // An overconfident one: states 0.95 but is right 60% of the time. Its
    // Brier score is poor and its reliability gap is obvious.
    let overconfident: Vec<(f64, bool)> =
        (0..1000).map(|i| (0.95, (i as f64 / 1000.0) < 0.6)).collect();
    let b = &reliability(&overconfident, 10)[9];
    assert!((b.stated - 0.95).abs() < 1e-9);
    assert!((b.observed - 0.6).abs() < 0.02, "observed {}", b.observed);
    assert!(b.stated - b.observed > 0.3, "the gap is the diagnosis");
}

/// The three proper rules disagree about how much a confident error costs, and
/// that disagreement is the reason to have more than one.
#[test]
fn the_proper_rules_differ_in_how_they_punish_confident_error() {
    let wrong = 0.01; // said 1%, it happened
    let log = LogScore.loss(wrong, true);
    let brier = Brier.loss(wrong, true);
    let sph = Spherical.loss(wrong, true);

    assert!(log > 4.0, "surprisal is unbounded: {log}");
    assert!(brier <= 1.0, "Brier is bounded by one: {brier}");
    assert!(sph.abs() <= 1.0, "spherical is bounded: {sph}");
}
