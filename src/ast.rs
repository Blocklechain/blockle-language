//! The RADULA syntax tree.
//!
//! Every instruction either requires the aperture, produces it, or both. The
//! invariant the whole design rests on is that **the aperture is exactly one
//! value**: there is no second slot, no depth, and therefore no counter to
//! track. `aperture_effect` below is what the checker uses to enforce it.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Height,
    Value,
    Balance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    Eq,
    Lt,
    Gt,
    Zero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arith {
    Accrete,
    Erode,
    Scale,
    Sift,
    Remainder,
    Mask,
    Blend,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instr {
    /// Read chain context. Produces the aperture, discarding any previous one.
    Sense(Source),
    /// Consume the aperture, produce its transform.
    Arith(Arith, u64),
    Invert,
    Rasp(Dir, u64),
    Weigh(Cmp, u64),
    /// Name the aperture without consuming it.
    Furl(String),
    /// Produce a named whorl as the aperture, discarding any previous one.
    Unfurl(String),
    /// Consume the aperture and take one arm. Both arms must agree on whether
    /// they leave an aperture behind.
    Chiral { dextral: Vec<Instr>, sinistral: Vec<Instr> },
    /// Bounded iteration. The body must be aperture-preserving.
    Coil { whorls: u32, body: Vec<Instr> },
    /// Terminate. `None` returns the aperture; `Some(name)` returns a whorl.
    Emerge(Option<String>),
    Retract(Option<String>),
    Stop,
}

/// What an instruction needs on entry and leaves on exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApertureEffect {
    pub requires: bool,
    pub leaves: bool,
    pub terminates: bool,
}

impl Instr {
    pub fn aperture_effect(&self) -> ApertureEffect {
        let e = |requires, leaves, terminates| ApertureEffect { requires, leaves, terminates };
        match self {
            // Produce without consuming: any live aperture is discarded, which
            // is why a value you still need must be furled first.
            Instr::Sense(_) | Instr::Unfurl(_) => e(false, true, false),
            Instr::Arith(..) | Instr::Invert | Instr::Rasp(..) | Instr::Weigh(..) => {
                e(true, true, false)
            }
            Instr::Furl(_) => e(true, true, false),
            Instr::Chiral { .. } => e(true, false, false), // `leaves` resolved by the checker
            Instr::Coil { .. } => e(true, true, false),
            Instr::Emerge(n) | Instr::Retract(n) => e(n.is_none(), false, true),
            Instr::Stop => e(false, false, true),
        }
    }

    pub fn mnemonic(&self) -> &'static str {
        match self {
            Instr::Sense(_) => "sense",
            Instr::Arith(a, _) => match a {
                Arith::Accrete => "accrete",
                Arith::Erode => "erode",
                Arith::Scale => "scale",
                Arith::Sift => "sift",
                Arith::Remainder => "remainder",
                Arith::Mask => "mask",
                Arith::Blend => "blend",
            },
            Instr::Invert => "invert",
            Instr::Rasp(..) => "rasp",
            Instr::Weigh(..) => "weigh",
            Instr::Furl(_) => "furl",
            Instr::Unfurl(_) => "unfurl",
            Instr::Chiral { .. } => "chiral",
            Instr::Coil { .. } => "coil",
            Instr::Emerge(_) => "emerge",
            Instr::Retract(_) => "retract",
            Instr::Stop => "stop",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub version: u32,
    pub tropisms: Vec<String>,
    pub mucus_max: Option<u64>,
    pub body: Vec<Instr>,
}
