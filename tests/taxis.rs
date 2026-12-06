//! Gradients by sampling, and whether the thing actually learns.
//!
//! The last two tests are the ones that matter. Everything before them checks
//! machinery; those two check the claim.

use blockle_radula::score::{LogScore, ScoringRule};
use blockle_radula::shell::{decompose, Shell};
use blockle_radula::taxis::*;

/// Deterministic stream — no test here depends on a sample.
struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Uniform in [-a, a].
    fn sym(&mut self, a: f64) -> f64 {
        (self.unit() * 2.0 - 1.0) * a
    }
    fn sign(&mut self) -> f64 {
        if self.next_u64() & 1 == 0 { -1.0 } else { 1.0 }
    }
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

#[test]
fn the_gradient_really_is_the_surprise() {
    // Check `p - y` against a numeric derivative of the log score.
    for &z in &[-4.0f64, -1.0, -0.2, 0.0, 0.3, 1.5, 5.0] {
        for &y in &[true, false] {
            let h = 1e-6;
            let up = LogScore.loss(sigmoid(z + h), y);
            let down = LogScore.loss(sigmoid(z - h), y);
            let numeric = (up - down) / (2.0 * h);
            let exact = surprise(sigmoid(z), y);
            assert!(
                (numeric - exact).abs() < 1e-5,
                "z={z} y={y}: numeric {numeric} vs p-y {exact}"
            );
        }
    }
}

#[test]
fn the_channel_gradient_matches_a_numeric_derivative() {
    let llrs = [1.3f64, -0.7, 2.1];
    let w = [0.8f64, 1.4, -0.3];
    let z = |w: &[f64]| w.iter().zip(&llrs).map(|(a, b)| a * b).sum::<f64>();

    for i in 0..3 {
        for &y in &[true, false] {
            let h = 1e-6;
            let mut up = w;
            up[i] += h;
            let mut down = w;
            down[i] -= h;
            let numeric =
                (LogScore.loss(sigmoid(z(&up)), y) - LogScore.loss(sigmoid(z(&down)), y)) / (2.0 * h);
            let exact = channel_gradient(sigmoid(z(&w)), y, llrs[i]);
            assert!((numeric - exact).abs() < 1e-5, "channel {i}: {numeric} vs {exact}");
        }
    }
}

/// The property that makes tropotaxis usable: the cost does not grow with the
/// number of parameters. Two samples, always — two rhinophores.
#[test]
fn tropotaxis_costs_two_evaluations_at_any_dimension() {
    for dim in [1usize, 10, 100, 1000] {
        let mut calls = 0;
        let mut objective = |theta: &[f64]| {
            calls += 1;
            theta.iter().map(|x| x * x).sum::<f64>()
        };
        let theta = vec![0.5f64; dim];
        let mut rng = Rng(dim as u64 + 1);
        let signs: Vec<f64> = (0..dim).map(|_| rng.sign()).collect();

        let g = tropotaxis(&mut objective, &theta, &signs, 0.01);
        assert_eq!(calls, 2, "dim {dim} should cost two evaluations");
        assert_eq!(g.len(), dim);
    }
}

/// A noisy estimate is still a useful one if it points the right way on
/// average. Averaging a handful of perturbations should correlate strongly
/// with the true gradient.
#[test]
fn averaged_tropotaxis_points_the_same_way_as_the_true_gradient() {
    // f(θ) = Σ aᵢ θᵢ² , so ∂f/∂θᵢ = 2 aᵢ θᵢ
    let a = [1.0f64, 3.0, 0.5, 2.0, 0.25];
    let theta = [0.4f64, -0.2, 0.9, 0.1, -0.7];
    let truth: Vec<f64> = a.iter().zip(&theta).map(|(ai, t)| 2.0 * ai * t).collect();

    let mut rng = Rng(7);
    let mut acc = vec![0.0f64; a.len()];
    const ROUNDS: usize = 400;
    for _ in 0..ROUNDS {
        let signs: Vec<f64> = (0..a.len()).map(|_| rng.sign()).collect();
        let mut objective =
            |t: &[f64]| a.iter().zip(t).map(|(ai, x)| ai * x * x).sum::<f64>();
        let g = tropotaxis(&mut objective, &theta, &signs, 1e-3);
        for (s, v) in acc.iter_mut().zip(g) {
            *s += v / ROUNDS as f64;
        }
    }

    // Cosine similarity with the true gradient.
    let dot: f64 = acc.iter().zip(&truth).map(|(x, y)| x * y).sum();
    let na = acc.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nt = truth.iter().map(|x| x * x).sum::<f64>().sqrt();
    let cos = dot / (na * nt);
    assert!(cos > 0.95, "cosine similarity was {cos}");
}

#[test]
fn a_trace_decays_and_gives_conditioning_its_window() {
    let mut t = Trace::new(0.9);
    t.mark(1.0);
    assert_eq!(t.value(), 1.0);
    for _ in 0..10 {
        t.step();
    }
    // After ten steps at 0.9 the pathway is barely eligible.
    assert!(t.value() < 0.35, "decayed to {}", t.value());
    assert!(t.value() > 0.3);

    // A pathway never marked can never be credited, which is the whole point.
    let quiet = Trace::new(0.9);
    assert_eq!(quiet.update(1.0, 0.5), 0.0);
}

#[test]
fn the_three_factor_update_moves_the_right_way() {
    let mut t = Trace::new(0.9);
    t.mark(1.0);
    // Predicted too high (p > y): surprise positive, so the weight must fall.
    assert!(t.update(1.0, 0.4) < 0.0);
    // Predicted too low: the weight must rise.
    assert!(t.update(1.0, -0.4) > 0.0);
    // Zero tonus gates learning off entirely — the modulatory signal is
    // necessary, not merely helpful.
    assert_eq!(t.update(0.0, 0.4), 0.0);
}

#[test]
fn klinokinesis_grows_agitated_when_things_worsen() {
    let mut k = Klinokinesis::new(0.5, 2.0);
    assert_eq!(k.observe(10.0).1, Turn::Hold, "nothing to compare yet");
    let (scale, turn) = k.observe(8.0);
    assert_eq!(turn, Turn::Toward);
    assert_eq!(scale, 0.5, "improving, so refine");
    let (scale, turn) = k.observe(9.0);
    assert_eq!(turn, Turn::Away);
    assert_eq!(scale, 2.0, "worsening, so cast about");
}

/// **It learns.** With the exact gradient, a learner given three evidence
/// channels recovers the useful ones and learns to ignore the useless one.
///
/// That last part is the gastropod version of learning perception: the animal
/// does not learn to see, it learns which chemoreceptor channels matter.
#[test]
fn it_learns_which_channels_matter_and_ignores_the_useless_one() {
    // Truth: channel 0 matters a lot, channel 1 a little, channel 2 not at all.
    let truth = [2.0f64, 0.5, 0.0];
    let mut rng = Rng(42);

    let data: Vec<([f64; 3], bool)> = (0..4000)
        .map(|_| {
            let llr = [rng.sym(1.5), rng.sym(1.5), rng.sym(1.5)];
            let z: f64 = truth.iter().zip(&llr).map(|(w, x)| w * x).sum();
            let y = rng.unit() < sigmoid(z);
            (llr, y)
        })
        .collect();

    let mut w = [1.0f64, 1.0, 1.0];
    let loss = |w: &[f64; 3], d: &[([f64; 3], bool)]| -> f64 {
        d.iter()
            .map(|(llr, y)| {
                let z: f64 = w.iter().zip(llr).map(|(a, b)| a * b).sum();
                LogScore.loss(sigmoid(z), *y)
            })
            .sum::<f64>()
            / d.len() as f64
    };

    let before = loss(&w, &data);
    for (llr, y) in &data {
        let z: f64 = w.iter().zip(llr).map(|(a, b)| a * b).sum();
        let p = sigmoid(z);
        for i in 0..3 {
            w[i] -= 0.05 * channel_gradient(p, *y, llr[i]);
        }
    }
    let after = loss(&w, &data);

    assert!(after < before, "loss {before} -> {after}");
    assert!(w[0] > 1.4, "channel 0 matters, weight {}", w[0]);
    assert!(w[2].abs() < 0.3, "channel 2 is noise, weight {} should go to ~0", w[2]);
    assert!(w[0] > w[1] && w[1] > w[2].abs(), "ordering learned: {w:?}");

    // And the learned forecaster is calibrated and discriminating, which is
    // the test that matters — a lower loss alone could be either.
    let forecasts: Vec<(f64, bool)> = data
        .iter()
        .map(|(llr, y)| {
            let z: f64 = w.iter().zip(llr).map(|(a, b)| a * b).sum();
            (sigmoid(z), *y)
        })
        .collect();
    let shell = Shell::fit(&forecasts).unwrap();
    let d = decompose(&LogScore, &forecasts, &shell);
    assert!(d.miscalibration < 0.01, "calibrated: MCB {}", d.miscalibration);
    assert!(d.discrimination > 0.1, "and informative: DSC {}", d.discrimination);
}

/// **It learns without any gradient at all** — only two samples per step,
/// tropotaxis-style. Slower and noisier than the exact route, which is the
/// honest trade, but it works, and it is the route available when no
/// derivative exists.
#[test]
fn it_learns_from_sampling_alone() {
    let truth = [2.0f64, 0.5, 0.0];
    let mut rng = Rng(11);
    let data: Vec<([f64; 3], bool)> = (0..1500)
        .map(|_| {
            let llr = [rng.sym(1.5), rng.sym(1.5), rng.sym(1.5)];
            let z: f64 = truth.iter().zip(&llr).map(|(w, x)| w * x).sum();
            let y = rng.unit() < sigmoid(z);
            (llr, y)
        })
        .collect();

    let batch_loss = |w: &[f64], d: &[([f64; 3], bool)]| -> f64 {
        d.iter()
            .map(|(llr, y)| {
                let z: f64 = w.iter().zip(llr).map(|(a, b)| a * b).sum();
                LogScore.loss(sigmoid(z), *y)
            })
            .sum::<f64>()
            / d.len() as f64
    };

    let mut w = vec![1.0f64, 1.0, 1.0];
    let before = batch_loss(&w, &data);

    let mut kino = Klinokinesis::new(0.6, 1.6);
    let mut rate = 0.3f64;
    for round in 0..600 {
        let signs: Vec<f64> = (0..3).map(|_| rng.sign()).collect();
        let mut objective = |t: &[f64]| batch_loss(t, &data);
        let g = tropotaxis(&mut objective, &w, &signs, 0.02);
        for (wi, gi) in w.iter_mut().zip(&g) {
            *wi -= rate * gi;
        }
        // Klinokinesis sets the step from whether the last move helped.
        let (scale, _) = kino.observe(batch_loss(&w, &data));
        rate = (rate * scale).clamp(0.002, 0.3);
        if round == 599 {
            break;
        }
    }

    let after = batch_loss(&w, &data);
    assert!(after < before, "sampled learning: {before} -> {after}");
    assert!(w[0] > w[2].abs(), "it still found the useful channel: {w:?}");
}
