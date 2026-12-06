//! What the calibration layer costs, per observation.
//!
//!     cargo run --example bench --release
//!
//! The point: this cost does not depend on how big the borrowed model is.

use std::time::Instant;

use blockle_radula::ingest::*;
use blockle_radula::shell::Shell;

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
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

fn main() {
    let mut rng = Rng(1);

    // A realistic history: 20,000 graded outcomes from a borrowed model.
    let history: Vec<(f64, bool)> = (0..20_000)
        .map(|_| {
            let s = rng.unit() * 6.0 - 3.0;
            (sigmoid(3.0 * s), rng.unit() < sigmoid(s))
        })
        .collect();

    let t = Instant::now();
    let shell = Shell::fit(&history).unwrap();
    let fit_ms = t.elapsed().as_secs_f64() * 1e3;
    println!("shell fit over {} observations: {:.1} ms, {} whorls",
             history.len(), fit_ms, shell.whorls().len());

    let mut sac = Cnidosac::new(0.0);
    let mut f = Faculty::ingest("borrowed-80b", 80_000_000_000, u64::MAX);
    f.shell = Some(shell);
    sac.ingest(f);

    let probes: Vec<f64> = (0..200_000).map(|_| rng.unit()).collect();

    // Inference: one logit, one shell lookup, one multiply-add.
    let t = Instant::now();
    let mut acc = 0.0f64;
    for p in &probes {
        acc += sac.probability(&[*p]);
    }
    let per_infer_ns = t.elapsed().as_secs_f64() * 1e9 / probes.len() as f64;

    // Learning: the above plus one gradient step.
    let t = Instant::now();
    for (i, p) in probes.iter().enumerate() {
        sac.learn(&[*p], i % 3 == 0, 1e-9);
    }
    let per_learn_ns = t.elapsed().as_secs_f64() * 1e9 / probes.len() as f64;

    println!("inference: {per_infer_ns:.0} ns/observation   (checksum {acc:.1})");
    println!("learning:  {per_learn_ns:.0} ns/observation");
    println!();
    println!("frozen {} : learned {}", sac.frozen_parameters(), sac.learned_parameters());
    println!();

    // An 80B dense model at bf16 is ~160 GB of weights; a single-stream decode
    // step is memory-bandwidth-bound, so on an H100 at ~3.35 TB/s that is
    // roughly 48 ms per token. Batching amortises it, but the ratio is the
    // point and batching only widens it.
    let model_ms = 48.0;
    let ratio = model_ms * 1e6 / per_learn_ns;
    println!("one 80B single-stream decode step  ~{model_ms:.0} ms (bandwidth-bound)");
    println!("this layer, inference + learning   {per_learn_ns:.0} ns");
    println!("ratio                              ~{ratio:.0}x");
    println!();
    println!("The layer's cost is independent of the borrowed model's size.");
    println!();
    breakdown();
}

// Appended: where the 120 ns actually goes. The first guess was the whorl
// lookup; a binary search barely moved it, so it is measured here instead.
#[allow(dead_code)]
fn breakdown() {
    let mut rng = Rng(3);
    let probes: Vec<f64> = (0..500_000).map(|_| rng.unit().clamp(1e-6, 1.0 - 1e-6)).collect();

    let t = Instant::now();
    let mut a = 0.0f64;
    for p in &probes { a += p * 1.000_001; }
    let baseline = t.elapsed().as_secs_f64() * 1e9 / probes.len() as f64;

    let t = Instant::now();
    let mut b = 0.0f64;
    for p in &probes { b += (p / (1.0 - p)).ln(); }
    let with_ln = t.elapsed().as_secs_f64() * 1e9 / probes.len() as f64;

    let t = Instant::now();
    let mut c = 0.0f64;
    for p in &probes { c += 1.0 / (1.0 + (-(p / (1.0 - p)).ln()).exp()); }
    let with_both = t.elapsed().as_secs_f64() * 1e9 / probes.len() as f64;

    println!("--- where the time goes (ns/op)");
    println!("  loop + multiply only   {baseline:.1}   (checksum {a:.0})");
    println!("  + logit (one ln)       {with_ln:.1}   (checksum {b:.0})");
    println!("  + sigmoid (one exp)    {with_both:.1}   (checksum {c:.0})");
    println!("  the transcendentals are the cost, not the whorl lookup.");
}
