//! The shell: monotone recalibration, and the decomposition it makes possible.
//!
//! # Why calibration alone is worthless
//!
//! A forecaster that always states the base rate is **perfectly calibrated**.
//! When it says 30%, it happens 30% of the time, because it says 30% every
//! time. It is also completely useless, and no calibration metric alone can
//! tell you so.
//!
//! What a score must therefore be separated into is *miscalibration* — how far
//! the stated probabilities are from the frequencies they imply — and
//! *discrimination*, whether the forecaster distinguishes cases at all.
//! Gneiting's formulation of the goal is the right one: **maximise sharpness
//! subject to calibration.** Either half on its own is satisfiable by a
//! useless forecaster.
//!
//! # Why the shell
//!
//! The name is earned rather than applied. A gastropod shell grows by
//! accretion at the aperture and **cannot shrink**: whorl radius along the
//! spiral is monotone non-decreasing, and that constraint is the shell's
//! defining structural property.
//!
//! The principled recalibration of a forecaster is **isotonic regression** —
//! the best fitting *non-decreasing* map from stated probability to observed
//! frequency. Its algorithm, pool-adjacent-violators, walks the forecasts in
//! order and merges any adjacent pair whose rates go the wrong way, pooling
//! them into one segment. A forecast map may no more invert order than a shell
//! may narrow as it turns; where the data says otherwise, adjacent segments
//! are pooled until monotonicity is restored.
//!
//! Same constraint, same remedy. The whorls here are the blocks of the fit.
//!
//! # One fit serves every proper rule
//!
//! The pool-adjacent-violators solution is simultaneously optimal for **all**
//! binary proper scoring rules, not only for squared error — a result of
//! Brümmer and du Preez, "The PAV algorithm optimizes binary proper scoring
//! rules" (arXiv:1304.2331). So the shell is fitted once and the decomposition
//! below is available for the log score, Brier and spherical alike. A test
//! checks that one fit does beat alternatives under more than one rule.
//!
//! # The decomposition
//!
//! With `S` a strictly proper score, `r` the shell's recalibration of the
//! forecasts, and `b` the base rate stated constantly:
//!
//! ```text
//! MCB = S(forecasts) - S(recalibrated)     miscalibration, >= 0
//! DSC = S(base rate) - S(recalibrated)     discrimination,  >= 0
//! UNC = S(base rate)                       uncertainty, the problem's own
//!
//! S(forecasts) = MCB - DSC + UNC
//! ```
//!
//! That identity is exact by construction, which makes it testable rather than
//! merely plausible. Both components are non-negative because the identity map
//! and the constant map are themselves monotone, so neither can beat the
//! optimal monotone fit. This is the CORP decomposition of Dimitriadis,
//! Gneiting and Jordan; it replaces fixed binning, whose answer depends on the
//! bins chosen.
//!
//! # The caveat that matters
//!
//! A shell fitted and applied to the **same** data is optimistic: the fit has
//! seen the outcomes, so `S(recalibrated)` is too low and `MCB` too high.
//! [`Shell::fit`] and [`Shell::apply`] are therefore separate, so holding data
//! back is the natural thing to do rather than an extra step. In-sample
//! numbers are a diagnostic, not an estimate.

use crate::score::{ScoringRule, StrictlyProper};

/// One whorl of the fit: a maximal run of forecasts sharing a pooled rate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Whorl {
    /// Lowest stated forecast pooled into this whorl.
    pub from: f64,
    /// Highest stated forecast pooled into this whorl.
    pub to: f64,
    /// Observed frequency across the whorl — the recalibrated probability.
    ///
    /// This can be exactly 0 or 1 when a whorl is pure, which is a hazard
    /// rather than a convenience: see [`Shell::apply_with_prior`].
    pub rate: f64,
    /// Outcomes that occurred in this whorl.
    pub hits: f64,
    /// Forecasts pooled here.
    pub count: usize,
}

/// A monotone recalibration map, fitted by pool-adjacent-violators.
#[derive(Debug, Clone, PartialEq)]
pub struct Shell {
    whorls: Vec<Whorl>,
    base_rate: f64,
    count: usize,
}

impl Shell {
    /// Fit the shell to forecast–outcome pairs.
    ///
    /// Identical forecasts are pooled before the walk, so the result does not
    /// depend on the order equal forecasts happened to arrive in.
    pub fn fit(observations: &[(f64, bool)]) -> Option<Self> {
        if observations.is_empty() {
            return None;
        }

        let hits = observations.iter().filter(|(_, y)| *y).count();
        let base_rate = hits as f64 / observations.len() as f64;

        let mut sorted: Vec<(f64, bool)> = observations
            .iter()
            .map(|&(p, y)| (p.clamp(0.0, 1.0), y))
            .collect();
        sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("forecasts must not be NaN"));

        // Pool exactly-equal forecasts first: they cannot be ordered against
        // each other, so leaving it to the merge step would make the answer
        // depend on input order.
        let mut groups: Vec<(f64, f64, usize)> = Vec::new(); // (forecast, hits, count)
        for (p, y) in sorted {
            match groups.last_mut() {
                Some(g) if g.0 == p => {
                    g.1 += if y { 1.0 } else { 0.0 };
                    g.2 += 1;
                }
                _ => groups.push((p, if y { 1.0 } else { 0.0 }, 1)),
            }
        }

        // Pool adjacent violators. Walking left to right and merging back
        // whenever the previous whorl's rate exceeds this one's is the whole
        // algorithm: it restores the monotonicity the shell requires.
        let mut stack: Vec<Whorl> = Vec::new();
        let mut sums: Vec<f64> = Vec::new();
        for (p, hits, n) in groups {
            stack.push(Whorl { from: p, to: p, rate: hits / n as f64, hits, count: n });
            sums.push(hits);

            while stack.len() >= 2 {
                let b = stack[stack.len() - 1];
                let a = stack[stack.len() - 2];
                if a.rate <= b.rate + 1e-15 {
                    break;
                }
                let n = a.count + b.count;
                let hits = sums[sums.len() - 2] + sums[sums.len() - 1];
                stack.pop();
                stack.pop();
                sums.pop();
                sums.pop();
                stack.push(Whorl { from: a.from, to: b.to, rate: hits / n as f64, hits, count: n });
                sums.push(hits);
            }
        }

        Some(Self { whorls: stack, base_rate, count: observations.len() })
    }

    /// The whorls, in increasing order of forecast.
    pub fn whorls(&self) -> &[Whorl] {
        &self.whorls
    }

    /// Base rate of the data fitted.
    pub fn base_rate(&self) -> f64 {
        self.base_rate
    }

    /// Observations fitted.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Recalibrate one forecast: the rate of the last whorl beginning at or
    /// below it. A forecast below every whorl takes the first whorl's rate.
    ///
    /// **This can return exactly 0 or 1.** A whorl in which every outcome went
    /// the same way recalibrates to certainty, and certainty is wrong: it
    /// asserts that nothing could have gone otherwise on the evidence of a
    /// finite, possibly small, sample. Fed to the log score out of sample, one
    /// such forecast that turns out wrong costs an unbounded amount, so a
    /// single surprise destroys the record. Use [`Shell::apply_with_prior`]
    /// unless you specifically want the raw fit.
    pub fn apply(&self, forecast: f64) -> f64 {
        self.whorl_at(forecast).rate
    }

    /// Recalibrate with `alpha` pseudo-observations of each outcome added to
    /// the whorl — Laplace smoothing, `alpha = 0.5` being the Jeffreys prior.
    ///
    /// This is Cromwell's rule again, arriving where it does real work: no
    /// finite run of one outcome justifies asserting the other is impossible.
    /// Prefer this whenever the recalibrated forecasts will be scored by a
    /// rule with an unbounded penalty, which is to say whenever they matter.
    pub fn apply_with_prior(&self, forecast: f64, alpha: f64) -> f64 {
        let w = self.whorl_at(forecast);
        (w.hits + alpha) / (w.count as f64 + 2.0 * alpha)
    }

    fn whorl_at(&self, forecast: f64) -> &Whorl {
        let f = forecast.clamp(0.0, 1.0);
        // Binary search, not a scan. Pool-adjacent-violators emits the whorls
        // in increasing order of forecast, so they are already sorted — and a
        // shell fitted on twenty thousand observations had 145 of them, which
        // made a linear scan the entire cost of a lookup. Measured, then fixed.
        let i = self.whorls.partition_point(|w| w.from <= f + 1e-15);
        &self.whorls[i.saturating_sub(1)]
    }

    /// True when the fit is non-decreasing — the shell property, which the
    /// algorithm should guarantee and which a test checks rather than trusts.
    pub fn is_monotone(&self) -> bool {
        self.whorls.windows(2).all(|w| w[0].rate <= w[1].rate + 1e-12)
    }
}

/// A score split into what it says about calibration and about skill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decomposition {
    /// The score as it stands. Lower is better.
    pub score: f64,
    /// How much of the score is avoidable by recalibration alone. Zero means
    /// perfectly calibrated; it says nothing about usefulness.
    pub miscalibration: f64,
    /// How much better than stating the base rate every time. **Zero means the
    /// forecaster is worthless, however well calibrated it is.**
    pub discrimination: f64,
    /// The score of always stating the base rate — the problem's own
    /// difficulty, which no forecaster can improve on by being clever.
    pub uncertainty: f64,
}

impl Decomposition {
    /// `score == miscalibration - discrimination + uncertainty`, exactly.
    pub fn residual(&self) -> f64 {
        self.score - (self.miscalibration - self.discrimination + self.uncertainty)
    }
}

/// Mean score of a forecaster under a rule.
pub fn mean_score<R: ScoringRule>(rule: &R, observations: &[(f64, bool)]) -> f64 {
    if observations.is_empty() {
        return f64::NAN;
    }
    observations.iter().map(|&(p, y)| rule.loss(p, y)).sum::<f64>() / observations.len() as f64
}

/// Decompose a score into miscalibration, discrimination and uncertainty.
///
/// Requires a **strictly** proper rule: under a rule that is merely proper the
/// components lose their meaning, since an indifferent rule cannot distinguish
/// a calibrated forecaster from a reckless one in the first place.
///
/// `shell` is normally fitted on held-back data. Pass a shell fitted on these
/// same observations only as a diagnostic — see the module note on optimism.
///
/// Uses the **raw** fit, so `miscalibration` and `discrimination` are exactly
/// non-negative. If you recalibrate for production use
/// [`Shell::apply_with_prior`]: that is better out of sample and slightly off
/// the optimum, which is a trade this function does not make on your behalf.
pub fn decompose<R: StrictlyProper>(
    rule: &R,
    observations: &[(f64, bool)],
    shell: &Shell,
) -> Decomposition {
    let score = mean_score(rule, observations);

    // The raw fit, deliberately. Smoothing would move off the optimum and so
    // break the non-negativity of `miscalibration` below, which is a property
    // worth keeping exact. It is safe here because a pure whorl is pure *in
    // the data being scored*: the fit is never contradicted by its own sample,
    // so even an unbounded rule stays finite. The prior exists for the other
    // case — a shell applied to data it was not fitted on, where a pure whorl
    // genuinely can be wrong.
    let recalibrated: Vec<(f64, bool)> =
        observations.iter().map(|&(p, y)| (shell.apply(p), y)).collect();
    let s_recal = mean_score(rule, &recalibrated);

    let constant: Vec<(f64, bool)> =
        observations.iter().map(|&(_, y)| (shell.base_rate(), y)).collect();
    let s_base = mean_score(rule, &constant);

    Decomposition {
        score,
        miscalibration: score - s_recal,
        discrimination: s_base - s_recal,
        uncertainty: s_base,
    }
}

/// Sharpness: the variance of the forecasts themselves.
///
/// Reported beside the decomposition because it is the half of Gneiting's
/// maxim that calibration says nothing about. A base-rate forecaster has
/// sharpness zero, and is the reason calibration must never be read alone.
pub fn sharpness(observations: &[(f64, bool)]) -> f64 {
    if observations.is_empty() {
        return f64::NAN;
    }
    let n = observations.len() as f64;
    let mean = observations.iter().map(|&(p, _)| p).sum::<f64>() / n;
    observations.iter().map(|&(p, _)| (p - mean) * (p - mean)).sum::<f64>() / n
}
