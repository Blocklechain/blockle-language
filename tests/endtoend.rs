#![cfg(feature = "blockle")]
//! RADULA source → Blockle VM bytecode → executed on the real VM.
//!
//! The point of this file is that nothing here is simulated. `blockle-vm` is
//! the published crate the chain itself runs, so a passing test means the
//! emitted bytecode is genuinely valid and the cost model genuinely matches
//! what consensus would charge.

use blockle_radula::compile;
use blockle_vm::{execute, Context, Host, Outcome, VmError};

struct TestHost {
    balance: u64,
    logs: Vec<Vec<u8>>,
}

impl Host for TestHost {
    fn storage_get(&self, _k: &[u8; 32]) -> Option<Vec<u8>> {
        None
    }
    fn storage_set(&mut self, _k: [u8; 32], _v: Vec<u8>) {}
    fn send(&mut self, _to: [u8; 32], _amt: u64) -> Result<(), VmError> {
        Err(VmError::SendFailed)
    }
    fn balance(&self) -> u64 {
        self.balance
    }
    fn log(&mut self, d: &[u8]) {
        self.logs.push(d.to_vec());
    }
}

/// Compile, run, and return (returned u64, gas actually charged).
fn run(src: &str, height: u64, balance: u64) -> (Option<u64>, u64, u64) {
    let c = compile(src).expect("must compile");
    let ctx = Context { caller: [1u8; 32], contract: [2u8; 32], value: 7, height };
    let mut host = TestHost { balance, logs: vec![] };
    let r = execute(&c.code, &[], &ctx, &mut host, 10_000_000).expect("must not trap");
    let v = match &r.outcome {
        Outcome::Return(d) | Outcome::Revert(d) if d.len() == 8 => {
            Some(u64::from_le_bytes(d[..8].try_into().unwrap()))
        }
        _ => None,
    };
    (v, r.gas_used, c.worst_case_mucus)
}

#[test]
fn straight_line_runs_and_the_cost_model_is_exact() {
    // (height + 10) * 3  with height = 5  ->  45
    let src = "
radula 1
mucus max=1000

sense height
accrete 10
scale 3
furl as=answer
emerge answer
";
    let (v, used, predicted) = run(src, 5, 0);
    assert_eq!(v, Some(45));
    // No branches, so the worst case is the only case: this must be exact, not
    // merely an upper bound. An inexact match here means the cost model and the
    // emitter have diverged.
    assert_eq!(used, predicted, "cost model must be exact for straight-line code");
}

#[test]
fn chiral_takes_the_right_arm_and_never_exceeds_the_estimate() {
    let src = "
radula 1
mucus max=1000

sense height
weigh gt 100
chiral
dextral
    sense height
    scale 2
    furl as=big
    emerge big
sinistral
    sense height
    accrete 1000
    furl as=small
    emerge small
seal
stop
";
    let (hi, used_hi, pred) = run(src, 500, 0);
    assert_eq!(hi, Some(1000), "dextral arm: 500 * 2");
    assert!(used_hi <= pred, "{used_hi} must not exceed predicted {pred}");

    let (lo, used_lo, _) = run(src, 5, 0);
    assert_eq!(lo, Some(1005), "sinistral arm: 5 + 1000");
    assert!(used_lo <= pred, "{used_lo} must not exceed predicted {pred}");
}

#[test]
fn unrolled_coil_doubles_and_stays_exact() {
    // 3 doublings of 7 -> 56
    let src = "
radula 1
sense value
coil whorls=3
    scale 2
seal
furl as=out
emerge out
";
    let (v, used, pred) = run(src, 1, 0);
    assert_eq!(v, Some(56));
    assert_eq!(used, pred, "an unrolled coil has no branch, so the cost is exact");
}

#[test]
fn counted_loop_runs_the_right_number_of_turns() {
    // 20 whorls is past UNROLL_MAX, so this exercises the emitted loop.
    // 1 + 20 * 3 = 61
    let src = "
radula 1
sense height
coil whorls=20
    accrete 3
seal
furl as=out
emerge out
";
    let (v, used, pred) = run(src, 1, 0);
    assert_eq!(v, Some(61), "the loop must run exactly 20 times");
    assert!(used <= pred, "actual {used} must not exceed predicted {pred}");
    // The bound should be useful, not merely sound.
    assert!(pred < used * 2, "predicted {pred} is too loose against actual {used}");
}

#[test]
fn the_counted_loop_is_smaller_than_unrolling_would_be() {
    let loopy = compile("radula 1\nsense height\ncoil whorls=400\n accrete 1\nseal\nstop\n").unwrap();
    let unrolled = compile("radula 1\nsense height\ncoil whorls=8\n accrete 1\nseal\nstop\n").unwrap();
    assert!(
        loopy.code.len() < unrolled.code.len() * 8,
        "400 turns of a counted loop must not cost 400 turns of code"
    );
}

#[test]
fn balance_needs_the_read_tropism() {
    let bad = "radula 1\nsense balance\nfurl as=b\nemerge b\n";
    assert!(compile(bad).is_err(), "reading host state without a tropism must fail");

    let good = "radula 1\ntropism chain.read\nsense balance\nfurl as=b\nemerge b\n";
    let c = compile(good).expect("declared tropism must compile");
    let ctx = Context { caller: [0u8; 32], contract: [0u8; 32], value: 0, height: 1 };
    let mut host = TestHost { balance: 4242, logs: vec![] };
    let r = execute(&c.code, &[], &ctx, &mut host, 100_000).unwrap();
    assert!(matches!(&r.outcome, Outcome::Return(d) if d == &4242u64.to_le_bytes()));
}

#[test]
fn retract_reverts_with_data() {
    let src = "radula 1\nsense height\nfurl as=why\nretract why\n";
    let c = compile(src).unwrap();
    let ctx = Context { caller: [0u8; 32], contract: [0u8; 32], value: 0, height: 99 };
    let mut host = TestHost { balance: 0, logs: vec![] };
    let r = execute(&c.code, &[], &ctx, &mut host, 100_000).unwrap();
    assert!(matches!(&r.outcome, Outcome::Revert(d) if d == &99u64.to_le_bytes()));
}

#[test]
fn emerge_without_a_name_returns_the_aperture() {
    let src = "radula 1\nsense height\naccrete 1\nemerge\n";
    let (v, _, _) = run(src, 41, 0);
    assert_eq!(v, Some(42));
}

/// Every emitted jump must land on a JUMPDEST or the VM traps with BadJump.
/// This is the property the two-pass patching exists to guarantee.
#[test]
fn every_branch_target_is_a_valid_jumpdest() {
    for whorls in [1u32, 8, 9, 40] {
        let src = format!(
            "radula 1\nsense height\nweigh gt 2\nchiral\ndextral\n sense height\n coil whorls={whorls}\n  accrete 1\n seal\n furl as=a\n emerge a\nsinistral\n sense height\n furl as=b\n emerge b\nseal\nstop\n"
        );
        let c = compile(&src).unwrap_or_else(|e| panic!("whorls={whorls}: {e}"));
        let ctx = Context { caller: [0u8; 32], contract: [0u8; 32], value: 0, height: 10 };
        let mut host = TestHost { balance: 0, logs: vec![] };
        let r = execute(&c.code, &[], &ctx, &mut host, 10_000_000);
        assert!(r.is_ok(), "whorls={whorls} trapped: {:?}", r.err());
        assert!(r.unwrap().gas_used <= c.worst_case_mucus);
    }
}

/// The whole thesis in one test: a Bayesian update executed on the real VM,
/// agreeing exactly with the host-side fixed-point implementation.
///
/// Prior of one in ten, then a likelihood ratio of 10, then one of 3, then a
/// single contrary bit. Every step is an integer add on chain.
#[test]
fn a_bayesian_update_runs_on_chain_and_matches_the_host() {
    use blockle_radula::infer::{bits_from_ratio, prob_from_bits, update, ONE};

    let src = std::fs::read_to_string("examples/rad/forecast.rad").expect("example must exist");
    let c = compile(&src).expect("must compile");

    let prior = bits_from_ratio(1, 10);
    let want = update(update(update(prior, 14_267_572_527), 6_807_362_106), -ONE);

    // The prior is signed; the VM carries it as the u64 bit pattern.
    let ctx = Context {
        caller: [0u8; 32],
        contract: [0u8; 32],
        value: prior as u64,
        height: 1,
    };
    let mut host = TestHost { balance: 0, logs: vec![] };
    let r = execute(&c.code, &[], &ctx, &mut host, 100_000).expect("must not trap");

    let got = match &r.outcome {
        Outcome::Return(d) => i64::from_le_bytes(d[..8].try_into().unwrap()),
        other => panic!("expected a return, got {other:?}"),
    };

    assert_eq!(got, want, "on-chain posterior must equal the host computation");

    // And it is the right answer: odds (1/9) x 10 x 3 / 2 = 30/18 -> p = 5/8.
    let p = prob_from_bits(got) as f64 / ONE as f64;
    assert!((p - 0.625).abs() < 1e-7, "posterior should be 0.625, got {p}");

    // Four updates, and the whole program is this cheap.
    assert!(c.worst_case_mucus < 60, "cost was {}", c.worst_case_mucus);
    println!("posterior p = {p:.6} for {} mucus", c.worst_case_mucus);
}
