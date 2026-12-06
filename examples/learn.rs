//! A gastropod-grade learner, learning.
//!
//!     cargo run --example learn --release
//!
//! Three evidence channels. One matters a lot, one a little, one not at all.
//! The learner is told none of that.

use blockle_radula::score::{LogScore, ScoringRule};
use blockle_radula::shell::{decompose, Shell};
use blockle_radula::taxis::*;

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

fn loss(w: &[f64], d: &[([f64; 3], bool)]) -> f64 {
    d.iter()
        .map(|(llr, y)| {
            let z: f64 = w.iter().zip(llr).map(|(a, b)| a * b).sum();
            LogScore.loss(sigmoid(z), *y)
        })
        .sum::<f64>()
        / d.len() as f64
}

fn main() {
    const TRUTH: [f64; 3] = [2.0, 0.5, 0.0];
    let mut rng = Rng(42);
    let data: Vec<([f64; 3], bool)> = (0..4000)
        .map(|_| {
            let llr = [rng.sym(1.5), rng.sym(1.5), rng.sym(1.5)];
            let z: f64 = TRUTH.iter().zip(&llr).map(|(w, x)| w * x).sum();
            let y = rng.unit() < sigmoid(z);
            (llr, y)
        })
        .collect();

    println!("truth                w = {TRUTH:?}   (channel 2 is pure noise)");
    println!();

    // --- exact gradient: the surprise is the gradient
    let mut w = [1.0f64, 1.0, 1.0];
    println!("exact gradient (p - y), one pass, 4000 observations");
    println!("  start   loss {:.4}  w = [{:.2}, {:.2}, {:.2}]", loss(&w, &data), w[0], w[1], w[2]);
    for (llr, y) in &data {
        let z: f64 = w.iter().zip(llr).map(|(a, b)| a * b).sum();
        let p = sigmoid(z);
        for i in 0..3 {
            w[i] -= 0.05 * channel_gradient(p, *y, llr[i]);
        }
    }
    println!("  end     loss {:.4}  w = [{:.2}, {:.2}, {:.2}]", loss(&w, &data), w[0], w[1], w[2]);

    let forecasts: Vec<(f64, bool)> = data
        .iter()
        .map(|(llr, y)| {
            let z: f64 = w.iter().zip(llr).map(|(a, b)| a * b).sum();
            (sigmoid(z), *y)
        })
        .collect();
    let shell = Shell::fit(&forecasts).unwrap();
    let d = decompose(&LogScore, &forecasts, &shell);
    println!(
        "  calibration: MCB {:.4} (0 = calibrated)   DSC {:.4} (0 = worthless)",
        d.miscalibration, d.discrimination
    );
    println!();

    // --- sampling only: two evaluations per step, no derivative anywhere
    let mut v = vec![1.0f64, 1.0, 1.0];
    let mut kino = Klinokinesis::new(0.6, 1.6);
    let mut rate = 0.3f64;
    println!("tropotaxis only (2 samples/step, no derivative), 600 steps");
    println!("  start   loss {:.4}  w = [{:.2}, {:.2}, {:.2}]", loss(&v, &data), v[0], v[1], v[2]);
    for _ in 0..600 {
        let signs: Vec<f64> = (0..3).map(|_| rng.sign()).collect();
        let mut objective = |t: &[f64]| loss(t, &data);
        let g = tropotaxis(&mut objective, &v, &signs, 0.02);
        for (vi, gi) in v.iter_mut().zip(&g) {
            *vi -= rate * gi;
        }
        let (scale, _) = kino.observe(loss(&v, &data));
        rate = (rate * scale).clamp(0.002, 0.3);
    }
    println!("  end     loss {:.4}  w = [{:.2}, {:.2}, {:.2}]", loss(&v, &data), v[0], v[1], v[2]);
    println!();
    println!("It learns which channels matter. It does not learn to perceive —");
    println!("the channels are given. That is what a gastropod does too.");
}
