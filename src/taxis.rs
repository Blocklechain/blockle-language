//! Gradients, as a gastropod gets them.
//!
//! A snail finds food by following a chemical gradient, and it does so without
//! anything resembling a backward pass. Two mechanisms, both well documented:
//!
//! * **Tropotaxis** — simultaneous bilateral comparison. Two rhinophores
//!   sample at two points and the animal turns toward the stronger. A
//!   two-point spatial difference.
//! * **Klinokinesis** — the animal modulates its turn rate according to
//!   whether concentration is rising or falling as it moves. A temporal
//!   derivative of one scalar.
//!
//! Neither computes a derivative analytically. Both *estimate* one by moving
//! and sampling, which is exactly the family of perturbation methods —
//! simultaneous perturbation stochastic approximation (Spall), evolution
//! strategies, node perturbation. The headline property of SPSA is the one
//! tropotaxis has: **two evaluations estimate the gradient however many
//! parameters there are.**
//!
//! # Where a gradient is exact and free
//!
//! One case needs no estimation at all. For a belief held in log-odds and
//! scored by the log score, the gradient with respect to the log-odds is the
//! prediction error itself:
//!
//! ```text
//! d/dz [-log σ(z)]     = σ(z) - 1 = p - y     (y = 1)
//! d/dz [-log(1 - σ(z))] = σ(z)     = p - y     (y = 0)
//! ```
//!
//! No chain rule, no backward pass, one subtraction. **The gradient is the
//! surprise.** So the belief layer learns exactly, and only deeper structure —
//! a motor primitive's parameters, a channel's weighting — needs the sampled
//! estimate.
//!
//! # The three-factor rule
//!
//! Gastropod learning is not a weight update waiting for a global error. It is
//! a *coincidence*: a pathway recently active, a modulatory signal, and an
//! outcome. In *Aplysia* classical conditioning the CS–US pairing has to fall
//! inside a time window; in *Lymnaea* the cerebral giant cell sets the gain of
//! the whole feeding network from outside it.
//!
//! ```text
//! Δw = tonus × trace × surprise
//! ```
//!
//! [`Trace`] is the eligibility — which parameters were recently involved and
//! so are eligible to change. `tonus` is the modulatory gain. `surprise` is the
//! error above. This is the standard three-factor form, and it is the
//! biologically plausible alternative to backpropagation rather than an
//! approximation of it.
//!
//! # Honest limits
//!
//! Perturbation estimates are noisy and far less sample-efficient than reverse
//! mode. For tens to a few thousand parameters — a controller, a channel
//! weighting, a pattern generator — that is a good trade, because no backward
//! pass is needed and the whole thing runs forward on integers. For a model
//! with millions of parameters it is hopeless, and nothing here should be read
//! as suggesting otherwise. This learns a gastropod's worth of structure,
//! which is the point and also the ceiling.

/// Units, stated because this is exactly where a silent error lives.
///
/// This module works in **natural** log-odds (nats) with the natural log
/// score, which is what makes the gradient come out as a bare `p - y`. The
/// integer layer in [`crate::infer`] works in **bits**, because a binary
/// machine has `exp2` and `log2` as its natural primitives. Converting a
/// gradient between them costs a factor of `ln 2`: multiply by [`LN_2`] going
/// from nats to bits.
pub const LN_2: f64 = std::f64::consts::LN_2;

/// The exact gradient of the log score with respect to log-odds: `p - y`.
///
/// Also the gradient of the Brier score up to a factor, and in general the
/// shape every proper score takes in this parameterisation — which is why the
/// belief layer never needs a sampled estimate.
pub fn surprise(prob: f64, outcome: bool) -> f64 {
    prob - if outcome { 1.0 } else { 0.0 }
}

/// Gradient of the log score with respect to the weight on one evidence
/// channel, where belief is `z = Σ wᵢ · llrᵢ`.
///
/// By the chain rule applied once: `∂L/∂wᵢ = (p - y) · llrᵢ`. One multiply.
pub fn channel_gradient(prob: f64, outcome: bool, llr: f64) -> f64 {
    surprise(prob, outcome) * llr
}

/// An eligibility trace: what was recently active, and so may be changed.
///
/// Decays geometrically, which is what gives conditioning its time window. A
/// pathway that fired long ago is no longer eligible, so an outcome now cannot
/// wrongly credit it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trace {
    value: f64,
    decay: f64,
}

impl Trace {
    /// `decay` in `[0, 1)`. Larger remembers longer; 0.9 gives a window of
    /// roughly ten steps.
    pub fn new(decay: f64) -> Self {
        Self { value: 0.0, decay: decay.clamp(0.0, 0.999_999) }
    }

    /// Mark this pathway active now.
    pub fn mark(&mut self, amount: f64) {
        self.value = self.value * self.decay + amount;
    }

    /// Advance time without activity.
    pub fn step(&mut self) {
        self.value *= self.decay;
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    /// The three-factor update: `tonus × trace × surprise`.
    ///
    /// Returns the weight change, so the caller applies it. Nothing here
    /// mutates a model, because which parameters exist is the language's
    /// business rather than this module's.
    pub fn update(&self, tonus: f64, surprise: f64) -> f64 {
        -tonus * self.value * surprise
    }
}

/// Which way a two-point comparison says to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// The sampled side was better.
    Toward,
    /// It was worse.
    Away,
    /// No detectable difference.
    Hold,
}

/// Gradient estimate by simultaneous bilateral comparison — tropotaxis, and
/// SPSA.
///
/// Perturbs **every** parameter at once by `±step`, evaluates twice, and
/// attributes the difference back to each. Two evaluations, whatever the
/// dimension, which is the property that makes it usable where a backward pass
/// is not available.
///
/// `signs` must be ±1 per parameter and must vary between calls, or the
/// estimate collapses onto one direction forever. Draw them from
/// [`crate::seed`] under the `blockle` feature, or any deterministic stream —
/// reproducibility matters more here than true randomness.
pub fn tropotaxis<F>(
    objective: &mut F,
    theta: &[f64],
    signs: &[f64],
    step: f64,
) -> Vec<f64>
where
    F: FnMut(&[f64]) -> f64,
{
    assert_eq!(theta.len(), signs.len(), "one sign per parameter");
    assert!(step > 0.0, "step must be positive");

    let plus: Vec<f64> =
        theta.iter().zip(signs).map(|(t, s)| t + step * s).collect();
    let minus: Vec<f64> =
        theta.iter().zip(signs).map(|(t, s)| t - step * s).collect();

    // The two samples. Everything else is attribution.
    let f_plus = objective(&plus);
    let f_minus = objective(&minus);
    let diff = f_plus - f_minus;

    signs.iter().map(|s| diff / (2.0 * step * s)).collect()
}

/// Turn-rate modulation by temporal difference — klinokinesis.
///
/// The animal does not know which way the gradient points; it knows whether
/// things are improving as it goes, and turns more when they are not. Keeps
/// one scalar of history, so it costs nothing, and it is the right primitive
/// when only one sample per step is affordable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Klinokinesis {
    last: Option<f64>,
    /// Step scale while improving.
    pub calm: f64,
    /// Step scale while worsening — larger, so a worsening course is
    /// abandoned faster than a good one is refined.
    pub agitated: f64,
}

impl Klinokinesis {
    pub fn new(calm: f64, agitated: f64) -> Self {
        Self { last: None, calm, agitated }
    }

    /// Observe the objective now; get the step scale to use next, and whether
    /// the last move helped.
    pub fn observe(&mut self, objective: f64) -> (f64, Turn) {
        let turn = match self.last {
            None => Turn::Hold,
            Some(prev) if objective < prev - 1e-12 => Turn::Toward,
            Some(prev) if objective > prev + 1e-12 => Turn::Away,
            Some(_) => Turn::Hold,
        };
        self.last = Some(objective);
        let scale = match turn {
            Turn::Toward => self.calm,
            Turn::Away => self.agitated,
            Turn::Hold => self.agitated,
        };
        (scale, turn)
    }
}
