//! Monotone recalibration and the score decomposition.
//!
//! The decomposition identity is exact by construction, so it is asserted
//! exactly. The interesting tests are the ones that distinguish forecasters a
//! single number cannot: in particular that a perfectly calibrated forecaster
//! can be worth nothing at all.

use blockle_radula::score::{Brier, LogScore, ScoringRule, Spherical};
use blockle_radula::shell::*;

/// `n` forecasts of `p`, with exactly `p·n` of them coming true. Deterministic,
/// so no test here depends on a sample.
fn exact(p: f64, n: usize) -> Vec<(f64, bool)> {
    let hits = (p * n as f64).round() as usize;
    (0..n).map(|i| (p, i < hits)).collect()
}

/// Calibrated and informative: states 0.1 through 0.9, and each comes true at
/// the rate stated.
fn calibrated_and_sharp() -> Vec<(f64, bool)> {
    (1..10).flat_map(|b| exact(b as f64 / 10.0, 200)).collect()
}

#[test]
fn the_decomposition_identity_is_exact() {
    let data = calibrated_and_sharp();
    let shell = Shell::fit(&data).unwrap();
    for (name, residual) in [
        ("log score", decompose(&LogScore, &data, &shell).residual()),
        ("Brier", decompose(&Brier, &data, &shell).residual()),
        ("spherical", decompose(&Spherical, &data, &shell).residual()),
    ] {
        assert!(residual.abs() < 1e-12, "{name}: identity off by {residual:e}");
    }
}

#[test]
fn both_components_are_non_negative_exactly() {
    // Neither the identity map nor the constant map can beat the optimal
    // monotone fit, because both are themselves monotone. The bound is exact,
    // not approximate, so the tolerance here is float noise only — and it
    // holds for the unbounded rule too, because the raw fit is never
    // contradicted by the sample it was fitted to.
    for data in [calibrated_and_sharp(), overconfident(), squashed()] {
        let shell = Shell::fit(&data).unwrap();
        for (name, d) in [
            ("Brier", decompose(&Brier, &data, &shell)),
            ("log score", decompose(&LogScore, &data, &shell)),
            ("spherical", decompose(&Spherical, &data, &shell)),
        ] {
            assert!(d.miscalibration >= -1e-12, "{name}: MCB was {}", d.miscalibration);
            assert!(d.discrimination >= -1e-12, "{name}: DSC was {}", d.discrimination);
        }
    }
}

/// And the trade that keeps it exact, written down. Smoothing is the right
/// choice in production and does move off the optimum, so it can make
/// miscalibration very slightly negative — which is why `decompose` does not
/// smooth on the caller's behalf.
#[test]
fn smoothing_trades_the_exact_bound_for_safety_out_of_sample() {
    let data = calibrated_and_sharp();
    let shell = Shell::fit(&data).unwrap();

    let raw: Vec<(f64, bool)> = data.iter().map(|&(p, y)| (shell.apply(p), y)).collect();
    let smoothed: Vec<(f64, bool)> =
        data.iter().map(|&(p, y)| (shell.apply_with_prior(p, 0.5), y)).collect();

    let s_raw = mean_score(&Brier, &raw);
    let s_smooth = mean_score(&Brier, &smoothed);
    assert!(s_raw <= s_smooth + 1e-15, "the raw fit is the optimum, in sample");
    assert!(s_smooth - s_raw < 1e-4, "and smoothing costs very little: {}", s_smooth - s_raw);
}

/// The headline. A forecaster that always states the base rate is perfectly
/// calibrated — miscalibration zero — and worth precisely nothing, which only
/// the discrimination term reveals.
#[test]
fn a_base_rate_forecaster_is_perfectly_calibrated_and_worthless() {
    let real = calibrated_and_sharp();
    let base = real.iter().filter(|(_, y)| *y).count() as f64 / real.len() as f64;
    // Same outcomes, but every forecast is the base rate.
    let lazy: Vec<(f64, bool)> = real.iter().map(|&(_, y)| (base, y)).collect();

    let shell = Shell::fit(&lazy).unwrap();
    let d = decompose(&Brier, &lazy, &shell);

    assert!(d.miscalibration.abs() < 1e-6, "it is calibrated: MCB {}", d.miscalibration);
    assert!(d.discrimination.abs() < 1e-6, "and useless: DSC {}", d.discrimination);
    assert!(sharpness(&lazy) < 1e-12, "with no sharpness at all");

    // The honest forecaster has the same calibration and real discrimination.
    let honest_shell = Shell::fit(&real).unwrap();
    let honest = decompose(&Brier, &real, &honest_shell);
    assert!(honest.miscalibration.abs() < 1e-3, "also calibrated: {}", honest.miscalibration);
    assert!(
        honest.discrimination > 0.05,
        "but it discriminates: DSC {}",
        honest.discrimination
    );
    assert!(honest.score < d.score, "and so scores better overall");
}

/// States 0.95 and 0.05, is right 60% and 40% of the time. Calibration is the
/// problem, and the decomposition says so.
fn overconfident() -> Vec<(f64, bool)> {
    let mut v = exact(0.6, 500);
    for e in v.iter_mut() {
        e.0 = 0.95;
    }
    let mut lo = exact(0.4, 500);
    for e in lo.iter_mut() {
        e.0 = 0.05;
    }
    v.extend(lo);
    v
}

#[test]
fn overconfidence_shows_up_as_miscalibration_not_as_ignorance() {
    let data = overconfident();
    let shell = Shell::fit(&data).unwrap();
    let d = decompose(&Brier, &data, &shell);

    assert!(d.miscalibration > 0.05, "miscalibration should be large: {}", d.miscalibration);
    // It still discriminates: its ordering is right even though its numbers
    // are not, which is exactly what recalibration can repair.
    assert!(d.discrimination > 0.0, "it does order cases correctly: {}", d.discrimination);
}

/// Systematically halves every probability. Perfectly informative, badly
/// calibrated — and monotone, so the shell undoes it completely.
fn squashed() -> Vec<(f64, bool)> {
    (1..10)
        .flat_map(|b| {
            let truth = b as f64 / 10.0;
            let mut v = exact(truth, 200);
            for e in v.iter_mut() {
                e.0 = truth / 2.0;
            }
            v
        })
        .collect()
}

#[test]
fn a_monotone_distortion_is_fully_recoverable() {
    let data = squashed();
    let shell = Shell::fit(&data).unwrap();
    let d = decompose(&Brier, &data, &shell);

    assert!(d.miscalibration > 0.01, "the distortion shows: MCB {}", d.miscalibration);
    assert!(d.discrimination > 0.05, "the information survives: DSC {}", d.discrimination);

    // Recalibrating recovers the stated probabilities.
    for &truth in &[0.2f64, 0.5, 0.8] {
        let got = shell.apply(truth / 2.0);
        assert!((got - truth).abs() < 0.02, "shell should map {} back to {truth}, got {got}", truth / 2.0);
    }

    let recal: Vec<(f64, bool)> = data.iter().map(|&(p, y)| (shell.apply(p), y)).collect();
    assert!(
        mean_score(&Brier, &recal) < mean_score(&Brier, &data),
        "recalibration must improve the score"
    );
}

#[test]
fn the_fit_is_monotone_even_when_the_data_is_not() {
    // Deliberately inverted: higher forecasts come true less often.
    let mut data = Vec::new();
    for b in 1..10 {
        let stated = b as f64 / 10.0;
        let truth = 1.0 - stated;
        let mut v = exact(truth, 100);
        for e in v.iter_mut() {
            e.0 = stated;
        }
        data.extend(v);
    }
    let shell = Shell::fit(&data).unwrap();
    assert!(shell.is_monotone(), "pool-adjacent-violators must restore monotonicity");
    // Fully inverted evidence pools into a single whorl: the shell concludes
    // the forecaster carries no usable ordering, which is correct.
    assert_eq!(shell.whorls().len(), 1, "whorls: {:?}", shell.whorls());

    let d = decompose(&Brier, &data, &shell);
    assert!(d.discrimination.abs() < 1e-6, "no monotone skill: DSC {}", d.discrimination);
}

/// The cited result: one pool-adjacent-violators fit is optimal for every
/// binary proper scoring rule, not only squared error.
#[test]
fn one_fit_is_optimal_under_more_than_one_rule() {
    let data = squashed();
    let shell = Shell::fit(&data).unwrap();
    let fitted: Vec<(f64, bool)> = data.iter().map(|&(p, y)| (shell.apply(p), y)).collect();

    // Competing monotone maps: identity, the constant base rate, and two
    // plausible hand-tuned rescalings.
    let base = shell.base_rate();
    let candidates: Vec<Vec<(f64, bool)>> = vec![
        data.clone(),
        data.iter().map(|&(_, y)| (base, y)).collect(),
        data.iter().map(|&(p, y)| ((p * 2.0).min(1.0), y)).collect(),
        data.iter().map(|&(p, y)| ((p * 1.8 + 0.02).min(1.0), y)).collect(),
    ];

    for (label, rule) in [("Brier", &Brier as &dyn ScoringRule), ("log score", &LogScore)] {
        let best = mean_score_dyn(rule, &fitted);
        for (i, c) in candidates.iter().enumerate() {
            let other = mean_score_dyn(rule, c);
            assert!(
                best <= other + 1e-9,
                "{label}: the fit scored {best} but candidate {i} scored {other}"
            );
        }
    }
}

fn mean_score_dyn(rule: &dyn ScoringRule, obs: &[(f64, bool)]) -> f64 {
    obs.iter().map(|&(p, y)| rule.loss(p, y)).sum::<f64>() / obs.len() as f64
}

#[test]
fn equal_forecasts_are_pooled_so_input_order_cannot_matter() {
    let mut a = calibrated_and_sharp();
    let shell_a = Shell::fit(&a).unwrap();
    a.reverse();
    let shell_b = Shell::fit(&a).unwrap();
    assert_eq!(shell_a, shell_b, "the fit must not depend on arrival order");
}

/// A pure whorl recalibrates to certainty, which is the hazard the prior
/// exists for. Asserted, so the footgun is documented by a failing-if-removed
/// test rather than by a comment.
#[test]
fn a_pure_whorl_reaches_certainty_without_a_prior() {
    // Every forecast of 0.9 came true; every forecast of 0.1 did not.
    let mut data = exact(1.0, 50);
    for e in data.iter_mut() {
        e.0 = 0.9;
    }
    let mut miss = exact(0.0, 50);
    for e in miss.iter_mut() {
        e.0 = 0.1;
    }
    data.extend(miss);

    let shell = Shell::fit(&data).unwrap();
    assert_eq!(shell.apply(0.9), 1.0, "the raw fit asserts certainty");
    assert_eq!(shell.apply(0.1), 0.0, "and impossibility");

    // Which the log score would price at infinity on the first surprise.
    assert!(LogScore.loss(shell.apply(0.1), true) > 30.0);

    // The prior keeps it finite and honest about a sample of fifty.
    let smoothed = shell.apply_with_prior(0.9, 0.5);
    assert!(smoothed < 1.0 && smoothed > 0.98, "smoothed to {smoothed}");
    assert!(LogScore.loss(shell.apply_with_prior(0.1, 0.5), true) < 6.0);
}

/// The honest use: fit on data the forecaster has not been judged on.
#[test]
fn a_shell_fitted_out_of_sample_still_recovers_the_distortion() {
    let all = squashed();
    // Interleaved rather than cut in half, so both sides span the whole range
    // of forecasts; a split by position would train on the low ones only.
    let train: Vec<(f64, bool)> = all.iter().step_by(2).copied().collect();
    let test: Vec<(f64, bool)> = all.iter().skip(1).step_by(2).copied().collect();
    assert!(!train.is_empty() && !test.is_empty());

    let shell = Shell::fit(&train).unwrap();
    let recal: Vec<(f64, bool)> = test.iter().map(|&(p, y)| (shell.apply_with_prior(p, 0.5), y)).collect();

    assert!(
        mean_score(&Brier, &recal) < mean_score(&Brier, &test),
        "a shell fitted on held-back data should still improve the score"
    );
}
