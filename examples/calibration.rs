//! Four forecasters, scored and decomposed.
//!
//!     cargo run --example calibration --release
//!
//! The point of the table is the second row. It is the best-calibrated
//! forecaster here and the only worthless one, and no single number
//! distinguishes it from the first.

use blockle_radula::score::Brier;
use blockle_radula::shell::{decompose, sharpness, Shell};

fn exact(stated: f64, truth: f64, n: usize) -> Vec<(f64, bool)> {
    let hits = (truth * n as f64).round() as usize;
    (0..n).map(|i| (stated, i < hits)).collect()
}

fn main() {
    // Honest: states 0.1..0.9, each comes true at the rate stated.
    let honest: Vec<(f64, bool)> =
        (1..10).flat_map(|b| exact(b as f64 / 10.0, b as f64 / 10.0, 200)).collect();

    // Lazy: the same outcomes, but always states the base rate.
    let base = honest.iter().filter(|(_, y)| *y).count() as f64 / honest.len() as f64;
    let lazy: Vec<(f64, bool)> = honest.iter().map(|&(_, y)| (base, y)).collect();

    // Squashed: perfectly informative, every probability halved.
    let squashed: Vec<(f64, bool)> =
        (1..10).flat_map(|b| exact(b as f64 / 20.0, b as f64 / 10.0, 200)).collect();

    // Overconfident: shouts 0.95 and 0.05, right 60% and 40% of the time.
    let mut overconfident = exact(0.95, 0.6, 500);
    overconfident.extend(exact(0.05, 0.4, 500));

    println!(
        "{:<16} {:>8} {:>8} {:>8} {:>8} {:>10}",
        "forecaster", "Brier", "MCB", "DSC", "UNC", "sharpness"
    );
    println!("{}", "-".repeat(62));

    for (name, data) in [
        ("honest", &honest),
        ("base rate", &lazy),
        ("squashed", &squashed),
        ("overconfident", &overconfident),
    ] {
        let shell = Shell::fit(data).expect("non-empty");
        let d = decompose(&Brier, data, &shell);
        println!(
            "{:<16} {:>8.4} {:>8.4} {:>8.4} {:>8.4} {:>10.4}",
            name, d.score, d.miscalibration, d.discrimination, d.uncertainty, sharpness(data)
        );
    }

    println!();
    println!("MCB  miscalibration — avoidable by recalibration alone. Lower is better.");
    println!("DSC  discrimination — advantage over always stating the base rate.");
    println!("     Zero means worthless, however well calibrated.");
    println!("UNC  uncertainty — the problem's own difficulty, not the forecaster's fault.");
    println!();
    println!("score = MCB - DSC + UNC, exactly.");
}
