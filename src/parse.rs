//! The RADULA parser.
//!
//! Line-oriented by design: one instruction per line, no brackets, no nesting
//! expressions. There is nothing to balance, so there is no class of error
//! about balancing it. Blocks are opened by a keyword and closed by `seal`.
//!
//! Operands are either the single implicit literal or `name=value`. That is the
//! whole grammar, and it is deliberately dull — a transposed named operand is
//! rejected here rather than silently changing what the program does.

use thiserror::Error;

use crate::ast::*;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("line {0}: expected `radula <version>` as the first line, found {1:?}")]
    MissingHeader(usize, String),
    #[error("line {0}: unknown instruction {1:?}")]
    UnknownInstr(usize, String),
    #[error("line {0}: {1} takes operand {2}")]
    MissingOperand(usize, &'static str, &'static str),
    #[error("line {0}: {1} does not take {2:?}")]
    UnexpectedOperand(usize, &'static str, String),
    #[error("line {0}: {1:?} is not a number")]
    BadNumber(usize, String),
    #[error("line {0}: unknown {1} {2:?}")]
    UnknownKeyword(usize, &'static str, String),
    #[error("line {0}: block opened here is never sealed")]
    UnsealedBlock(usize),
    #[error("line {0}: `seal` closes nothing")]
    StraySeal(usize),
    #[error("line {0}: `{1}` is only valid directly inside `chiral`")]
    StrayArm(usize, String),
    #[error("the program is empty")]
    Empty,
}

struct Line {
    no: usize,
    toks: Vec<String>,
}

struct Parser {
    lines: Vec<Line>,
    pos: usize,
}

fn number(no: usize, s: &str) -> Result<u64, ParseError> {
    let t = s.replace('_', "");
    let r = if let Some(h) = t.strip_prefix("0x") {
        u64::from_str_radix(h, 16)
    } else {
        t.parse::<u64>()
    };
    r.map_err(|_| ParseError::BadNumber(no, s.to_string()))
}

/// Split `name=value`.
fn kv(tok: &str) -> Option<(&str, &str)> {
    tok.split_once('=')
}

impl Parser {
    fn peek(&self) -> Option<&Line> {
        self.lines.get(self.pos)
    }

    fn head(&self) -> Option<&str> {
        self.peek().map(|l| l.toks[0].as_str())
    }

    /// One named operand, required.
    fn req_kv(&self, l: &Line, instr: &'static str, key: &'static str) -> Result<u64, ParseError> {
        let tok =
            l.toks.get(1).ok_or(ParseError::MissingOperand(l.no, instr, key))?;
        match kv(tok) {
            Some((k, v)) if k == key => number(l.no, v),
            _ => Err(ParseError::MissingOperand(l.no, instr, key)),
        }
    }

    /// One bare operand, required.
    fn req_bare(&self, l: &Line, instr: &'static str, what: &'static str) -> Result<String, ParseError> {
        let tok = l.toks.get(1).ok_or(ParseError::MissingOperand(l.no, instr, what))?;
        if tok.contains('=') {
            return Err(ParseError::UnexpectedOperand(l.no, instr, tok.clone()));
        }
        Ok(tok.clone())
    }

    fn instr(&mut self) -> Result<Instr, ParseError> {
        let l = &self.lines[self.pos];
        let no = l.no;
        let head = l.toks[0].clone();
        self.pos += 1;
        let l = &self.lines[self.pos - 1];

        let arith = |a: Arith, name: &'static str| -> Result<Instr, ParseError> {
            let tok = l.toks.get(1).ok_or(ParseError::MissingOperand(no, name, "<number>"))?;
            Ok(Instr::Arith(a, number(no, tok)?))
        };

        match head.as_str() {
            "sense" => {
                let what = self.req_bare(l, "sense", "<height|value|balance>")?;
                Ok(Instr::Sense(match what.as_str() {
                    "height" => Source::Height,
                    "value" => Source::Value,
                    "balance" => Source::Balance,
                    _ => return Err(ParseError::UnknownKeyword(no, "source", what)),
                }))
            }
            "accrete" => arith(Arith::Accrete, "accrete"),
            "erode" => arith(Arith::Erode, "erode"),
            "scale" => arith(Arith::Scale, "scale"),
            "sift" => arith(Arith::Sift, "sift"),
            "remainder" => arith(Arith::Remainder, "remainder"),
            "mask" => arith(Arith::Mask, "mask"),
            "blend" => arith(Arith::Blend, "blend"),
            "invert" => {
                if let Some(t) = l.toks.get(1) {
                    return Err(ParseError::UnexpectedOperand(no, "invert", t.clone()));
                }
                Ok(Instr::Invert)
            }
            "rasp" => {
                let tok = l.toks.get(1).ok_or(ParseError::MissingOperand(
                    no,
                    "rasp",
                    "left=<n> or right=<n>",
                ))?;
                match kv(tok) {
                    Some(("left", v)) => Ok(Instr::Rasp(Dir::Left, number(no, v)?)),
                    Some(("right", v)) => Ok(Instr::Rasp(Dir::Right, number(no, v)?)),
                    _ => Err(ParseError::MissingOperand(no, "rasp", "left=<n> or right=<n>")),
                }
            }
            "weigh" => {
                let op = self.req_bare(l, "weigh", "<eq|lt|gt|zero>")?;
                let cmp = match op.as_str() {
                    "eq" => Cmp::Eq,
                    "lt" => Cmp::Lt,
                    "gt" => Cmp::Gt,
                    "zero" => Cmp::Zero,
                    _ => return Err(ParseError::UnknownKeyword(no, "comparison", op)),
                };
                if cmp == Cmp::Zero {
                    if let Some(t) = l.toks.get(2) {
                        return Err(ParseError::UnexpectedOperand(no, "weigh zero", t.clone()));
                    }
                    return Ok(Instr::Weigh(cmp, 0));
                }
                let rhs = l.toks.get(2).ok_or(ParseError::MissingOperand(no, "weigh", "<number>"))?;
                Ok(Instr::Weigh(cmp, number(no, rhs)?))
            }
            "furl" => {
                let tok = l.toks.get(1).ok_or(ParseError::MissingOperand(no, "furl", "as=<name>"))?;
                match kv(tok) {
                    Some(("as", n)) if !n.is_empty() => Ok(Instr::Furl(n.to_string())),
                    _ => Err(ParseError::MissingOperand(no, "furl", "as=<name>")),
                }
            }
            "unfurl" => Ok(Instr::Unfurl(self.req_bare(l, "unfurl", "<name>")?)),
            "stop" => Ok(Instr::Stop),
            "emerge" | "retract" => {
                let name = match l.toks.get(1) {
                    None => None,
                    Some(t) if t.contains('=') => {
                        return Err(ParseError::UnexpectedOperand(no, "emerge", t.clone()))
                    }
                    Some(t) => Some(t.clone()),
                };
                Ok(if head == "emerge" { Instr::Emerge(name) } else { Instr::Retract(name) })
            }
            "coil" => {
                let whorls = self.req_kv(l, "coil", "whorls")?;
                let body = self.block(no)?;
                self.expect_seal(no)?;
                Ok(Instr::Coil { whorls: whorls.min(u32::MAX as u64) as u32, body })
            }
            "chiral" => {
                if let Some(t) = l.toks.get(1) {
                    return Err(ParseError::UnexpectedOperand(no, "chiral", t.clone()));
                }
                let mut dextral = Vec::new();
                let mut sinistral = Vec::new();
                // Arms may appear in either order, and either may be omitted.
                for _ in 0..2 {
                    match self.head() {
                        Some("dextral") => {
                            self.pos += 1;
                            dextral = self.block(no)?;
                        }
                        Some("sinistral") => {
                            self.pos += 1;
                            sinistral = self.block(no)?;
                        }
                        _ => break,
                    }
                }
                self.expect_seal(no)?;
                Ok(Instr::Chiral { dextral, sinistral })
            }
            "seal" => Err(ParseError::StraySeal(no)),
            "dextral" | "sinistral" => Err(ParseError::StrayArm(no, head)),
            other => Err(ParseError::UnknownInstr(no, other.to_string())),
        }
    }

    /// Instructions up to, but not consuming, `seal` or an arm keyword.
    fn block(&mut self, opened_at: usize) -> Result<Vec<Instr>, ParseError> {
        let mut out = Vec::new();
        loop {
            match self.head() {
                None => return Err(ParseError::UnsealedBlock(opened_at)),
                Some("seal") | Some("dextral") | Some("sinistral") => return Ok(out),
                Some(_) => out.push(self.instr()?),
            }
        }
    }

    fn expect_seal(&mut self, opened_at: usize) -> Result<(), ParseError> {
        match self.head() {
            Some("seal") => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(ParseError::UnsealedBlock(opened_at)),
        }
    }
}

pub fn parse(src: &str) -> Result<Program, ParseError> {
    let lines: Vec<Line> = src
        .lines()
        .enumerate()
        .filter_map(|(i, raw)| {
            let code = raw.split(';').next().unwrap_or("");
            let toks: Vec<String> = code.split_whitespace().map(str::to_string).collect();
            if toks.is_empty() {
                None
            } else {
                Some(Line { no: i + 1, toks })
            }
        })
        .collect();

    if lines.is_empty() {
        return Err(ParseError::Empty);
    }

    let mut p = Parser { lines, pos: 0 };

    // `radula <version>` must come first, so a file's dialect is never guessed.
    let first = &p.lines[0];
    if first.toks[0] != "radula" || first.toks.len() < 2 {
        return Err(ParseError::MissingHeader(first.no, first.toks.join(" ")));
    }
    let version = number(first.no, &first.toks[1])? as u32;
    p.pos = 1;

    let mut tropisms = Vec::new();
    let mut mucus_max = None;
    while let Some(h) = p.head() {
        let l = &p.lines[p.pos];
        match h {
            "tropism" => {
                let name = l.toks.get(1).ok_or(ParseError::MissingOperand(
                    l.no,
                    "tropism",
                    "<effect>",
                ))?;
                tropisms.push(name.clone());
                p.pos += 1;
            }
            "mucus" => {
                let max = p.req_kv(l, "mucus", "max")?;
                mucus_max = Some(max);
                p.pos += 1;
            }
            _ => break,
        }
    }

    let body = {
        let mut out = Vec::new();
        while p.peek().is_some() {
            match p.head() {
                Some("seal") => return Err(ParseError::StraySeal(p.lines[p.pos].no)),
                Some("dextral") | Some("sinistral") => {
                    let l = &p.lines[p.pos];
                    return Err(ParseError::StrayArm(l.no, l.toks[0].clone()));
                }
                _ => out.push(p.instr()?),
            }
        }
        out
    };

    Ok(Program { version, tropisms, mucus_max, body })
}
