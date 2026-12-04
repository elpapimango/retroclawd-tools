//! The coprocessor and 68040 line F instructions: the 68881/68882 FPU (and the 68040's built-in one), the 68030's PMMU
//! and the 68040's `move16`, `cinv`, `cpush`, `pflush` and `ptest`. Every instruction is checked by decoding it again
//! with `rc-m68k`'s disassembler for the processor, so what the chip does not have is refused there.

use super::{Asm, Insn, Op, Part, Sz, fixed, parse_op, register, with_ea};

const FCC: [&str; 32] = [
    "f", "eq", "ogt", "oge", "olt", "ole", "ogl", "or", "un", "ueq", "ugt", "uge", "ult", "ule",
    "ne", "t", "sf", "seq", "gt", "ge", "lt", "le", "gl", "gle", "ngle", "ngl", "nle", "nlt",
    "nge", "ngt", "sne", "st",
];

/// The arithmetic opmodes of the 68881/68882 (the 68040 adds `fs*`/`fd*` forms, below).
const OPMODES: &[(&str, u16)] = &[
    ("fmove", 0x00),
    ("fint", 0x01),
    ("fsinh", 0x02),
    ("fintrz", 0x03),
    ("fsqrt", 0x04),
    ("flognp1", 0x06),
    ("fetoxm1", 0x08),
    ("ftanh", 0x09),
    ("fatan", 0x0A),
    ("fasin", 0x0C),
    ("fatanh", 0x0D),
    ("fsin", 0x0E),
    ("ftan", 0x0F),
    ("fetox", 0x10),
    ("ftwotox", 0x11),
    ("ftentox", 0x12),
    ("flogn", 0x14),
    ("flog10", 0x15),
    ("flog2", 0x16),
    ("fabs", 0x18),
    ("fcosh", 0x19),
    ("fneg", 0x1A),
    ("facos", 0x1C),
    ("fcos", 0x1D),
    ("fgetexp", 0x1E),
    ("fgetman", 0x1F),
    ("fdiv", 0x20),
    ("fmod", 0x21),
    ("fadd", 0x22),
    ("fmul", 0x23),
    ("fsgldiv", 0x24),
    ("frem", 0x25),
    ("fscale", 0x26),
    ("fsglmul", 0x27),
    ("fsub", 0x28),
    ("fcmp", 0x38),
    ("ftst", 0x3A),
    // the 68040: single (`fs`) and double (`fd`) precision results
    ("fsmove", 0x40),
    ("fdmove", 0x44),
    ("fssqrt", 0x41),
    ("fdsqrt", 0x45),
    ("fsabs", 0x58),
    ("fdabs", 0x5C),
    ("fsneg", 0x5A),
    ("fdneg", 0x5E),
    ("fsdiv", 0x60),
    ("fddiv", 0x64),
    ("fsadd", 0x62),
    ("fdadd", 0x66),
    ("fsmul", 0x63),
    ("fdmul", 0x67),
    ("fssub", 0x68),
    ("fdsub", 0x6C),
];

/// Operations with one operand besides the destination: `fabs.x fp1` means `fabs.x fp1,fp1`.
fn monadic(opmode: u16) -> bool {
    matches!(
        opmode,
        0x01..=0x04
            | 0x06
            | 0x08..=0x0A
            | 0x0C..=0x12
            | 0x14..=0x16
            | 0x18..=0x1A
            | 0x1C..=0x1F
            | 0x40
            | 0x41
            | 0x44
            | 0x45
            | 0x58
            | 0x5A
            | 0x5C
            | 0x5E
    )
}

fn fp_reg(text: &str) -> Option<u16> {
    let t = text.trim().to_ascii_lowercase();
    let n = t.strip_prefix("fp")?;
    match n.as_bytes() {
        [d @ b'0'..=b'7'] => Some((d - b'0') as u16),
        _ => None,
    }
}

fn control_reg(text: &str) -> Option<u16> {
    match text.trim().to_ascii_lowercase().as_str() {
        "fpcr" => Some(4),
        "fpsr" => Some(2),
        "fpiar" => Some(1),
        _ => None,
    }
}

/// `fpcr/fpsr` ... : the selection bits.
fn control_list(text: &str) -> Option<u16> {
    let mut sel = 0;
    for part in text.split('/') {
        sel |= control_reg(part)?;
    }
    Some(sel)
}

/// `fp0-fp3/fp7`: bit i is fp_i.
fn fp_list(text: &str) -> Option<u16> {
    let mut mask = 0u16;
    if text.trim().is_empty() {
        // an empty mask moves nothing
        return Some(0);
    }
    for part in text.split('/') {
        let (lo, hi) = match part.split_once('-') {
            Some((a, b)) => (a, b),
            None => (part, part),
        };
        let (a, b) = (fp_reg(lo)?, fp_reg(hi)?);
        if a > b {
            return None;
        }
        for i in a..=b {
            mask |= 1 << i;
        }
    }
    Some(mask)
}

fn fmt_code(c: char) -> Option<u16> {
    Some(match c {
        'l' => 0,
        's' => 1,
        'x' => 2,
        'p' => 3,
        'w' => 4,
        'd' => 5,
        'b' => 6,
        _ => return None,
    })
}

/// The extended-precision words of a decimal number (`1.5`, `-2e3`).
fn extended_words(v: f64) -> [u16; 6] {
    let sign = if v.is_sign_negative() { 0x8000u16 } else { 0 };
    let bits = v.abs().to_bits();
    let (exp, mant) = if v == 0.0 {
        (0u16, 0u64)
    } else if v.is_infinite() {
        (0x7FFF, 0)
    } else if v.is_nan() {
        (0x7FFF, 0xC000_0000_0000_0000)
    } else {
        let e = ((bits >> 52) & 0x7FF) as i32;
        let frac = bits & ((1 << 52) - 1);
        if e == 0 {
            // a denormal double: normalise
            let lz = frac.leading_zeros() as i32;
            (((16383 - 1022 - (lz - 11)) as u16), frac << lz)
        } else {
            (((e - 1023 + 16383) as u16), (1u64 << 63) | (frac << 11))
        }
    };
    [
        sign | exp,
        0,
        (mant >> 48) as u16,
        (mant >> 32) as u16,
        (mant >> 16) as u16,
        mant as u16,
    ]
}

/// The `{#k}` or `{dn}` after a packed-decimal destination: the text without it, and the k-factor field and format.
fn split_k(text: &str) -> (&str, Option<String>) {
    match text.rfind('{') {
        Some(i) if text.ends_with('}') => (
            text[..i].trim(),
            Some(text[i + 1..text.len() - 1].to_string()),
        ),
        _ => (text, None),
    }
}

impl Asm<'_> {
    /// The words of an immediate floating-point or integer source of format `fmt`.
    fn fp_immediate(&self, text: &str, fmt: u16, pc: i64) -> Result<Vec<u16>, String> {
        let body = text.trim();
        let hex = body.strip_prefix('$');
        let words_of = |digits: &str, n: usize| -> Result<Vec<u16>, String> {
            if digits.len() != n * 4 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!("this immediate is {} hex digits", n * 4));
            }
            Ok((0..n)
                .map(|i| u16::from_str_radix(&digits[i * 4..i * 4 + 4], 16).unwrap())
                .collect())
        };
        match fmt {
            6 => Ok(vec![(self.number(body, pc)? as u8) as u16]),
            4 => Ok(vec![self.number(body, pc)? as u16]),
            0 => {
                let v = self.number(body, pc)?;
                Ok(vec![(v >> 16) as u16, v as u16])
            }
            1 => {
                if hex.is_some() || !body.contains(['.', 'e', 'E']) {
                    let v = self.number(body, pc)?;
                    return Ok(vec![(v >> 16) as u16, v as u16]);
                }
                let bits = body
                    .parse::<f32>()
                    .map_err(|_| format!("\"{body}\" is not a number"))?
                    .to_bits();
                Ok(vec![(bits >> 16) as u16, bits as u16])
            }
            5 => {
                if let Some(d) = hex.filter(|d| d.len() == 16) {
                    return words_of(d, 4);
                }
                let bits = body
                    .parse::<f64>()
                    .map_err(|_| format!("\"{body}\" is not a number"))?
                    .to_bits();
                Ok(vec![
                    (bits >> 48) as u16,
                    (bits >> 32) as u16,
                    (bits >> 16) as u16,
                    bits as u16,
                ])
            }
            _ => {
                if let Some(d) = hex.filter(|d| d.len() == 24) {
                    return words_of(d, 6);
                }
                if fmt == 3 {
                    return Err("a packed decimal immediate is #$ and 24 hex digits".to_string());
                }
                let v = body
                    .parse::<f64>()
                    .map_err(|_| format!("\"{body}\" is not a number"))?;
                Ok(extended_words(v).to_vec())
            }
        }
    }

    /// An FPU instruction with a source (an effective address or an immediate) and the extension word `ext` first.
    fn fp_with_source(
        &self,
        base: u16,
        ext: u16,
        src: &Op,
        fmt: u16,
        pc: i64,
    ) -> Result<Insn, String> {
        if let Op::Imm(text) = src {
            let mut parts = vec![Part::Word(ext)];
            parts.extend(
                self.fp_immediate(text, fmt, pc)?
                    .into_iter()
                    .map(Part::Word),
            );
            return Ok(Insn {
                parts,
                opcode: Box::new(move |_| base | 0x3C),
            });
        }
        Ok(with_ea(src.clone(), Sz::L, move |f| base | f).with_leading_word(ext))
    }

    /// The FPU, PMMU and 68040 instructions; `None` when the mnemonic is not one of them.
    pub(super) fn instruction_fpu(
        &mut self,
        raw: &[&str],
        pc: i64,
    ) -> Option<Result<Insn, String>> {
        let word = self.word.clone();
        let (name, fmt) = match word.rsplit_once('.') {
            Some((n, f)) if f.len() == 1 && fmt_code(f.chars().next().unwrap()).is_some() => {
                (n.to_string(), fmt_code(f.chars().next().unwrap()))
            }
            _ => (word.clone(), None),
        };
        let r = self.fpu_instruction(&name, fmt, raw, pc);
        match r {
            Err(e) if e.is_empty() => None,
            other => Some(other),
        }
    }

    fn fpu_instruction(
        &mut self,
        name: &str,
        fmt: Option<u16>,
        raw: &[&str],
        pc: i64,
    ) -> Result<Insn, String> {
        let not_mine = Err(String::new());
        let m40 = self.model == m68k::Model::M68040;
        if m40 && let Some(r) = self.line_f_040(name, raw) {
            return r;
        }
        if self.model == m68k::Model::M68030
            && let Some(r) = self.pmmu(name, raw, pc)
        {
            return r;
        }
        if !name.starts_with('f') {
            return not_mine;
        }
        self.need_model(name, m68k::Model::M68020)?;
        let n = raw.len();
        let ops = |i: usize| parse_op(raw[i]);
        if name == "fnop" {
            return Ok(Insn {
                parts: vec![Part::Word(0)],
                opcode: Box::new(|_| 0xF280),
            });
        }
        if let Some(&(_, opmode)) = OPMODES.iter().find(|(nm, _)| *nm == name) {
            return self.fp_arith(name, opmode, fmt, raw, pc);
        }
        match name {
            "fmovecr" => {
                if n != 2 {
                    return Err("fmovecr takes #offset,fpn".to_string());
                }
                let Op::Imm(e) = ops(0)? else {
                    return Err("fmovecr takes #offset,fpn".to_string());
                };
                let off = self.number(&e, pc)?;
                let dst = fp_reg(raw[1]).ok_or("fmovecr takes #offset,fpn")?;
                if !(0..=0x7F).contains(&off) {
                    return Err(format!("the constant ROM offset {off} is not 0-127"));
                }
                return Ok(Insn {
                    parts: vec![Part::Word(0x5C00 | (dst << 7) | off as u16)],
                    opcode: Box::new(|_| 0xF200),
                });
            }
            "fsincos" => {
                if n != 2 {
                    return Err("fsincos takes source,fpc:fps".to_string());
                }
                let (c, s) = raw[1]
                    .split_once(':')
                    .ok_or("fsincos takes source,fpc:fps")?;
                let (c, s) = (
                    fp_reg(c).ok_or("fsincos takes source,fpc:fps")?,
                    fp_reg(s).ok_or("fsincos takes source,fpc:fps")?,
                );
                return self.fp_source_to_reg(raw[0], fmt, 0x30 | c, s, pc);
            }
            "fmovem" => return self.fmovem(fmt, raw, pc),
            "fsave" | "frestore" => {
                if n != 1 {
                    return Err(format!("{name} takes one effective address"));
                }
                let base = if name == "fsave" { 0xF300 } else { 0xF340 };
                return Ok(with_ea(ops(0)?, Sz::L, move |f| base | f));
            }
            _ => {}
        }
        // conditional instructions
        let cond = |c: &str| FCC.iter().position(|x| *x == c).map(|i| i as u16);
        if let Some(cc) = name.strip_prefix("fdb").and_then(cond) {
            if n != 2 {
                return Err("fdbcc takes dn,label".to_string());
            }
            let Op::Dn(d) = ops(0)? else {
                return Err("fdbcc takes dn,label".to_string());
            };
            let target = raw[1].trim().to_string();
            return Ok(Insn {
                parts: vec![
                    Part::Word(cc),
                    Part::WordFrom(Box::new(move |a, at| a.rel16(&target, at, "fdbcc"))),
                ],
                opcode: Box::new(move |_| 0xF248 | d as u16),
            });
        }
        if let Some(cc) = name.strip_prefix("ftrap").and_then(cond) {
            return match (fmt, n) {
                (None, 0) => Ok(Insn {
                    parts: vec![Part::Word(cc)],
                    opcode: Box::new(|_| 0xF27C),
                }),
                (Some(w), 1) if w == 4 || w == 0 => {
                    let Op::Imm(e) = ops(0)? else {
                        return Err("ftrapcc takes #value".to_string());
                    };
                    let v = self.number(&e, pc)?;
                    if w == 4 {
                        Ok(Insn {
                            parts: vec![Part::Word(cc), Part::Word(v as u16)],
                            opcode: Box::new(|_| 0xF27A),
                        })
                    } else {
                        Ok(Insn {
                            parts: vec![
                                Part::Word(cc),
                                Part::Word((v >> 16) as u16),
                                Part::Word(v as u16),
                            ],
                            opcode: Box::new(|_| 0xF27B),
                        })
                    }
                }
                _ => Err("ftrapcc takes no operand, or .w or .l and #value".to_string()),
            };
        }
        if let Some(cc) = name.strip_prefix("fb").and_then(cond) {
            if n != 1 {
                return Err("fbcc takes a label".to_string());
            }
            let target = raw[0].trim().to_string();
            return match fmt {
                Some(0) => {
                    if self.opts.object {
                        return Err("a long branch is not supported in an object yet".to_string());
                    }
                    let (t1, t2) = (target.clone(), target);
                    Ok(Insn {
                        parts: vec![
                            Part::WordFrom(Box::new(move |a, at| a.long_branch(&t1, at, pc, true))),
                            Part::WordFrom(Box::new(move |a, at| {
                                a.long_branch(&t2, at, pc, false)
                            })),
                        ],
                        opcode: Box::new(move |_| 0xF2C0 | cc),
                    })
                }
                None | Some(4) => Ok(Insn {
                    parts: vec![Part::WordFrom(Box::new(move |a, at| {
                        a.rel16(&target, at, "fbcc")
                    }))],
                    opcode: Box::new(move |_| 0xF280 | cc),
                }),
                _ => Err("fbcc is .w or .l".to_string()),
            };
        }
        if let Some(cc) = name.strip_prefix("fs").and_then(cond) {
            if n != 1 {
                return Err("fscc takes one effective address".to_string());
            }
            return Ok(with_ea(ops(0)?, Sz::B, |f| 0xF240 | f).with_leading_word(cc));
        }
        not_mine
    }

    /// `op <source>,fpn` where the source is an effective address of format `fmt` or an FPU register.
    fn fp_source_to_reg(
        &self,
        src: &str,
        fmt: Option<u16>,
        opmode: u16,
        dst: u16,
        pc: i64,
    ) -> Result<Insn, String> {
        if let Some(s) = fp_reg(src) {
            if fmt.is_some_and(|f| f != 2) {
                return Err("a register to register operation is .x".to_string());
            }
            return Ok(Insn {
                parts: vec![Part::Word((s << 10) | (dst << 7) | opmode)],
                opcode: Box::new(|_| 0xF200),
            });
        }
        let fmt = fmt.ok_or("the size of the source is not given (.b .w .l .s .d .x .p)")?;
        let op = parse_op(src)?;
        let ext = 0x4000 | (fmt << 10) | (dst << 7) | opmode;
        self.fp_with_source(0xF200, ext, &op, fmt, pc)
    }

    fn fp_arith(
        &mut self,
        name: &str,
        opmode: u16,
        fmt: Option<u16>,
        raw: &[&str],
        pc: i64,
    ) -> Result<Insn, String> {
        if opmode >= 0x40 && self.model != m68k::Model::M68040 {
            return Err(format!("{name} is a 68040 instruction (--cpu 68040)"));
        }
        if opmode == 0x3A {
            // ftst.fmt source
            if raw.len() != 1 {
                return Err("ftst takes one operand".to_string());
            }
            return self.fp_source_to_reg(raw[0], fmt, opmode, 0, pc);
        }
        // fmove to memory, a data register or a control register
        if opmode == 0 && raw.len() == 2 {
            if let (Some(sel), true) = (control_list(raw[1]), fp_reg(raw[0]).is_none()) {
                return self.fmove_control(name, sel, raw[0], true, pc);
            }
            if let Some(sel) = control_list(raw[0]) {
                return self.fmove_control(name, sel, raw[1], false, pc);
            }
            if let Some(src) = fp_reg(raw[0])
                && fp_reg(raw[1]).is_none()
            {
                let fmt =
                    fmt.ok_or("the size of the destination is not given (.b .w .l .s .d .x .p)")?;
                let (dst_text, k) = split_k(raw[1]);
                let dst = parse_op(dst_text)?;
                let (fmtbits, kbits) = match (fmt, k) {
                    (3, None) => (3, 0),
                    (3, Some(k)) => match register(k.trim()) {
                        Some(Op::Dn(d)) => (7, (d as u16) << 4),
                        _ => {
                            let v = self.number(k.trim().trim_start_matches('#'), pc)?;
                            if !(-64..=63).contains(&v) {
                                return Err(format!("the k-factor {v} is not -64 to 63"));
                            }
                            (3, (v as u16) & 0x7F)
                        }
                    },
                    (_, Some(_)) => return Err("a k-factor goes with .p".to_string()),
                    (f, None) => (f, 0),
                };
                let ext = 0x6000 | (fmtbits << 10) | (src << 7) | kbits;
                return Ok(with_ea(dst, Sz::L, |f| 0xF200 | f).with_leading_word(ext));
            }
        }
        let n = raw.len();
        let dst_text = match n {
            2 => raw[1],
            1 if monadic(opmode) => raw[0],
            _ => return Err(format!("{name} takes a source and an FPU register")),
        };
        let dst = fp_reg(dst_text).ok_or(format!("\"{dst_text}\" is not an FPU register"))?;
        self.fp_source_to_reg(raw[0], fmt, opmode, dst, pc)
    }

    /// `fmove.l ea,fpcr` and `fmove.l fpcr,ea`, `fmovem.l` with several.
    fn fmove_control(
        &self,
        name: &str,
        sel: u16,
        other: &str,
        to_reg: bool,
        pc: i64,
    ) -> Result<Insn, String> {
        let _ = name;
        let ext = (if to_reg { 0x8000 } else { 0xA000 }) | (sel << 10);
        let op = parse_op(other)?;
        if let Op::Imm(text) = &op {
            if !to_reg {
                return Err("an immediate cannot be a destination".to_string());
            }
            let v = self.number(text, pc)?;
            return Ok(Insn {
                parts: vec![
                    Part::Word(ext),
                    Part::Word((v >> 16) as u16),
                    Part::Word(v as u16),
                ],
                opcode: Box::new(|_| 0xF23C),
            });
        }
        Ok(with_ea(op, Sz::L, |f| 0xF200 | f).with_leading_word(ext))
    }

    fn fmovem(&mut self, fmt: Option<u16>, raw: &[&str], pc: i64) -> Result<Insn, String> {
        if raw.len() != 2 {
            return Err("fmovem takes a register list and an effective address".to_string());
        }
        // control registers
        if fmt == Some(0) || control_list(raw[0]).is_some() || control_list(raw[1]).is_some() {
            return if let Some(sel) = control_list(raw[0]) {
                self.fmove_control("fmovem", sel, raw[1], false, pc)
            } else if let Some(sel) = control_list(raw[1]) {
                self.fmove_control("fmovem", sel, raw[0], true, pc)
            } else {
                Err("fmovem.l takes control registers".to_string())
            };
        }
        let is_list = |t: &str| fp_list(t).is_some() || matches!(register(t), Some(Op::Dn(_)));
        let (list, ea, to_reg) = if is_list(raw[0]) && !is_list(raw[1]) {
            (raw[0], raw[1], false)
        } else if is_list(raw[1]) && !is_list(raw[0]) {
            (raw[1], raw[0], true)
        } else {
            return Err("fmovem takes a register list and an effective address".to_string());
        };
        let op = parse_op(ea)?;
        let pre = matches!(op, Op::Pre(_));
        let (dynamic, field) = match register(list) {
            Some(Op::Dn(d)) => (true, (d as u16) << 4),
            _ => {
                let mask = fp_list(list).ok_or("bad register list")?;
                let field = if pre && !to_reg {
                    mask
                } else {
                    (mask as u8).reverse_bits() as u16
                };
                (false, field)
            }
        };
        let ext = match (to_reg, pre, dynamic) {
            (true, _, false) => 0xD000,
            (true, _, true) => 0xD800,
            (false, true, false) => 0xE000,
            (false, true, true) => 0xE800,
            (false, false, false) => 0xF000,
            (false, false, true) => 0xF800,
        } | field;
        Ok(with_ea(op, Sz::L, |f| 0xF200 | f).with_leading_word(ext))
    }

    // ---- the 68040 ----

    fn line_f_040(&mut self, name: &str, raw: &[&str]) -> Option<Result<Insn, String>> {
        let one = |i: usize| -> Option<u16> {
            let t = raw.get(i)?.trim().to_ascii_lowercase();
            match register(t.strip_prefix('(')?.strip_suffix(')')?)? {
                Op::An(n) => Some(n as u16),
                _ => None,
            }
        };
        let cache = |t: &str| match t.trim().to_ascii_lowercase().as_str() {
            "dc" => Some(1u16),
            "ic" => Some(2),
            "bc" => Some(3),
            _ => None,
        };
        let r: Result<Insn, String> = (|| match name {
            "cinvl" | "cinvp" | "cpushl" | "cpushp" | "cinva" | "cpusha" => {
                let scope = match name.as_bytes()[name.len() - 1] {
                    b'l' => 1u16,
                    b'p' => 2,
                    _ => 3,
                };
                let push = if name.starts_with("cpush") { 0x20 } else { 0 };
                let c = cache(raw.first().copied().unwrap_or(""))
                    .ok_or(format!("{name} takes dc, ic or bc"))?;
                let an = if scope == 3 {
                    if raw.len() != 1 {
                        return Err(format!("{name} takes only the cache"));
                    }
                    0
                } else {
                    if raw.len() != 2 {
                        return Err(format!("{name} takes the cache and (an)"));
                    }
                    one(1).ok_or(format!("{name} takes the cache and (an)"))?
                };
                Ok(fixed(0xF400 | (c << 6) | push | (scope << 3) | an))
            }
            "pflushn" | "pflush" | "ptestw" | "ptestr" => {
                if raw.len() != 1 {
                    return Err(format!("{name} takes (an)"));
                }
                let an = one(0).ok_or(format!("{name} takes (an)"))?;
                let base = match name {
                    "pflushn" => 0xF500,
                    "pflush" => 0xF508,
                    "ptestw" => 0xF548,
                    _ => 0xF568,
                };
                Ok(fixed(base | an))
            }
            "pflushan" => Ok(fixed(0xF510)),
            "pflusha" => Ok(fixed(0xF518)),
            "move16" => {
                if raw.len() != 2 {
                    return Err("move16 takes two operands".to_string());
                }
                let abs = |t: &str| -> Op {
                    match parse_op(t) {
                        Ok(Op::AbsL(e)) | Ok(Op::Bare(e)) => Op::AbsL(e),
                        Ok(other) => other,
                        Err(_) => Op::AbsL(t.to_string()),
                    }
                };
                let post = |t: &str| -> Option<u16> {
                    match parse_op(t) {
                        Ok(Op::Post(n)) => Some(n as u16),
                        _ => None,
                    }
                };
                let ind = |t: &str| -> Option<u16> {
                    match parse_op(t) {
                        Ok(Op::Ind(n)) => Some(n as u16),
                        _ => None,
                    }
                };
                if let (Some(x), Some(y)) = (post(raw[0]), post(raw[1])) {
                    return Ok(Insn {
                        parts: vec![Part::Word(0x8000 | (y << 12))],
                        opcode: Box::new(move |_| 0xF620 | x),
                    });
                }
                let (n, base, other) = if let Some(n) = post(raw[0]) {
                    (n, 0xF600, raw[1])
                } else if let Some(n) = post(raw[1]) {
                    (n, 0xF608, raw[0])
                } else if let Some(n) = ind(raw[0]) {
                    (n, 0xF610, raw[1])
                } else if let Some(n) = ind(raw[1]) {
                    (n, 0xF618, raw[0])
                } else {
                    return Err(
                        "move16 takes (ax)+,(ay)+ or (ax)+ and an absolute address".to_string()
                    );
                };
                Ok(with_ea(abs(other), Sz::L, move |_| base | n))
            }
            _ => Err(String::new()),
        })();
        match r {
            Err(e) if e.is_empty() => None,
            other => Some(other),
        }
    }

    // ---- the 68030 PMMU ----

    /// A function code: `sfc`, `dfc`, `#n` or `dn`, as the five low bits of the extension word.
    fn pmmu_fc(&self, text: &str, pc: i64) -> Result<u16, String> {
        let t = text.trim().to_ascii_lowercase();
        match t.as_str() {
            "sfc" => return Ok(0),
            "dfc" => return Ok(1),
            _ => {}
        }
        if let Some(Op::Dn(n)) = register(&t) {
            return Ok(0x08 | n as u16);
        }
        if let Some(n) = t.strip_prefix('#') {
            let v = self.number(n, pc)?;
            if (0..=7).contains(&v) {
                return Ok(0x10 | v as u16);
            }
        }
        Err(format!(
            "\"{text}\" is not a function code (sfc, dfc, #0-7 or dn)"
        ))
    }

    fn pmmu(&mut self, name: &str, raw: &[&str], pc: i64) -> Option<Result<Insn, String>> {
        let r: Result<Insn, String> = (|| {
            let reg_code = |t: &str| match t.trim().to_ascii_lowercase().as_str() {
                "tt0" => Some((0x0000u16, 2u16)),
                "tt1" => Some((0x0000, 3)),
                "tc" => Some((0x4000, 0)),
                "srp" => Some((0x4000, 2)),
                "crp" => Some((0x4000, 3)),
                "psr" => Some((0x6000, 0)),
                _ => None,
            };
            let with_mem = |ext: u16, ea: &str| -> Result<Insn, String> {
                Ok(with_ea(parse_op(ea)?, Sz::L, |f| 0xF000 | f).with_leading_word(ext))
            };
            match name {
                "pmove" | "pmovefd" => {
                    if raw.len() != 2 {
                        return Err(format!("{name} takes a register and an effective address"));
                    }
                    let fd = if name == "pmovefd" { 0x100 } else { 0 };
                    if let Some((hi, p)) = reg_code(raw[0]) {
                        if fd != 0 {
                            return Err("pmovefd is a move to a register".to_string());
                        }
                        return with_mem(hi | (p << 10) | 0x200, raw[1]);
                    }
                    let (hi, p) = reg_code(raw[1]).ok_or("pmove takes a PMMU register")?;
                    with_mem(hi | (p << 10) | fd, raw[0])
                }
                "ploadr" | "ploadw" => {
                    if raw.len() != 2 {
                        return Err(format!(
                            "{name} takes a function code and an effective address"
                        ));
                    }
                    let fc = self.pmmu_fc(raw[0], pc)?;
                    with_mem(
                        0x2000 | fc | if name == "ploadr" { 0x200 } else { 0 },
                        raw[1],
                    )
                }
                "pflusha" => Ok(Insn {
                    parts: vec![Part::Word(0x2400)],
                    opcode: Box::new(|_| 0xF000),
                }),
                "pflush" => {
                    if raw.len() != 2 && raw.len() != 3 {
                        return Err(
                            "pflush takes a function code, #mask and optionally an address"
                                .to_string(),
                        );
                    }
                    let fc = self.pmmu_fc(raw[0], pc)?;
                    let Op::Imm(m) = parse_op(raw[1])? else {
                        return Err("the second operand of pflush is #mask".to_string());
                    };
                    let mask = self.number(&m, pc)?;
                    if !(0..=7).contains(&mask) {
                        return Err(format!("the mask {mask} is not 0-7"));
                    }
                    let ext = fc | ((mask as u16) << 5);
                    if raw.len() == 2 {
                        Ok(Insn {
                            parts: vec![Part::Word(0x3000 | ext)],
                            opcode: Box::new(|_| 0xF000),
                        })
                    } else {
                        with_mem(0x3800 | ext, raw[2])
                    }
                }
                "ptestr" | "ptestw" => {
                    if raw.len() != 3 && raw.len() != 4 {
                        return Err(format!("{name} takes fc,ea,#level and optionally an"));
                    }
                    let fc = self.pmmu_fc(raw[0], pc)?;
                    let Op::Imm(l) = parse_op(raw[2])? else {
                        return Err("the third operand is #level".to_string());
                    };
                    let level = self.number(&l, pc)?;
                    if !(0..=7).contains(&level) {
                        return Err(format!("the level {level} is not 0-7"));
                    }
                    let an = match raw.get(3) {
                        Some(t) => match register(t) {
                            Some(Op::An(n)) => 0x100 | ((n as u16) << 5),
                            _ => {
                                return Err("the fourth operand is an address register".to_string());
                            }
                        },
                        None => 0,
                    };
                    let rw = if name == "ptestr" { 0x200 } else { 0 };
                    with_mem(0x8000 | ((level as u16) << 10) | rw | an | fc, raw[1])
                }
                _ => Err(String::new()),
            }
        })();
        match r {
            Err(e) if e.is_empty() => None,
            other => Some(other),
        }
    }
}
