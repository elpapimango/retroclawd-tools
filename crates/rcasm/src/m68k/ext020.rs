//! The 68020 additions to the 68000 assembler: the full addressing mode format (`([bd,an,xn*4],od)`), scaled index
//! registers, and the instructions that arrived with the 68020 (`cas`, `cas2`, `chk2`, `cmp2`, `pack`, `unpk`, the bit
//! field group, 32-bit `mulu`/`divu`, `extb`, `link.l`, `trapcc`, `chk.l`, long branches).
//!
//! In the full format a base displacement from the PC is the address it points at (as in the brief format), written
//! `(label,pc,d0.w)`; with `zpc` (suppressed PC) it is a plain number. The size of a displacement is a word when it fits
//! and a long otherwise; `.w` and `.l` after it say so (`($10.l,a0)`). `(an,xn)` is the full format without a
//! displacement; write `0(an,xn)` for the two-byte brief format.

use super::{Asm, Ext, Insn, Op, Part, Sz, condition, fixed, parse_op, register, with_ea};
use crate::text::matching_paren;

/// An expression with the size the source asked for (`.w`, `.l`), if any.
#[derive(Clone, Debug)]
pub(super) struct Disp {
    expr: String,
    long: Option<bool>,
}

#[derive(Clone, Debug)]
pub(super) enum Base {
    An(u8),
    Pc,
    ZeroAn(u8),
    ZeroPc,
}

#[derive(Clone, Debug)]
pub(super) struct Indirect {
    post: bool,
    od: Option<Disp>,
}

/// `d(an,xn*s)`, `(bd,an,xn*s)`, `([bd,an,xn],od)` and the rest of the full format.
#[derive(Clone, Debug)]
pub(super) struct FullEa {
    /// Written as `prefix(base,index)`: the brief format.
    prefix_form: bool,
    bd: Option<Disp>,
    base: Base,
    /// register 0-15 (8 and up are address registers), long, scale as a power of two
    index: Option<(u8, bool, u8)>,
    indirect: Option<Indirect>,
}

impl FullEa {
    /// `(bd,an)` and `(bd,pc)` on a processor without the full format mean the 16-bit displacement forms.
    pub(super) fn as_plain(&self) -> Option<Op> {
        if self.index.is_some() || self.indirect.is_some() || self.prefix_form {
            return None;
        }
        let bd = self.bd.as_ref()?.expr.clone();
        match self.base {
            Base::An(n) => Some(Op::Disp(bd, n)),
            Base::Pc => Some(Op::PcDisp(bd)),
            _ => None,
        }
    }

    /// `(an,xn)`: the full format with no displacement.
    pub(super) fn null_index(an: u8, xn: u8, long: bool) -> FullEa {
        FullEa {
            prefix_form: false,
            bd: None,
            base: Base::An(an),
            index: Some((xn, long, 0)),
            indirect: None,
        }
    }
}

fn split_commas(text: &str) -> Vec<&str> {
    // commas inside `[...]` and `(...)` do not split
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if !text.trim().is_empty() {
        parts.push(text[start..].trim());
    }
    parts
}

fn base_of(token: &str) -> Option<Base> {
    let t = token.trim().to_ascii_lowercase();
    match t.as_str() {
        "pc" => return Some(Base::Pc),
        "zpc" => return Some(Base::ZeroPc),
        _ => {}
    }
    if let Some(r) = t.strip_prefix('z')
        && let Some(Op::An(n)) = register(r)
    {
        return Some(Base::ZeroAn(n));
    }
    match register(&t) {
        Some(Op::An(n)) => Some(Base::An(n)),
        _ => None,
    }
}

/// `d3.w*4`: register, long, scale.
fn index_of(token: &str) -> Option<(u8, bool, u8)> {
    let t = token.trim().to_ascii_lowercase();
    let (reg, scale) = match t.split_once('*') {
        Some((r, s)) => (
            r,
            match s.trim() {
                "1" => 0,
                "2" => 1,
                "4" => 2,
                "8" => 3,
                _ => return None,
            },
        ),
        None => (t.as_str(), 0),
    };
    let (reg, long) = if let Some(r) = reg.strip_suffix(".l") {
        (r, true)
    } else if let Some(r) = reg.strip_suffix(".w") {
        (r, false)
    } else {
        (reg, false)
    };
    match register(reg)? {
        Op::Dn(n) => Some((n, long, scale)),
        Op::An(n) => Some((8 + n, long, scale)),
        _ => None,
    }
}

fn disp_of(token: &str) -> Disp {
    let t = token.trim();
    let lower = t.to_ascii_lowercase();
    for (suffix, long) in [(".l", true), (".w", false)] {
        if let Some(stem) = lower.strip_suffix(suffix)
            && !stem.is_empty()
        {
            return Disp {
                expr: t[..stem.len()].trim().to_string(),
                long: Some(long),
            };
        }
    }
    Disp {
        expr: t.to_string(),
        long: None,
    }
}

type Items = (Option<Disp>, Option<Base>, Option<(u8, bool, u8)>);

/// Items between commas: an optional displacement, a base, an optional index.
fn items(list: &[&str]) -> Result<Items, String> {
    let mut bd = None;
    let mut base = None;
    let mut index = None;
    for tok in list {
        if base.is_none()
            && index.is_none()
            && let Some(b) = base_of(tok)
        {
            base = Some(b);
        } else if base.is_some()
            && index.is_none()
            && let Some(x) = index_of(tok)
        {
            index = Some(x);
        } else if base.is_none() && bd.is_none() && index_of(tok).is_none() {
            bd = Some(disp_of(tok));
        } else {
            return Err(format!("\"{tok}\" does not belong in this address"));
        }
    }
    Ok((bd, base, index))
}

/// The full-format forms of an operand; `None` when the text is something else (the 68000 parser takes it).
pub(super) fn parse_full(t: &str) -> Option<Result<Op, String>> {
    if !t.ends_with(')') {
        return None;
    }
    let open = t
        .char_indices()
        .filter(|(_, c)| *c == '(')
        .map(|(i, _)| i)
        .find(|&i| matching_paren(&t[i..]) == Some(t.len() - i - 1))?;
    let prefix = t[..open].trim();
    let inner = &t[open + 1..t.len() - 1];
    let parts = split_commas(inner);
    if inner.contains('[') {
        return Some(parse_bracket(prefix, &parts));
    }
    // `(pc)`, `(pc,xn)`: the full format with nothing else (the 68000 forms are `d(pc)` and `d(pc,xn)`)
    if prefix.is_empty()
        && matches!(parts.first().and_then(|p| base_of(p)), Some(Base::Pc))
        && (parts.len() == 1 || index_of(parts[1]).is_some())
    {
        return Some(parse_plain(prefix, &parts));
    }
    let special = parts.iter().any(|p| {
        let l = p.trim().to_ascii_lowercase();
        p.contains('*') || matches!(base_of(&l), Some(Base::ZeroAn(_) | Base::ZeroPc))
    });
    if special {
        return Some(parse_plain(prefix, &parts));
    }
    // `(bd,an,xn)`: a displacement written inside the parentheses; `(an)`, `(an,xn)` and `d(an...)` are 68000 forms
    if prefix.is_empty() && parts.len() >= 2 && base_of(parts[0]).is_none() {
        return Some(parse_plain(prefix, &parts));
    }
    None
}

fn parse_plain(prefix: &str, parts: &[&str]) -> Result<Op, String> {
    let (mut bd, base, index) = items(parts)?;
    let prefix_form = !prefix.is_empty();
    if prefix_form {
        if bd.is_some() {
            return Err("two displacements in one address".to_string());
        }
        bd = Some(disp_of(prefix));
    }
    let base = base.ok_or("an address needs a base register (an, pc, zan or zpc)")?;
    Ok(Op::Full(Box::new(FullEa {
        prefix_form,
        bd,
        base,
        index,
        indirect: None,
    })))
}

fn parse_bracket(prefix: &str, parts: &[&str]) -> Result<Op, String> {
    if !prefix.is_empty() {
        return Err("a memory indirect address has no displacement before the parenthesis".into());
    }
    let first = parts.first().copied().unwrap_or("");
    let inner = first
        .strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .ok_or("a memory indirect address starts with [ ... ]")?;
    let (bd, base, mut index) = items(&split_commas(inner))?;
    let base = base.ok_or("a memory indirect address needs a base register")?;
    let mut post = false;
    let mut od = None;
    for tok in &parts[1..] {
        if index.is_none()
            && let Some(x) = index_of(tok)
        {
            index = Some(x);
            post = true;
        } else if od.is_none() {
            od = Some(disp_of(tok));
        } else {
            return Err(format!("\"{tok}\" does not belong in this address"));
        }
    }
    Ok(Op::Full(Box::new(FullEa {
        prefix_form: false,
        bd,
        base,
        index,
        indirect: Some(Indirect { post, od }),
    })))
}

/// The register number 0-15 of a data or address register operand.
fn reg16(op: &Op) -> Option<u16> {
    match op {
        Op::Dn(n) => Some(*n as u16),
        Op::An(n) => Some(8 + *n as u16),
        _ => None,
    }
}

impl Asm<'_> {
    /// The value of a displacement and whether it is not known yet (first pass), without any side effect on the
    /// relocation lists. `rel` is relative to the extension word at `at`.
    fn disp_value(&self, d: &Disp, rel: bool, at: i64, ipc: i64) -> Result<(i64, bool), String> {
        let before = self.unresolved.replace(false);
        let r = self.deltas(&d.expr, ipc);
        let unresolved = self.unresolved.replace(before);
        let (v, _) = r?;
        Ok((if rel { self.rel32(v, at) } else { v }, unresolved))
    }

    /// Whether a displacement is a long: the source said so, or the value does not fit a word. The first pass settles
    /// it; the second keeps the choice (or reports a value that no longer fits).
    fn disp_long(&self, d: &Disp, value: i64, unresolved: bool) -> Result<bool, String> {
        let idx = self.full_seen.get();
        self.full_seen.set(idx + 1);
        let fits = (-0x8000..=0x7FFF).contains(&value);
        if !self.strict {
            let long = d.long.unwrap_or(!unresolved && !fits);
            self.full_long.borrow_mut().push(long);
            return Ok(long);
        }
        let chosen = self.full_long.borrow().get(idx).copied().unwrap_or(false);
        if let Some(want) = d.long {
            return Ok(want);
        }
        if !chosen && !fits {
            return Err(format!(
                "{value} does not fit in 16 bits: write \"{}.l\" (the size was fixed before the value was known)",
                d.expr
            ));
        }
        Ok(chosen)
    }

    /// `target - at` as a 32-bit displacement (the 68020 reaches the whole address space).
    fn rel32(&self, target: i64, at: i64) -> i64 {
        i64::from((target as u32).wrapping_sub(at as u32) as i32)
    }

    /// One displacement of a full-format address: its words and the flag bits (2 = word, 3 = long). `rel`: relative to
    /// the extension word at `at`. `sub` is the byte offset of the field inside the operand's words.
    fn full_disp(
        &self,
        d: &Disp,
        rel: bool,
        at: i64,
        ipc: i64,
        sub: u8,
    ) -> Result<(u16, Ext), String> {
        let (value, unresolved) = self.disp_value(d, rel, at, ipc)?;
        let long = self.disp_long(d, value, unresolved)?;
        let width = if long { 4 } else { 2 };
        let (v, dep) = if rel && self.opts.object {
            self.rel_field(&d.expr, ipc, at, width, sub)?
        } else if rel {
            (self.disp_value(d, true, at, ipc)?.0, false)
        } else {
            self.abs_field(&d.expr, ipc, width, sub)?
        };
        if long {
            Ok((3, Ext::L(v as u32, dep && !self.opts.object)))
        } else {
            if dep && !self.opts.object {
                return Err("an address of the program cannot go in a 16-bit displacement".into());
            }
            if self.strict && !(dep && self.opts.object) && !(-0x8000..=0x7FFF).contains(&v) {
                return Err(format!("{v} does not fit in 16 bits"));
            }
            Ok((2, Ext::W(v as u16)))
        }
    }

    /// The field and extension words of a full-format operand. `at` is the address of its extension word.
    pub(super) fn full_ea(&self, f: &FullEa, at: i64, ipc: i64) -> Result<(u16, Vec<Ext>), String> {
        self.need_model("this address mode", m68k::Model::M68020)?;
        let is_pc = matches!(f.base, Base::Pc | Base::ZeroPc);
        let field: u16 = match f.base {
            Base::An(n) | Base::ZeroAn(n) => 0x30 | n as u16,
            Base::Pc | Base::ZeroPc => 0x3B,
        };
        let xn = f
            .index
            .map(|(r, long, s)| ((r as u16) << 12) | ((long as u16) << 11) | ((s as u16) << 9));
        // the brief format: `d(an,xn*s)`
        if f.prefix_form && f.indirect.is_none() && matches!(f.base, Base::An(_) | Base::Pc) {
            let (Some(xn), Some(bd)) = (xn, &f.bd) else {
                return Err("a displacement and an index register are needed".to_string());
            };
            let disp = if matches!(f.base, Base::Pc) {
                let (d, dep) = self.rel_field(&bd.expr, ipc, at, 1, 1)?;
                if dep {
                    return Ok((field, vec![Ext::W(xn)]));
                }
                d
            } else {
                let (v, r) = self.abs_field(&bd.expr, ipc, 1, 1)?;
                if r && self.opts.object {
                    return Ok((field, vec![Ext::W(xn | (v as u8 as u16))]));
                }
                if r {
                    return Err("an address of the program cannot go in a displacement".into());
                }
                v
            };
            if self.strict && !(-128..=127).contains(&disp) {
                return Err(format!(
                    "displacement {disp} does not fit in 8 bits: write it inside the parentheses for the long form"
                ));
            }
            return Ok((field, vec![Ext::W(xn | (disp as u8 as u16))]));
        }
        let mut word = 0x0100u16 | xn.unwrap_or(0x40);
        if matches!(f.base, Base::ZeroAn(_) | Base::ZeroPc) {
            word |= 0x80;
        }
        let mut ext: Vec<Ext> = vec![Ext::W(0)];
        let mut sub = 2u8;
        match &f.bd {
            None => word |= 1 << 4,
            Some(d) => {
                let (size, e) = self.full_disp(d, matches!(f.base, Base::Pc), at, ipc, sub)?;
                word |= size << 4;
                sub += if size == 3 { 4 } else { 2 };
                ext.push(e);
            }
        }
        let mut iis = 0u16;
        if let Some(ind) = &f.indirect {
            if ind.post && f.index.is_none() {
                return Err("a post-indexed address needs an index register".to_string());
            }
            iis = if ind.post { 4 } else { 0 };
            match &ind.od {
                None => iis |= 1,
                Some(d) => {
                    let (size, e) = self.full_disp(d, false, at, ipc, sub)?;
                    iis |= size;
                    ext.push(e);
                }
            }
        }
        let _ = is_pc;
        ext[0] = Ext::W(word | iis);
        Ok((field, ext))
    }

    /// An operand `dh:dl` (or `dr:dq`).
    fn pair(text: &str) -> Option<(u16, u16)> {
        let (a, b) = text.split_once(':')?;
        match (register(a)?, register(b)?) {
            (Op::Dn(a), Op::Dn(b)) => Some((a as u16, b as u16)),
            _ => None,
        }
    }

    /// `ea{offset:width}`: the effective address text, and the offset and width bits of the extension word.
    fn field_spec(&self, text: &str, pc: i64) -> Result<(String, u16), String> {
        let open = text
            .rfind('{')
            .filter(|_| text.ends_with('}'))
            .ok_or("a bit field operand is ea{offset:width}")?;
        let ea = text[..open].trim().to_string();
        let (off, wid) = text[open + 1..text.len() - 1]
            .split_once(':')
            .ok_or("a bit field operand is ea{offset:width}")?;
        let off_bits = match register(off) {
            Some(Op::Dn(n)) => 0x800 | ((n as u16) << 6),
            Some(_) => return Err("the offset is a data register or a number".to_string()),
            None => {
                let v = self.number(off.trim(), pc)?;
                if !(0..=31).contains(&v) {
                    return Err(format!("the bit offset {v} is not 0-31"));
                }
                (v as u16) << 6
            }
        };
        let wid_bits = match register(wid) {
            Some(Op::Dn(n)) => 0x20 | n as u16,
            Some(_) => return Err("the width is a data register or a number".to_string()),
            None => {
                let v = self.number(wid.trim(), pc)?;
                if !(1..=32).contains(&v) {
                    return Err(format!("the bit field width {v} is not 1-32"));
                }
                (v as u16) & 31
            }
        };
        Ok((ea, off_bits | wid_bits))
    }

    /// The 68020 instructions; `None` when `mn` is not one of them (or not in the form that is).
    pub(super) fn instruction_020(
        &mut self,
        mn: &str,
        sz: Option<Sz>,
        ops: &[Op],
        raw: &[&str],
        pc: i64,
    ) -> Option<Result<Insn, String>> {
        let need = |n: usize| -> Result<(), String> {
            if ops.len() == n {
                Ok(())
            } else {
                Err(format!("{mn} takes {n} operands"))
            }
        };
        let long = sz == Some(Sz::L);
        let r: Result<Insn, String> = (|| match mn {
            "cas" => {
                need(3)?;
                let (Op::Dn(dc), Op::Dn(du)) = (&ops[0], &ops[1]) else {
                    return Err("cas takes dc,du,ea".to_string());
                };
                let s = sz.unwrap_or(Sz::W);
                let n = s.bits() + 1;
                let ext = ((*du as u16) << 6) | *dc as u16;
                Ok(with_ea(ops[2].clone(), s, move |f| 0x08C0 | (n << 9) | f)
                    .with_leading_word(ext))
            }
            "cas2" => {
                need(3)?;
                let s = match sz {
                    Some(Sz::L) => Sz::L,
                    Some(Sz::W) | None => Sz::W,
                    Some(Sz::B) => return Err("cas2 is .w or .l".to_string()),
                };
                let (c, u) = (
                    Self::pair(raw[0]).ok_or("cas2 takes dc1:dc2,du1:du2,(rn1):(rn2)")?,
                    Self::pair(raw[1]).ok_or("cas2 takes dc1:dc2,du1:du2,(rn1):(rn2)")?,
                );
                let (r1, r2) = raw[2]
                    .split_once(':')
                    .ok_or("cas2 takes dc1:dc2,du1:du2,(rn1):(rn2)")?;
                let reg = |t: &str| {
                    let t = t.trim();
                    t.strip_prefix('(')
                        .and_then(|r| r.strip_suffix(')'))
                        .and_then(|r| reg16(&register(r)?))
                        .ok_or("cas2 takes dc1:dc2,du1:du2,(rn1):(rn2)")
                };
                let (e1, e2) = (
                    (reg(r1)? << 12) | (u.0 << 6) | c.0,
                    (reg(r2)? << 12) | (u.1 << 6) | c.1,
                );
                let op = if s == Sz::L { 0x0EFC } else { 0x0CFC };
                Ok(Insn {
                    parts: vec![Part::Word(e1), Part::Word(e2)],
                    opcode: Box::new(move |_| op),
                })
            }
            "chk2" | "cmp2" => {
                need(2)?;
                let rn = reg16(&ops[1]).ok_or(format!("{mn} takes ea,rn"))?;
                let s = sz.unwrap_or(Sz::W);
                let ext = (rn << 12) | if mn == "chk2" { 0x800 } else { 0 };
                Ok(
                    with_ea(ops[0].clone(), s, move |f| 0x00C0 | (s.bits() << 9) | f)
                        .with_leading_word(ext),
                )
            }
            "pack" | "unpk" => {
                need(3)?;
                let Op::Imm(adj) = &ops[2] else {
                    return Err(format!("{mn} takes dx,dy,#adjustment"));
                };
                let (src, dst, mem) = match (&ops[0], &ops[1]) {
                    (Op::Dn(a), Op::Dn(b)) => (*a, *b, 0),
                    (Op::Pre(a), Op::Pre(b)) => (*a, *b, 8),
                    _ => {
                        return Err(format!(
                            "{mn} takes dx,dy,#adjustment or -(ax),-(ay),#adjustment"
                        ));
                    }
                };
                let v = self.number(adj, pc)?;
                if !(-0x8000..=0xFFFF).contains(&v) {
                    return Err(format!("the adjustment {v} does not fit in 16 bits"));
                }
                let base: u16 = if mn == "pack" { 0x8140 } else { 0x8180 };
                let op = base | ((dst as u16) << 9) | mem | src as u16;
                Ok(Insn {
                    parts: vec![Part::Word(v as u16)],
                    opcode: Box::new(move |_| op),
                })
            }
            "bftst" | "bfextu" | "bfchg" | "bfexts" | "bfclr" | "bfffo" | "bfset" | "bfins" => {
                let k = [
                    "bftst", "bfextu", "bfchg", "bfexts", "bfclr", "bfffo", "bfset", "bfins",
                ]
                .iter()
                .position(|n| *n == mn)
                .unwrap() as u16;
                let (field_text, dn) = match mn {
                    "bfextu" | "bfexts" | "bfffo" => {
                        need(2)?;
                        let Op::Dn(d) = &ops[1] else {
                            return Err(format!("{mn} takes ea{{offset:width}},dn"));
                        };
                        (raw[0], *d as u16)
                    }
                    "bfins" => {
                        need(2)?;
                        let Op::Dn(d) = &ops[0] else {
                            return Err("bfins takes dn,ea{offset:width}".to_string());
                        };
                        (raw[1], *d as u16)
                    }
                    _ => {
                        need(1)?;
                        (raw[0], 0)
                    }
                };
                let (ea_text, bits) = self.field_spec(field_text, pc)?;
                let ea = parse_op(&ea_text)?;
                let ext = (dn << 12) | bits;
                Ok(with_ea(ea, Sz::B, move |f| 0xE8C0 | (k << 8) | f).with_leading_word(ext))
            }
            "mulu" | "muls" | "divu" | "divs" | "divul" | "divsl" if long || mn.ends_with('l') => {
                need(2)?;
                let signed = if mn == "muls" || mn == "divs" || mn == "divsl" {
                    0x800
                } else {
                    0
                };
                let is_div = mn.starts_with("div");
                let (a, b) = match &ops[1] {
                    Op::Dn(d) => (None, *d as u16),
                    _ => {
                        let (x, y) =
                            Self::pair(raw[1]).ok_or(format!("{mn} takes ea,dn or ea,dh:dl"))?;
                        (Some(x), y)
                    }
                };
                let ext = if is_div {
                    match (mn, a) {
                        ("divul" | "divsl", Some(r)) => (b << 12) | r | signed,
                        ("divul" | "divsl", None) => {
                            return Err(format!("{mn} takes ea,dr:dq"));
                        }
                        (_, Some(r)) => (b << 12) | r | signed | 0x400,
                        (_, None) => (b << 12) | b | signed,
                    }
                } else {
                    match a {
                        Some(h) => (b << 12) | h | signed | 0x400,
                        None => (b << 12) | signed,
                    }
                };
                let base: u16 = if is_div { 0x4C40 } else { 0x4C00 };
                Ok(with_ea(ops[0].clone(), Sz::L, move |f| base | f).with_leading_word(ext))
            }
            "extb" => {
                need(1)?;
                let Op::Dn(d) = &ops[0] else {
                    return Err("extb takes a data register".to_string());
                };
                Ok(fixed(0x49C0 | *d as u16))
            }
            "link" if long => {
                need(2)?;
                let (Op::An(a), Op::Imm(e)) = (&ops[0], &ops[1]) else {
                    return Err("link.l takes an,#displacement".to_string());
                };
                let v = self.number(e, pc)?;
                let a = *a as u16;
                Ok(Insn {
                    parts: vec![Part::Word((v >> 16) as u16), Part::Word(v as u16)],
                    opcode: Box::new(move |_| 0x4808 | a),
                })
            }
            "chk" if long => {
                need(2)?;
                let Op::Dn(d) = &ops[1] else {
                    return Err("chk takes ea,dn".to_string());
                };
                let d = *d as u16;
                Ok(with_ea(ops[0].clone(), Sz::L, move |f| {
                    0x4100 | (d << 9) | f
                }))
            }
            _ => {
                if let Some(cc) = mn
                    .strip_prefix("trap")
                    .filter(|c| !c.is_empty())
                    .and_then(condition)
                {
                    return match (sz, ops.len()) {
                        (None, 0) => Ok(fixed(0x50FC | (cc << 8))),
                        (Some(Sz::W), 1) | (Some(Sz::L), 1) => {
                            let Op::Imm(e) = &ops[0] else {
                                return Err(format!("{mn} takes #value"));
                            };
                            let v = self.number(e, pc)?;
                            if long {
                                Ok(Insn {
                                    parts: vec![Part::Word((v >> 16) as u16), Part::Word(v as u16)],
                                    opcode: Box::new(move |_| 0x50FB | (cc << 8)),
                                })
                            } else {
                                Ok(Insn {
                                    parts: vec![Part::Word(v as u16)],
                                    opcode: Box::new(move |_| 0x50FA | (cc << 8)),
                                })
                            }
                        }
                        _ => Err(format!("{mn} takes no operand, or .w or .l and #value")),
                    };
                }
                if long
                    && let Some(cc) = mn.strip_prefix('b').and_then(|c| match c {
                        "ra" => Some(0),
                        "sr" => Some(1),
                        _ => condition(c).filter(|&cc| cc > 1),
                    })
                {
                    need(1)?;
                    let target = match &ops[0] {
                        Op::Bare(e) | Op::AbsL(e) => e.clone(),
                        _ => return Err("a branch takes a label or an address".to_string()),
                    };
                    if self.opts.object {
                        return Err("a long branch is not supported in an object yet".to_string());
                    }
                    let (t1, t2) = (target.clone(), target);
                    return Ok(Insn {
                        parts: vec![
                            Part::WordFrom(Box::new(move |a, at| a.long_branch(&t1, at, pc, true))),
                            Part::WordFrom(Box::new(move |a, at| {
                                a.long_branch(&t2, at, pc, false)
                            })),
                        ],
                        opcode: Box::new(move |_| 0x60FF | (cc << 8)),
                    });
                }
                Err(String::new())
            }
        })();
        match r {
            Err(e) if e.is_empty() => None,
            other => Some(other),
        }
    }

    /// One word of a 32-bit branch displacement (from the address of the word after the opcode).
    pub(super) fn long_branch(
        &self,
        target: &str,
        _at: i64,
        ipc: i64,
        high: bool,
    ) -> Result<u16, String> {
        let before = self.unresolved.replace(false);
        let t = self.raw_number(target, ipc);
        let unresolved = self.unresolved.replace(before);
        let t = t?;
        if unresolved && !self.strict {
            return Ok(0);
        }
        let disp = (t as u32).wrapping_sub((ipc + 2) as u32);
        Ok(if high {
            (disp >> 16) as u16
        } else {
            disp as u16
        })
    }
}
