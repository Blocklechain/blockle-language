//! How a colony scales — and the ceiling redundancy puts on it.
//!
//!     cargo run --example colony --release

use blockle_radula::colony::*;

fn n_eff(n: f64, rho: f64) -> f64 {
    n / (1.0 + (n - 1.0) * rho)
}

fn main() {
    let counts = [1.0, 2.0, 5.0, 10.0, 50.0, 200.0, 1000.0, 100_000.0];
    let rhos = [0.0, 0.01, 0.1, 0.3, 0.5, 0.9];

    println!("Effective members — N_eff = N / (1 + (N-1)ρ)");
    println!();
    print!("{:>9}", "members");
    for r in rhos {
        print!("{:>10}", format!("ρ={r}"));
    }
    println!();
    println!("{}", "-".repeat(9 + 10 * rhos.len()));

    for n in counts {
        print!("{n:>9.0}");
        for r in rhos {
            print!("{:>10.1}", n_eff(n, r));
        }
        println!();
    }

    println!();
    println!("The ceiling: as N grows, N_eff -> 1/ρ. Redundancy caps a colony");
    println!("no matter how many members are added.");
    println!();
    for r in [0.5, 0.3, 0.1, 0.01, 0.001] {
        println!("  ρ = {:<6} ceiling {:>8.0} effective members", r, 1.0 / r);
    }
    println!();
    println!("So 200 members at ρ=0.5 are worth 2, and a hundred thousand are");
    println!("still worth 2. Scaling a colony is a question of diversity, not");
    println!("headcount: snails grazing the same patch report the same food.");

    // And the same thing, through the real type.
    let mut c = Colony::new(0.0);
    for i in 0..200 {
        c.admit(Snail::new(&format!("snail-{i}")));
    }
    c.redundancy = 0.5;
    println!();
    println!("checked against the implementation: {} members, ρ={}, N_eff={:.2}",
             c.len(), c.redundancy, c.effective_members());
}
