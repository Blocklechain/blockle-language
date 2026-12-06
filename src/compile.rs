//! Check, cost and lower — one pass, on purpose.
//!
//! The static cost model and the code generator are the same walk over the
//! tree, so they cannot drift apart. A cost model maintained separately from
//! the emitter is a cost model that is eventually wrong, and a wrong cost model
//! is worse than none: an agent would trust it.
//!
//! What the checker enforces:
//!
//! * **One aperture, always.** Tracked as a single boolean. Both arms of a
//!   `chiral` must agree on whether they leave one, and a `coil` body must
//!   preserve it. There is no depth, so there is no depth to get wrong.
//! * **Single assignment.** A name is furled once. Shadowing is rejected too,
//!   because a shadowed name is a reassignment wearing a disguise.
//! * **Lexical scope.** A whorl furled inside a block is not visible outside
//!   it. Without this rule, reading a whorl that only the untaken arm furled
//!   would quietly read zero.
//! * **Declared cost.** `mucus max=` is checked against the computed worst
//!   case, and the build fails if the program can cost more than it claims.

use std::collections::HashMap;

use blockle_vm::op;
use thiserror::Error;

use crate::ast::*;
use crate::parse::{parse, ParseError};

/// Bodies at or below this many whorls are unrolled; above it a counted loop
/// is emitted. Unrolling makes the cost exact and the code linear in `whorls`;
/// the loop keeps the code small and costs a little more per turn.
pub const UNROLL_MAX: u32 = 8;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CompileError {
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error("unsupported radula version {0} — this compiler speaks version 1")]
    Version(u32),
    #[error("{0} needs an aperture, but none is live here")]
    NoAperture(&'static str),
    #[error("the arms of `chiral` disagree: one leaves an aperture and the other does not")]
    ArmsDisagree,
    #[error("a `coil` body must leave the aperture as it found it")]
    CoilNotPreserving,
    #[error("whorl {0:?} is already furled — names are single-assignment")]
    DuplicateWhorl(String),
    #[error("whorl {0:?} is not in scope")]
    UnknownWhorl(String),
    #[error("`sense balance` reads host state and needs `tropism chain.read`")]
    MissingTropism,
    #[error("unreachable instruction after {0}")]
    Unreachable(&'static str),
    #[error("worst case is {computed} mucus but the program declares max={declared}")]
    OverBudget { computed: u64, declared: u64 },
    #[error("`coil whorls=0` would never run its body")]
    ZeroWhorls,
}

/// A compiled program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// Blockle VM bytecode, ready to execute.
    pub code: Vec<u8>,
    /// Exact worst-case gas, computable because the language has no unbounded
    /// loop. This is the number an agent can check before signing.
    pub worst_case_mucus: u64,
    /// Whorl slots assigned.
    pub slots: usize,
}

struct Ctx {
    code: Vec<u8>,
    gas: u64,
    scopes: Vec<HashMap<String, usize>>,
    next_slot: usize,
    aperture: bool,
    read_tropism: bool,
}

impl Ctx {
    fn op(&mut self, b: u8, extra: u64) {
        self.code.push(b);
        self.gas += 2 + extra;
    }

    fn push64(&mut self, v: u64) {
        self.code.push(op::PUSH64);
        self.code.extend_from_slice(&v.to_le_bytes());
        self.gas += 2;
    }

    /// Emit a `PUSH64` whose immediate is patched once the target is known.
    fn push_hole(&mut self) -> usize {
        let at = self.code.len() + 1;
        self.push64(0);
        at
    }

    fn patch(&mut self, at: usize, dest: u64) {
        self.code[at..at + 8].copy_from_slice(&dest.to_le_bytes());
    }

    fn here(&self) -> u64 {
        self.code.len() as u64
    }

    fn slot_of(&self, name: &str) -> Option<usize> {
        self.scopes.iter().rev().find_map(|s| s.get(name)).copied()
    }

    fn declare(&mut self, name: &str) -> Result<usize, CompileError> {
        if self.slot_of(name).is_some() {
            return Err(CompileError::DuplicateWhorl(name.to_string()));
        }
        let slot = self.next_slot;
        self.next_slot += 1;
        self.scopes.last_mut().unwrap().insert(name.to_string(), slot);
        Ok(slot)
    }

    fn need_aperture(&self, what: &'static str) -> Result<(), CompileError> {
        if self.aperture {
            Ok(())
        } else {
            Err(CompileError::NoAperture(what))
        }
    }

    /// A value-producing instruction discards any live aperture first, which is
    /// what keeps the stack exactly one deep.
    fn displace_aperture(&mut self) {
        if self.aperture {
            self.op(op::POP, 0);
        }
        self.aperture = true;
    }

    /// Store the aperture into `slot`, keeping it live. MSTORE64 pops val then
    /// off, so the stack must read [off, val] with val on top.
    fn store_aperture(&mut self, slot: usize) {
        self.op(op::DUP, 0);
        self.code.push(0); // depth immediate
        self.push64((slot * 8) as u64);
        self.op(op::SWAP, 0);
        self.code.push(1); // depth immediate
        self.op(op::MSTORE64, 0);
    }

    fn load_slot(&mut self, slot: usize) {
        self.push64((slot * 8) as u64);
        self.op(op::MLOAD64, 0);
    }

    fn terminate(&mut self, name: &Option<String>, ret: u8) -> Result<(), CompileError> {
        let slot = match name {
            Some(n) => self.slot_of(n).ok_or_else(|| CompileError::UnknownWhorl(n.clone()))?,
            None => {
                self.need_aperture("emerge")?;
                // Park the aperture in a scratch slot so it can be returned.
                let scratch = self.next_slot;
                self.next_slot += 1;
                self.push64((scratch * 8) as u64);
                self.op(op::SWAP, 0);
                self.code.push(1);
                self.op(op::MSTORE64, 0);
                self.aperture = false;
                scratch
            }
        };
        self.push64((slot * 8) as u64);
        self.push64(8);
        self.op(ret, 0);
        Ok(())
    }

    fn block(&mut self, body: &[Instr]) -> Result<(), CompileError> {
        self.scopes.push(HashMap::new());
        let r = self.instrs(body);
        self.scopes.pop();
        r
    }

    fn instrs(&mut self, body: &[Instr]) -> Result<(), CompileError> {
        let mut dead: Option<&'static str> = None;
        for i in body {
            if let Some(after) = dead {
                return Err(CompileError::Unreachable(after));
            }
            self.one(i)?;
            if i.aperture_effect().terminates {
                dead = Some(i.mnemonic());
            }
        }
        Ok(())
    }

    fn one(&mut self, i: &Instr) -> Result<(), CompileError> {
        match i {
            Instr::Sense(s) => {
                if *s == Source::Balance && !self.read_tropism {
                    return Err(CompileError::MissingTropism);
                }
                self.displace_aperture();
                self.op(
                    match s {
                        Source::Height => op::HEIGHT,
                        Source::Value => op::CALLVALUE,
                        Source::Balance => op::BALANCE,
                    },
                    0,
                );
            }
            Instr::Arith(a, n) => {
                self.need_aperture("arithmetic")?;
                self.push64(*n);
                let (code, extra) = match a {
                    Arith::Accrete => (op::ADD, 0),
                    Arith::Erode => (op::SUB, 0),
                    Arith::Scale => (op::MUL, 3),
                    Arith::Sift => (op::DIV, 3),
                    Arith::Remainder => (op::MOD, 3),
                    Arith::Mask => (op::AND, 0),
                    Arith::Blend => (op::OR, 0),
                };
                self.op(code, extra);
            }
            Instr::Invert => {
                self.need_aperture("invert")?;
                self.op(op::NOT, 0);
            }
            Instr::Rasp(d, n) => {
                self.need_aperture("rasp")?;
                self.push64(*n);
                self.op(if *d == Dir::Left { op::SHL } else { op::SHR }, 0);
            }
            Instr::Weigh(c, n) => {
                self.need_aperture("weigh")?;
                if *c == Cmp::Zero {
                    self.op(op::ISZERO, 0);
                } else {
                    self.push64(*n);
                    self.op(
                        match c {
                            Cmp::Eq => op::EQ,
                            Cmp::Lt => op::LT,
                            Cmp::Gt => op::GT,
                            Cmp::Zero => unreachable!(),
                        },
                        0,
                    );
                }
            }
            Instr::Furl(name) => {
                self.need_aperture("furl")?;
                let slot = self.declare(name)?;
                self.store_aperture(slot);
            }
            Instr::Unfurl(name) => {
                let slot =
                    self.slot_of(name).ok_or_else(|| CompileError::UnknownWhorl(name.clone()))?;
                // Discards any live aperture, then the load supplies the new one.
                self.displace_aperture();
                self.load_slot(slot);
            }
            Instr::Chiral { dextral, sinistral } => {
                self.need_aperture("chiral")?;
                self.aperture = false; // JUMPI consumes the condition

                let to_dex = self.push_hole();
                self.op(op::JUMPI, 3);

                let base = self.gas;
                // sinistral falls through
                let entry = self.aperture;
                self.block(sinistral)?;
                let (sin_gas, sin_ap) = (self.gas - base, self.aperture);

                let to_end = self.push_hole();
                self.op(op::JUMP, 3);

                let dex_at = self.here();
                self.op(op::JUMPDEST, 0);
                self.gas = base;
                self.aperture = entry;
                self.block(dextral)?;
                let (dex_gas, dex_ap) = (self.gas - base, self.aperture);

                let end_at = self.here();
                self.op(op::JUMPDEST, 0);

                if sin_ap != dex_ap {
                    return Err(CompileError::ArmsDisagree);
                }
                self.aperture = sin_ap;
                // Only one arm runs, so the worst case is the dearer *path* —
                // and a path is more than its arm. Falling through to sinistral
                // then jumping over dextral costs PUSH+JUMP (7) plus the
                // closing JUMPDEST (2); reaching dextral costs its JUMPDEST (2)
                // plus the closing one (2). Leaving those out would
                // under-report, which is the one direction that is unsafe: the
                // program would be billed for more than it declared.
                self.gas = base + (sin_gas + 9).max(dex_gas + 4);

                self.patch(to_dex, dex_at);
                self.patch(to_end, end_at);
            }
            Instr::Coil { whorls, body } => {
                self.need_aperture("coil")?;
                if *whorls == 0 {
                    return Err(CompileError::ZeroWhorls);
                }
                if *whorls <= UNROLL_MAX {
                    for _ in 0..*whorls {
                        let before = self.aperture;
                        self.block(body)?;
                        if !self.aperture || !before {
                            return Err(CompileError::CoilNotPreserving);
                        }
                    }
                } else {
                    self.counted_loop(*whorls, body)?;
                }
            }
            Instr::Emerge(n) => self.terminate(n, op::RETURN)?,
            Instr::Retract(n) => self.terminate(n, op::REVERT)?,
            Instr::Stop => {
                self.op(op::STOP, 0);
                self.aperture = false;
            }
        }
        Ok(())
    }

    /// A counted loop, for bodies too long to unroll. The counter lives in its
    /// own whorl slot; every sequence here is stack-neutral, so the aperture
    /// stays beneath it untouched.
    fn counted_loop(&mut self, whorls: u32, body: &[Instr]) -> Result<(), CompileError> {
        let counter = self.next_slot;
        self.next_slot += 1;
        let coff = (counter * 8) as u64;

        self.push64(coff);
        self.push64(whorls as u64);
        self.op(op::MSTORE64, 0);

        let top = self.here();
        self.op(op::JUMPDEST, 0);
        self.push64(coff);
        self.op(op::MLOAD64, 0);
        self.op(op::ISZERO, 0);
        let to_end = self.push_hole();
        self.op(op::JUMPI, 3);

        let before = self.aperture;
        let base = self.gas;
        self.block(body)?;
        if !self.aperture || !before {
            return Err(CompileError::CoilNotPreserving);
        }
        let body_gas = self.gas - base;

        self.push64(coff);
        self.push64(coff);
        self.op(op::MLOAD64, 0);
        self.push64(1);
        self.op(op::SUB, 0);
        self.op(op::MSTORE64, 0);
        self.push64(top);
        self.op(op::JUMP, 3);

        let end_at = self.here();
        self.op(op::JUMPDEST, 0);
        self.patch(to_end, end_at);

        // `base` was taken after the init (6) and the first JUMPDEST + test
        // (2 + 13), so rewind those 21 and rebuild the real execution cost:
        // the init once, then `whorls` turns of JUMPDEST 2 + test 13 + body +
        // decrement 12 + jump back 7, then one last test that exits (2 + 13)
        // and the closing JUMPDEST (2).
        self.gas = (base - 21) + 6 + (whorls as u64) * (34 + body_gas) + 17;
        Ok(())
    }
}

/// Compile RADULA source to Blockle VM bytecode.
pub fn compile(src: &str) -> Result<Compiled, CompileError> {
    let prog = parse(src)?;
    if prog.version != 1 {
        return Err(CompileError::Version(prog.version));
    }

    let mut ctx = Ctx {
        code: Vec::new(),
        gas: 0,
        scopes: vec![HashMap::new()],
        next_slot: 0,
        aperture: false,
        read_tropism: prog.tropisms.iter().any(|t| t == "chain.read"),
    };

    ctx.instrs(&prog.body)?;

    // Memory growth: 8 bytes per slot, charged by the VM as one gas per 8.
    let gas = ctx.gas + ctx.next_slot as u64;

    if let Some(max) = prog.mucus_max {
        if gas > max {
            return Err(CompileError::OverBudget { computed: gas, declared: max });
        }
    }

    Ok(Compiled { code: ctx.code, worst_case_mucus: gas, slots: ctx.next_slot })
}
