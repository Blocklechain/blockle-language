//! A colony of snails: many shells, pooled beliefs.
//!
//! # Why a colony rather than a bigger snail
//!
//! Gastropods never reached a million neurons; they stop in the tens of
//! thousands. The phylum did scale, into cephalopods — *Octopus vulgaris* has
//! around five hundred million neurons with roughly two thirds of them **in
//! the arms**, where local ganglia run motor programs semi-autonomously while
//! the central brain issues goals rather than joint angles.
//!
//! So molluscan scaling was architectural, not quantitative. It did not build
//! a bigger snail; it distributed. A colony here follows that: many members,
//! each sensing and believing locally, with their beliefs pooled rather than
//! their parameters merged.
//!
//! # Many shells, never one shell
//!
//! This is the part that is structural rather than decorative, and it took
//! noticing. **Each snail carries its own shell.** You cannot average two
//! shells into one — each records the growth history of one animal.
//!
//! That is exactly right statistically. A member's shell is its personal
//! recalibration, fitted from its own outcomes. Pooling calibration data
//! across members with *different* biases averages those biases and corrects
//! neither; one member's overconfidence cancels another's underconfidence in
//! the fit and both survive in the forecasts. So aggregation happens at the
//! level of **belief**, never at the level of the record. A test asserts that
//! separate shells beat a pooled one.
//!
//! # Averaging probabilities is wrong, and by a known amount
//!
//! Linear averaging of probability forecasts is systematically
//! **underconfident**. If members hold partly independent information, the
//! average throws away the distinction between what they share and what each
//! adds, so the aggregate is less certain than the evidence warrants. The
//! established remedy is to pool in log-odds and then *extremise* — push away
//! from even odds (Satopää and colleagues; Baron, Mellers, Tetlock and Ungar
//! on extremising).
//!
//! # Extremising and correlation discounting are one parameter
//!
//! Here the two corrections this project had been treating separately turn out
//! to be the same thing. Write each member's contribution as the evidence it
//! adds to the shared prior, `eᵢ = logit(pᵢ) - prior`. Then:
//!
//! * if members are **independent**, the posterior adds every contribution:
//!   `prior + Σ eᵢ`;
//! * if members are **fully redundant** — all looking at the same thing — the
//!   evidence must be counted once: `prior + mean(eᵢ)`.
//!
//! Both are the same formula with one factor:
//!
//! ```text
//! z = prior + N_eff · mean(eᵢ)
//!
//! N_eff = N / (1 + (N - 1)·ρ)
//! ```
//!
//! `ρ = 0` gives `N_eff = N`, which is addition. `ρ = 1` gives `N_eff = 1`,
//! which is averaging. Everything useful is in between, and `N_eff` is the
//! **effective sample size** for correlated observations — the design-effect
//! formula, not something invented here. So the extremisation factor *is* the
//! effective number of independent members, and `ρ` is estimable from the
//! members' own disagreement.
//!
//! The gastropod reading is direct: redundancy is **two snails grazing the
//! same patch**. They report the same food, and counting both as independent
//! evidence is how a colony talks itself into confidence it has not earned.

use crate::shell::Shell;
use crate::taxis::channel_gradient;

fn logit(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    (p / (1.0 - p)).ln()
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

/// One snail: a forecaster with its own shell, its own record, and a learned
/// weight expressing how far the colony trusts it.
#[derive(Debug, Clone)]
pub struct Snail {
    pub name: String,
    /// How much the colony trusts this member. Learned, one number.
    pub weight: f64,
    /// This member's own recalibration, fitted from its own outcomes. Never
    /// shared, never pooled.
    pub shell: Option<Shell>,
}

impl Snail {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_string(), weight: 1.0, shell: None }
    }

    /// This member's stated probability after its own recalibration.
    pub fn corrected(&self, raw: f64) -> f64 {
        match &self.shell {
            // Smoothed: a shell is applied to cases it was not fitted on.
            Some(s) => s.apply_with_prior(raw, 0.5),
            None => raw.clamp(1e-12, 1.0 - 1e-12),
        }
    }

    /// Fit this member's shell from its own history alone.
    pub fn recalibrate(&mut self, own_history: &[(f64, bool)]) {
        if let Some(s) = Shell::fit(own_history) {
            self.shell = Some(s);
        }
    }
}

/// An aggregation of snails. Real gastropods clump — aestivating together on a
/// stem, or massing to mate — rather than forming eusocial colonies, so this
/// is an aggregation with pooled belief and nothing more corporate than that.
#[derive(Debug, Clone)]
pub struct Colony {
    pub members: Vec<Snail>,
    /// Shared prior in log-odds.
    pub prior: f64,
    /// Mean pairwise redundancy of the members' evidence, in `[0, 1]`.
    /// Zero means independent, one means all grazing the same patch.
    pub redundancy: f64,
}

impl Colony {
    pub fn new(prior_log_odds: f64) -> Self {
        Self { members: Vec::new(), prior: prior_log_odds, redundancy: 0.0 }
    }

    pub fn admit(&mut self, s: Snail) -> &mut Self {
        self.members.push(s);
        self
    }

    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Effective number of independent members — the design-effect formula.
    /// This is both the extremisation factor and the correlation discount.
    pub fn effective_members(&self) -> f64 {
        let n = self.members.len() as f64;
        if n == 0.0 {
            return 0.0;
        }
        let rho = self.redundancy.clamp(0.0, 1.0);
        n / (1.0 + (n - 1.0) * rho)
    }

    /// Each member's evidence contribution, after its own recalibration.
    fn evidence(&self, raw: &[f64]) -> Vec<f64> {
        self.members
            .iter()
            .zip(raw)
            .map(|(m, r)| logit(m.corrected(*r)) - self.prior)
            .collect()
    }

    /// Pooled belief in log-odds.
    ///
    /// `prior + (N_eff / N) · Σ wᵢ eᵢ`, which is addition at `ρ = 0` with unit
    /// weights and averaging at `ρ = 1`.
    pub fn belief(&self, raw: &[f64]) -> f64 {
        assert_eq!(raw.len(), self.members.len(), "one reading per member");
        if self.members.is_empty() {
            return self.prior;
        }
        let n = self.members.len() as f64;
        let scale = self.effective_members() / n;
        let weighted: f64 = self
            .members
            .iter()
            .zip(self.evidence(raw))
            .map(|(m, e)| m.weight * e)
            .sum();
        self.prior + scale * weighted
    }

    pub fn probability(&self, raw: &[f64]) -> f64 {
        sigmoid(self.belief(raw))
    }

    /// What a naive linear average of the members' probabilities would say.
    ///
    /// Here only so the underconfidence can be measured rather than asserted.
    /// Do not aggregate with this.
    pub fn naive_mean_probability(&self, raw: &[f64]) -> f64 {
        let n = self.members.len() as f64;
        self.members.iter().zip(raw).map(|(m, r)| m.corrected(*r)).sum::<f64>() / n
    }

    /// Estimate redundancy as the mean pairwise correlation of the members'
    /// evidence across a history of joint readings.
    ///
    /// Two snails that always agree are grazing the same patch, and the colony
    /// must stop counting them twice.
    pub fn estimate_redundancy(&mut self, history: &[Vec<f64>]) {
        let n = self.members.len();
        if n < 2 || history.len() < 3 {
            self.redundancy = 0.0;
            return;
        }

        // Column-major evidence, one series per member.
        let series: Vec<Vec<f64>> = (0..n)
            .map(|i| history.iter().map(|row| self.evidence(row)[i]).collect())
            .collect();

        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let mut total = 0.0;
        let mut pairs = 0.0;

        for i in 0..n {
            for j in (i + 1)..n {
                let (a, b) = (&series[i], &series[j]);
                let (ma, mb) = (mean(a), mean(b));
                let mut cov = 0.0;
                let mut va = 0.0;
                let mut vb = 0.0;
                for k in 0..a.len() {
                    let (da, db) = (a[k] - ma, b[k] - mb);
                    cov += da * db;
                    va += da * da;
                    vb += db * db;
                }
                let denominator = (va * vb).sqrt();
                if denominator > 1e-12 {
                    total += cov / denominator;
                }
                pairs += 1.0;
            }
        }

        // Negative correlation is not negative redundancy — it is extra
        // information — so the floor is zero rather than -1.
        self.redundancy = if pairs > 0.0 { (total / pairs).clamp(0.0, 1.0) } else { 0.0 };
    }

    /// Learn how far to trust each member. The gradient is exact: a member's
    /// weight is a channel gain, so one multiply each.
    pub fn learn_weights(&mut self, raw: &[f64], outcome: bool, rate: f64) {
        let p = self.probability(raw);
        let n = self.members.len() as f64;
        let scale = self.effective_members() / n;
        let evidence = self.evidence(raw);
        for (m, e) in self.members.iter_mut().zip(evidence) {
            m.weight -= rate * channel_gradient(p, outcome, scale * e);
            // A member is never trusted negatively: that would be inverting a
            // forecaster, which the shell already does better.
            m.weight = m.weight.max(0.0);
        }
    }
}
