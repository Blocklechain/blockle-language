//! A million channels, learned exactly.
//!
//!     cargo run --example million --release
//!
//! Earlier I said millions of parameters were hopeless. That was true of the
//! *perturbation* route, where the sample requirement scales with dimension.
//! It is false of the exact route: the gradient of a proper score with respect
//! to a channel weight is `(p - y)·llr`, one multiply per channel, so learning
//! a million weights is linear and routine. This measures it.

use std::time::Instant;

use blockle_radula::taxis::{channel_gradient, surprise};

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
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

const N: usize = 1_000_000;

fn main() {
    let mut rng = Rng(1);
    let mut w = vec![0.0f64; N];
    let x: Vec<f64> = (0..N).map(|_| rng.sym(0.01)).collect();

    println!("{N} channels, f64 weights = {} MB, features = {} MB",
             N * 8 / 1_000_000, N * 8 / 1_000_000);
    println!();

    // --- dense: every channel speaks on every observation
    const DENSE_ROUNDS: usize = 200;
    let t = Instant::now();
    for i in 0..DENSE_ROUNDS {
        let z: f64 = w.iter().zip(&x).map(|(a, b)| a * b).sum();
        let p = sigmoid(z);
        let y = i % 3 == 0;
        let s = surprise(p, y);
        for (wi, xi) in w.iter_mut().zip(&x) {
            *wi -= 1e-4 * s * xi;
        }
    }
    let dense_us = t.elapsed().as_secs_f64() * 1e6 / DENSE_ROUNDS as f64;
    println!("dense  forward + exact-gradient update: {dense_us:.0} us/observation");
    println!("       {:.0} observations/second, {:.1} M channel-updates/s",
             1e6 / dense_us, N as f64 / dense_us);

    // --- sparse: the realistic case. Most channels are silent, so cost is
    // O(active), not O(total) — a million channels with a thousand active is
    // a thousand multiplies.
    const ACTIVE: usize = 1_000;
    let idx: Vec<usize> = (0..ACTIVE).map(|_| (rng.unit() * N as f64) as usize % N).collect();
    let val: Vec<f64> = (0..ACTIVE).map(|_| rng.sym(0.5)).collect();

    const SPARSE_ROUNDS: usize = 200_000;
    let t = Instant::now();
    for i in 0..SPARSE_ROUNDS {
        let mut z = 0.0f64;
        for (&j, &v) in idx.iter().zip(&val) {
            z += w[j] * v;
        }
        let p = sigmoid(z);
        let y = i % 3 == 0;
        for (&j, &v) in idx.iter().zip(&val) {
            w[j] -= 1e-4 * channel_gradient(p, y, v);
        }
    }
    let sparse_ns = t.elapsed().as_secs_f64() * 1e9 / SPARSE_ROUNDS as f64;
    println!();
    println!("sparse ({ACTIVE} of {N} channels active): {sparse_ns:.0} ns/observation");
    println!("       {:.0} observations/second", 1e9 / sparse_ns);
    println!();
    println!("A million learned channels is linear, not hopeless. What is");
    println!("hopeless is a million channels learned by PERTURBATION, where the");
    println!("sample requirement — not the per-step cost — scales with dimension.");
}
