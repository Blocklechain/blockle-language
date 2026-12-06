//! Borrowed faculties: a frozen model of any size, read as an evidence channel.
//!
//! # Where the parameters go
//!
//! A gastropod's nervous system is **innate**. *Aplysia* has about 20,000
//! neurons whose wiring it did not learn; evolution supplied the structure and
//! learning supplies gains on top of it. The animal does not grow a visual
//! cortex over its lifetime, and it does not need to.
//!
//! So a RADULA agent can carry five hundred million parameters, or five
//! billion, provided they sit where the gastropod keeps them: **frozen, in the
//! substrate it reads through**, not in the part it learns. The learned part
//! stays tiny — one gain per channel, and a monotone recalibration per channel.
//!
//! This is not a workaround. Learning a 500-million-parameter model by
//! perturbation is arithmetically out of reach: the sample requirement for
//! SPSA-style estimation scales roughly with the parameter count, so it would
//! take on the order of 500 million forward passes per gradient step. Frozen
//! substrate plus a thin learned layer is the established answer — linear
//! probing, low-rank adaptation, feature extraction with a logistic head — and
//! it happens to be the biological one.
//!
//! # Kleptoplasty, and why the lease is not decoration
//!
//! Sacoglossan sea slugs such as *Elysia chlorotica* ingest algae and retain
//! the chloroplasts in working order, becoming photosynthetic. Nudibranchs
//! sequester nematocysts from prey into cnidosacs and fire them as their own.
//!
//! Crucially, **a stolen organelle is not replicated.** It degrades, and must
//! be re-acquired. That is the correct contract for a frozen external model:
//! you do not own it, its version moves under you, its calibration drifts, and
//! it can be withdrawn. So a [`Faculty`] is held on a [`Lease`] that expires,
//! measured in observations rather than wall-clock time, because a
//! deterministic agent cannot read a clock.
//!
//! # Calibration is the real work
//!
//! Large pretrained models are reliably **miscalibrated** — confident where
//! they should not be. Post-hoc recalibration is the standard remedy, and
//! [`crate::shell`] is already exactly that: a monotone fit from stated
//! probability to observed frequency. So each borrowed faculty gets its own
//! shell, fitted from outcomes, and the agent learns a gain on top.

use crate::shell::Shell;
use crate::taxis::channel_gradient;

/// Natural log-odds of a probability, clamped away from the asymptotes.
fn logit(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    (p / (1.0 - p)).ln()
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

/// A lease on a borrowed faculty, counted in observations.
///
/// Time is counted in observations, not seconds, so that a run is reproducible
/// and an expiry is attestable. A faculty whose lease has run out contributes
/// nothing until it is renewed — the chloroplast has degraded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lease {
    remaining: u64,
    /// What a renewal restores.
    pub term: u64,
}

impl Lease {
    pub fn new(term: u64) -> Self {
        Self { remaining: term, term }
    }

    pub fn expired(&self) -> bool {
        self.remaining == 0
    }

    pub fn remaining(&self) -> u64 {
        self.remaining
    }

    /// Consume one observation of the lease.
    pub fn consume(&mut self) {
        self.remaining = self.remaining.saturating_sub(1);
    }

    /// Re-acquire. In the animal this means eating more algae; here it means
    /// revalidating the model against fresh outcomes.
    pub fn renew(&mut self) {
        self.remaining = self.term;
    }
}

/// One borrowed faculty: an external model read as an evidence channel.
#[derive(Debug, Clone)]
pub struct Faculty {
    /// What it is, for the record.
    pub name: String,
    /// Its parameter count. Metadata only — nothing here learns them, which is
    /// the point.
    pub frozen_parameters: u64,
    /// The learned gain on this channel. One number.
    pub gain: f64,
    /// The learned monotone recalibration of this channel's output.
    pub shell: Option<Shell>,
    pub lease: Lease,
}

impl Faculty {
    /// Ingest a faculty: name it, record its size, and take a lease.
    pub fn ingest(name: &str, frozen_parameters: u64, term: u64) -> Self {
        Self {
            name: name.to_string(),
            frozen_parameters,
            gain: 1.0,
            shell: None,
            lease: Lease::new(term),
        }
    }

    /// This channel's contribution in natural log-odds, recalibrated if a
    /// shell has been fitted. An expired lease contributes nothing.
    pub fn contribution(&self, raw: f64) -> f64 {
        if self.lease.expired() {
            return 0.0;
        }
        let corrected = match &self.shell {
            // Smoothed, because this is applied out of sample by definition —
            // the faculty is being used on cases it was not fitted to.
            Some(s) => s.apply_with_prior(raw, 0.5),
            None => raw,
        };
        self.gain * logit(corrected)
    }

    /// Fit this channel's recalibration from its own history of
    /// (stated, outcome) pairs.
    pub fn recalibrate(&mut self, history: &[(f64, bool)]) {
        if let Some(s) = Shell::fit(history) {
            self.shell = Some(s);
        }
    }
}

/// The agent's store of borrowed faculties.
///
/// Named for the cnidosac, the sac in which a nudibranch keeps the stinging
/// cells it took from its prey — a store of faculties that are used but not
/// grown.
#[derive(Debug, Clone, Default)]
pub struct Cnidosac {
    pub faculties: Vec<Faculty>,
    /// A prior in log-odds, before any faculty speaks.
    pub prior: f64,
}

impl Cnidosac {
    pub fn new(prior_log_odds: f64) -> Self {
        Self { faculties: Vec::new(), prior: prior_log_odds }
    }

    pub fn ingest(&mut self, f: Faculty) -> &mut Self {
        self.faculties.push(f);
        self
    }

    /// Total frozen parameters the agent reads through.
    pub fn frozen_parameters(&self) -> u64 {
        self.faculties.iter().map(|f| f.frozen_parameters).sum()
    }

    /// Parameters the agent actually learns: one gain per live faculty, plus
    /// one whorl rate per whorl of each fitted shell.
    ///
    /// The ratio between this and [`Self::frozen_parameters`] is the whole
    /// architecture in one number.
    pub fn learned_parameters(&self) -> u64 {
        self.faculties
            .iter()
            .map(|f| 1 + f.shell.as_ref().map_or(0, |s| s.whorls().len() as u64))
            .sum()
    }

    /// Belief in natural log-odds, given each faculty's raw output.
    pub fn belief(&self, raw: &[f64]) -> f64 {
        assert_eq!(raw.len(), self.faculties.len(), "one reading per faculty");
        self.prior
            + self
                .faculties
                .iter()
                .zip(raw)
                .map(|(f, r)| f.contribution(*r))
                .sum::<f64>()
    }

    /// Belief as a probability.
    pub fn probability(&self, raw: &[f64]) -> f64 {
        sigmoid(self.belief(raw))
    }

    /// One learning step: the gradient is the surprise, so this is one
    /// multiply per faculty. Consumes one observation of every lease.
    ///
    /// Only the gains move. Five hundred million frozen parameters are not
    /// touched, which is why this costs nothing.
    pub fn learn(&mut self, raw: &[f64], outcome: bool, rate: f64) {
        let p = self.probability(raw);
        for (f, r) in self.faculties.iter_mut().zip(raw) {
            if !f.lease.expired() {
                let channel = f.contribution(*r) / f.gain.max(1e-12);
                f.gain -= rate * channel_gradient(p, outcome, channel);
            }
            f.lease.consume();
        }
    }

    /// Renew every lease — revalidation, after which the borrowed faculties
    /// count again.
    pub fn renew_all(&mut self) {
        for f in &mut self.faculties {
            f.lease.renew();
        }
    }
}
