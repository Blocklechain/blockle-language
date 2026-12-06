#![cfg(feature = "blockle")]
//! What the compiler refuses, and why each refusal matters.
//!
//! For an agent-only language the error surface is the interface: a model
//! learns the language from what gets rejected far more than from prose. Each
//! case below is a mistake a generator actually makes.

use blockle_radula::{compile, CompileError, ParseError};

fn err(src: &str) -> CompileError {
    compile(src).expect_err("should have been rejected")
}

#[test]
fn a_dialect_is_never_guessed() {
    assert!(matches!(err("sense height\nemerge\n"), CompileError::Parse(ParseError::MissingHeader(..))));
    assert!(matches!(err("radula 2\nstop\n"), CompileError::Version(2)));
}

#[test]
fn arithmetic_without_an_aperture_is_refused() {
    // The classic generation slip: operate before producing anything.
    assert!(matches!(err("radula 1\naccrete 5\nstop\n"), CompileError::NoAperture(_)));
}

#[test]
fn names_are_single_assignment_and_shadowing_counts() {
    let e = err("radula 1\nsense height\nfurl as=x\nsense value\nfurl as=x\nstop\n");
    assert!(matches!(e, CompileError::DuplicateWhorl(ref n) if n == "x"));
}

#[test]
fn a_whorl_furled_in_one_arm_is_not_visible_outside_it() {
    // Without lexical scope this would compile and silently read zero whenever
    // the other arm ran — the exact class of bug the language exists to remove.
    let src = "
radula 1
sense height
weigh gt 1
chiral
dextral
    sense height
    furl as=inner
sinistral
    sense value
seal
unfurl inner
emerge
";
    assert!(matches!(err(src), CompileError::UnknownWhorl(ref n) if n == "inner"));
}

#[test]
fn arms_must_agree_about_the_aperture() {
    let src = "
radula 1
sense height
weigh gt 1
chiral
dextral
    sense height
sinistral
    stop
seal
emerge
";
    assert!(matches!(err(src), CompileError::ArmsDisagree));
}

#[test]
fn a_coil_body_must_preserve_the_aperture() {
    let src = "radula 1\nsense height\ncoil whorls=3\n stop\nseal\nemerge\n";
    assert!(matches!(err(src), CompileError::CoilNotPreserving));
}

#[test]
fn a_coil_that_would_never_run_is_an_error_not_a_no_op() {
    assert!(matches!(
        err("radula 1\nsense height\ncoil whorls=0\n accrete 1\nseal\nemerge\n"),
        CompileError::ZeroWhorls
    ));
}

#[test]
fn declared_budget_is_checked_against_the_computed_worst_case() {
    let src = "radula 1\nmucus max=5\nsense height\ncoil whorls=50\n scale 3\nseal\nemerge\n";
    match err(src) {
        CompileError::OverBudget { computed, declared } => {
            assert_eq!(declared, 5);
            assert!(computed > 5, "computed {computed} should exceed the declared 5");
        }
        other => panic!("expected OverBudget, got {other}"),
    }
}

#[test]
fn code_after_a_terminator_is_an_error() {
    assert!(matches!(
        err("radula 1\nsense height\nemerge\naccrete 1\n"),
        CompileError::Unreachable("emerge")
    ));
}

#[test]
fn blocks_must_be_sealed_and_seal_must_close_something() {
    assert!(matches!(
        err("radula 1\nsense height\ncoil whorls=2\n accrete 1\n"),
        CompileError::Parse(ParseError::UnsealedBlock(..))
    ));
    assert!(matches!(
        err("radula 1\nsense height\nseal\n"),
        CompileError::Parse(ParseError::StraySeal(..))
    ));
    assert!(matches!(
        err("radula 1\ndextral\nstop\n"),
        CompileError::Parse(ParseError::StrayArm(..))
    ));
}

#[test]
fn a_transposed_or_missing_named_operand_is_rejected() {
    // `whorls` is named, so getting it wrong is an error rather than a
    // silently different loop count.
    assert!(matches!(
        err("radula 1\nsense height\ncoil 3\n accrete 1\nseal\nstop\n"),
        CompileError::Parse(ParseError::MissingOperand(_, "coil", "whorls"))
    ));
    assert!(matches!(
        err("radula 1\nsense height\nfurl x\nstop\n"),
        CompileError::Parse(ParseError::MissingOperand(_, "furl", "as=<name>"))
    ));
}

#[test]
fn unknown_mnemonics_and_keywords_name_the_offender() {
    assert!(matches!(
        err("radula 1\nslither 3\nstop\n"),
        CompileError::Parse(ParseError::UnknownInstr(_, ref s)) if s == "slither"
    ));
    assert!(matches!(
        err("radula 1\nsense gravity\nstop\n"),
        CompileError::Parse(ParseError::UnknownKeyword(_, "source", ref s)) if s == "gravity"
    ));
}

#[test]
fn errors_carry_line_numbers() {
    // A model fixing its own output needs to be told where, not just what.
    let e = err("radula 1\n\n; a comment\nslither 3\n");
    let text = e.to_string();
    assert!(text.contains("line 4"), "error should name line 4, said: {text}");
}
