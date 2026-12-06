//! Borrowed faculties of any size, with a thin learned layer on top.

use blockle_radula::ingest::*;
use blockle_radula::score::LogScore;
use blockle_radula::shell::{decompose, Shell};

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

/// Five hundred million parameters, of which a handful are learned. That ratio
/// is the architecture, and it is the answer to "can it have 500M parameters":
/// yes, frozen, where the gastropod keeps them.
#[test]
fn a_five_hundred_million_parameter_agent_learns_a_handful_of_numbers() {
    let mut sac = Cnidosac::new(0.0);
    sac.ingest(Faculty::ingest("vision-500m", 500_000_000, 10_000));
    sac.ingest(Faculty::ingest("text-110m", 110_000_000, 10_000));

    assert_eq!(sac.frozen_parameters(), 610_000_000);
    assert_eq!(sac.learned_parameters(), 2, "one gain per faculty, nothing else yet");

    // Even after recalibration the learned count stays in the dozens: a shell
    // is a step function with one rate per whorl.
    let mut rng = Rng(5);
    let history: Vec<(f64, bool)> = (0..2000)
        .map(|_| {
            let s = rng.sym(2.0);
            (sigmoid(s), rng.unit() < sigmoid(s))
        })
        .collect();
    sac.faculties[0].recalibrate(&history);
    sac.faculties[1].recalibrate(&history);

    let learned = sac.learned_parameters();
    assert!(learned < 200, "learned parameters should stay tiny, got {learned}");
    let ratio = sac.frozen_parameters() / learned.max(1);
    assert!(ratio > 1_000_000, "frozen:learned ratio was {ratio}");
    println!("frozen {} : learned {} ({}x)", sac.frozen_parameters(), learned, ratio);
}

/// The realistic case: a big model that is strong but overconfident, beside a
/// small one that is weak but honest. Recalibrate each, learn a gain on each,
/// and the pair beats what either says raw.
#[test]
fn a_miscalibrated_big_model_is_repaired_and_then_weighted() {
    let mut rng = Rng(42);

    // A latent the world is actually driven by.
    let samples: Vec<(f64, f64, bool)> = (0..4000)
        .map(|_| {
            let s = rng.sym(2.0);
            // The big model: strong, and far too extreme — logit 3x what it should be.
            let big = sigmoid(3.0 * (s + rng.sym(0.3)));
            // The small model: weak, and honestly scaled.
            let small = sigmoid(0.5 * (s + rng.sym(0.3)));
            let y = rng.unit() < sigmoid(s);
            (big, small, y)
        })
        .collect();

    let mut sac = Cnidosac::new(0.0);
    sac.ingest(Faculty::ingest("big-500m", 500_000_000, 1_000_000));
    sac.ingest(Faculty::ingest("small-7m", 7_000_000, 1_000_000));

    let forecasts = |sac: &Cnidosac, d: &[(f64, f64, bool)]| -> Vec<(f64, bool)> {
        d.iter().map(|(a, b, y)| (sac.probability(&[*a, *b]), *y)).collect()
    };

    let before = forecasts(&sac, &samples);
    let shell0 = Shell::fit(&before).unwrap();
    let d0 = decompose(&LogScore, &before, &shell0);

    // Recalibrate each borrowed faculty against its own history, which is what
    // a drifting pretrained model needs and never ships with.
    let hist_big: Vec<(f64, bool)> = samples.iter().map(|(a, _, y)| (*a, *y)).collect();
    let hist_small: Vec<(f64, bool)> = samples.iter().map(|(_, b, y)| (*b, *y)).collect();
    sac.faculties[0].recalibrate(&hist_big);
    sac.faculties[1].recalibrate(&hist_small);

    // Then learn the gains. Two numbers.
    for _ in 0..3 {
        for (a, b, y) in &samples {
            sac.learn(&[*a, *b], *y, 0.02);
        }
    }

    let after = forecasts(&sac, &samples);
    let shell1 = Shell::fit(&after).unwrap();
    let d1 = decompose(&LogScore, &after, &shell1);

    println!(
        "before: score {:.4} MCB {:.4} DSC {:.4}",
        d0.score, d0.miscalibration, d0.discrimination
    );
    println!(
        "after:  score {:.4} MCB {:.4} DSC {:.4}  gains [{:.3}, {:.3}]",
        d1.score, d1.miscalibration, d1.discrimination,
        sac.faculties[0].gain, sac.faculties[1].gain
    );

    assert!(d1.miscalibration < d0.miscalibration, "miscalibration must fall");
    assert!(d1.score < d0.score, "the score must improve");
    assert!(d1.discrimination > 0.1, "and it must still discriminate: {}", d1.discrimination);
    assert!(d1.miscalibration < 0.02, "and end close to calibrated: {}", d1.miscalibration);
}

/// Kleptoplasty's contract: a borrowed organelle is not replicated. It
/// degrades, and must be re-acquired.
#[test]
fn an_expired_lease_stops_contributing_until_renewed() {
    let mut sac = Cnidosac::new(0.0);
    sac.ingest(Faculty::ingest("leased-500m", 500_000_000, 3));

    let raw = [0.9f64];
    let live = sac.belief(&raw);
    assert!(live > 0.0, "a live faculty speaks: {live}");

    // Three observations exhaust the lease.
    for _ in 0..3 {
        sac.learn(&raw, true, 0.0);
    }
    assert!(sac.faculties[0].lease.expired());
    assert_eq!(sac.belief(&raw), 0.0, "a degraded faculty contributes nothing");
    assert_eq!(sac.probability(&raw), 0.5, "so belief falls back to the prior");

    sac.renew_all();
    assert!(!sac.faculties[0].lease.expired());
    assert!((sac.belief(&raw) - live).abs() < 1e-12, "renewal restores it exactly");
}

#[test]
fn learning_never_touches_the_frozen_parameters() {
    let mut sac = Cnidosac::new(0.0);
    sac.ingest(Faculty::ingest("frozen", 500_000_000, 1_000_000));
    let before = sac.frozen_parameters();

    let mut rng = Rng(9);
    for _ in 0..500 {
        let raw = [rng.unit()];
        sac.learn(&raw, rng.unit() < 0.5, 0.05);
    }

    assert_eq!(sac.frozen_parameters(), before, "frozen means frozen");
    assert_eq!(sac.learned_parameters(), 1, "still one gain");
}
