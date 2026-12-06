//! A colony of snails: pooled belief, estimated redundancy, separate shells.

use blockle_radula::colony::*;
use blockle_radula::score::{LogScore, ScoringRule};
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

fn colony_of(n: usize) -> Colony {
    let mut c = Colony::new(0.0);
    for i in 0..n {
        c.admit(Snail::new(&format!("snail-{i}")));
    }
    c
}

/// Three members, three independent cues. The world is driven by their sum, so
/// each member is individually weak and the three together know everything.
///
/// Because each member reports `sigmoid(cue)`, its evidence contribution is
/// exactly its cue — so adding the contributions recovers the truth exactly,
/// and averaging them is wrong by a factor of three. That makes this a clean
/// test rather than an approximate one.
fn independent_cues(n_obs: usize, seed: u64) -> (Vec<Vec<f64>>, Vec<bool>) {
    let mut rng = Rng(seed);
    let mut readings = Vec::new();
    let mut outcomes = Vec::new();
    for _ in 0..n_obs {
        let cues = [rng.sym(1.0), rng.sym(1.0), rng.sym(1.0)];
        let s: f64 = cues.iter().sum();
        readings.push(cues.iter().map(|c| sigmoid(*c)).collect::<Vec<f64>>());
        outcomes.push(rng.unit() < sigmoid(s));
    }
    (readings, outcomes)
}

/// The same cue, seen by everyone. Counting it three times is how a colony
/// talks itself into confidence it has not earned.
fn one_shared_cue(n_obs: usize, seed: u64) -> (Vec<Vec<f64>>, Vec<bool>) {
    let mut rng = Rng(seed);
    let mut readings = Vec::new();
    let mut outcomes = Vec::new();
    for _ in 0..n_obs {
        let c = rng.sym(1.5);
        readings.push(vec![sigmoid(c); 3]);
        outcomes.push(rng.unit() < sigmoid(c));
    }
    (readings, outcomes)
}

#[test]
fn redundancy_is_estimated_from_the_members_own_disagreement() {
    let (independent, _) = independent_cues(2000, 1);
    let mut c = colony_of(3);
    c.estimate_redundancy(&independent);
    assert!(c.redundancy < 0.1, "independent cues: rho = {}", c.redundancy);
    assert!(
        (c.effective_members() - 3.0).abs() < 0.3,
        "so all three count: N_eff = {}",
        c.effective_members()
    );

    let (shared, _) = one_shared_cue(2000, 2);
    let mut d = colony_of(3);
    d.estimate_redundancy(&shared);
    assert!(d.redundancy > 0.95, "one shared cue: rho = {}", d.redundancy);
    assert!(
        (d.effective_members() - 1.0).abs() < 0.2,
        "so it counts once: N_eff = {}",
        d.effective_members()
    );
}

/// **The headline.** Averaging probabilities is underconfident, and the
/// extremised log-odds pool fixes it — measured, not asserted.
#[test]
fn averaging_probabilities_is_underconfident_and_pooling_is_not() {
    let (readings, outcomes) = independent_cues(4000, 7);
    let mut c = colony_of(3);
    c.estimate_redundancy(&readings);

    let pooled: Vec<(f64, bool)> = readings
        .iter()
        .zip(&outcomes)
        .map(|(r, y)| (c.probability(r), *y))
        .collect();
    let naive: Vec<(f64, bool)> = readings
        .iter()
        .zip(&outcomes)
        .map(|(r, y)| (c.naive_mean_probability(r), *y))
        .collect();

    let score = |v: &[(f64, bool)]| {
        v.iter().map(|&(p, y)| LogScore.loss(p, y)).sum::<f64>() / v.len() as f64
    };
    let (s_pool, s_naive) = (score(&pooled), score(&naive));
    println!("pooled {s_pool:.4}  vs naive average {s_naive:.4}");
    assert!(s_pool < s_naive, "pooling must beat averaging: {s_pool} vs {s_naive}");

    // And the diagnosis is specifically underconfidence: the naive average is
    // calibrated-looking only because the shell can repair it, and its
    // miscalibration is large before that.
    let shell_n = Shell::fit(&naive).unwrap();
    let d_naive = decompose(&LogScore, &naive, &shell_n);
    let shell_p = Shell::fit(&pooled).unwrap();
    let d_pool = decompose(&LogScore, &pooled, &shell_p);
    println!(
        "naive  MCB {:.4} DSC {:.4}   pooled MCB {:.4} DSC {:.4}",
        d_naive.miscalibration, d_naive.discrimination,
        d_pool.miscalibration, d_pool.discrimination
    );
    assert!(
        d_naive.miscalibration > d_pool.miscalibration,
        "the averaged forecast is the miscalibrated one"
    );

    // The naive average is systematically too timid: when the truth is
    // extreme, it is not.
    let timid = readings
        .iter()
        .filter(|r| {
            let z: f64 = r.iter().map(|p| (p / (1.0 - p)).ln()).sum();
            z > 2.0
        })
        .map(|r| c.naive_mean_probability(r))
        .collect::<Vec<f64>>();
    let mean_timid = timid.iter().sum::<f64>() / timid.len() as f64;
    assert!(
        mean_timid < 0.85,
        "with 2+ nats of evidence the average still says only {mean_timid:.3}"
    );
}

/// The same code must be right in both regimes, because `ρ` is estimated
/// rather than assumed. Redundant members must not compound.
#[test]
fn redundant_members_do_not_compound_their_shared_evidence() {
    let (readings, outcomes) = one_shared_cue(3000, 11);
    let mut c = colony_of(3);
    c.estimate_redundancy(&readings);

    // Each member states the same thing; the colony must state it once.
    for r in readings.iter().take(50) {
        let member = (r[0] / (1.0 - r[0])).ln();
        let pooled = c.belief(r);
        assert!(
            (pooled - member).abs() < 0.25 * member.abs().max(0.3),
            "pooled {pooled:.3} should be near one member's {member:.3}"
        );
    }

    // And had redundancy been ignored, it would have been three times as
    // confident and much worse scored.
    let mut naive = colony_of(3);
    naive.redundancy = 0.0;
    let score = |c: &Colony| {
        readings
            .iter()
            .zip(&outcomes)
            .map(|(r, y)| LogScore.loss(c.probability(r), *y))
            .sum::<f64>()
            / readings.len() as f64
    };
    let (good, bad) = (score(&c), score(&naive));
    println!("redundancy respected {good:.4}  ignored {bad:.4}");
    assert!(good < bad, "ignoring redundancy must cost: {good} vs {bad}");
}

/// **The structural claim.** Each snail keeps its own shell. Pooling the
/// records averages the members' opposing biases and corrects neither.
#[test]
fn separate_shells_beat_one_pooled_shell() {
    let mut rng = Rng(23);
    // Two members: one far too extreme, one far too timid, both informative.
    let mut readings = Vec::new();
    let mut outcomes = Vec::new();
    for _ in 0..4000 {
        let s = rng.sym(2.0);
        readings.push(vec![sigmoid(3.0 * s), sigmoid(0.3 * s)]);
        outcomes.push(rng.unit() < sigmoid(s));
    }

    let score = |c: &Colony| {
        readings
            .iter()
            .zip(&outcomes)
            .map(|(r, y)| LogScore.loss(c.probability(r), *y))
            .sum::<f64>()
            / readings.len() as f64
    };

    // Each member recalibrated against its own record.
    let mut separate = colony_of(2);
    let own: Vec<Vec<(f64, bool)>> = (0..2)
        .map(|i| readings.iter().zip(&outcomes).map(|(r, y)| (r[i], *y)).collect())
        .collect();
    separate.members[0].recalibrate(&own[0]);
    separate.members[1].recalibrate(&own[1]);
    separate.estimate_redundancy(&readings);

    // One shell fitted on both records together, applied to both members.
    let mut pooled_records: Vec<(f64, bool)> = own[0].clone();
    pooled_records.extend_from_slice(&own[1]);
    let one_shell = Shell::fit(&pooled_records).unwrap();
    let mut shared = colony_of(2);
    shared.members[0].shell = Some(one_shell.clone());
    shared.members[1].shell = Some(one_shell);
    shared.estimate_redundancy(&readings);

    let (s_sep, s_shared) = (score(&separate), score(&shared));
    println!("separate shells {s_sep:.4}  pooled shell {s_shared:.4}");
    assert!(
        s_sep < s_shared,
        "separate shells must win: {s_sep} vs {s_shared}"
    );
}

#[test]
fn trust_is_learned_and_a_useless_member_is_discounted() {
    let mut rng = Rng(31);
    let mut readings = Vec::new();
    let mut outcomes = Vec::new();
    for _ in 0..6000 {
        let good = rng.sym(1.5);
        let noise = rng.sym(1.5); // tells you nothing
        readings.push(vec![sigmoid(good), sigmoid(noise)]);
        outcomes.push(rng.unit() < sigmoid(good));
    }

    let mut c = colony_of(2);
    c.estimate_redundancy(&readings);
    for _ in 0..2 {
        for (r, y) in readings.iter().zip(&outcomes) {
            c.learn_weights(r, *y, 0.02);
        }
    }

    println!(
        "weights: informative {:.3}, noise {:.3}",
        c.members[0].weight, c.members[1].weight
    );
    assert!(c.members[0].weight > 0.7, "the informative member keeps its trust");
    assert!(c.members[1].weight < 0.25, "the noisy one loses it");
}

#[test]
fn a_large_colony_scales() {
    let n = 200;
    let mut c = colony_of(n);
    c.redundancy = 0.5;
    let expected = n as f64 / (1.0 + (n as f64 - 1.0) * 0.5);
    assert!((c.effective_members() - expected).abs() < 1e-9);
    assert!(c.effective_members() < 2.1, "half-redundant 200 members count as ~2");

    let raw = vec![0.6f64; n];
    let p = c.probability(&raw);
    assert!(p.is_finite() && p > 0.5 && p < 1.0, "p = {p}");
}
