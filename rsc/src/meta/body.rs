//! One IR body as a blob.
//!
//! ```text
//! body    = func file arg_count span nlocals nblocks local* block* nfrees (ty callee)*
//! local   = ty flags [name] span          flags: kind | mutable << 2 | named << 3
//! block   = nstmts stmt* term
//! stmt    = tag payload span              tag < 32: Assign, with the rvalue's tag
//! place   = head [nproj-1 proj*]          head: local << 1 | (has projections)
//! proj    = n << 3 | tag  [more]
//! operand = x << 2 | tag  [more]          Copy/Move: x = place head; Const: x = kind
//! span    = lo - previous lo (signed), hi - lo (signed)
//! ```
//!
//! Every number is a LEB128 varint (signed ones zigzagged); ids are the
//! writer's, mapped through a [`Remap`] when read. The first span of a
//! body is relative to 0.

use alloc::vec::Vec;

use super::leb::{self, bad, Rd};
use super::{Error, Remap, R};
use crate::ir::*;
use crate::syntax::ast::Sp;
use crate::ty::TyId;

const BINOPS: [BinOp; 17] = [
    BinOp::Add,
    BinOp::Sub,
    BinOp::Mul,
    BinOp::Div,
    BinOp::Rem,
    BinOp::BitXor,
    BinOp::BitAnd,
    BinOp::BitOr,
    BinOp::Shl,
    BinOp::Shr,
    BinOp::Eq,
    BinOp::Ne,
    BinOp::Lt,
    BinOp::Le,
    BinOp::Gt,
    BinOp::Ge,
    BinOp::Offset,
];
const CASTS: [CastKind; 7] =
    [CastKind::IntToInt, CastKind::IntToFloat, CastKind::FloatToInt, CastKind::FloatToFloat, CastKind::Unsize, CastKind::FnToPtr, CastKind::PtrToPtr];
const BORROWS: [BorrowKind; 4] = [BorrowKind::Shared, BorrowKind::Mut, BorrowKind::TwoPhaseMut, BorrowKind::Fake];
const KINDS: [LocalKind; 4] = [LocalKind::ReturnPlace, LocalKind::Arg, LocalKind::User, LocalKind::Temp];

fn binop(b: BinOp) -> u8 {
    BINOPS.iter().position(|&x| x == b).unwrap_or(0) as u8
}
fn borrow(b: BorrowKind) -> u8 {
    BORROWS.iter().position(|&x| x == b).unwrap_or(0) as u8
}

// rvalue tags (an Assign's statement tag)
const RV_USE: u8 = 0;
const RV_REF: u8 = 1; // + borrow kind: 1..=4
const RV_REPEAT: u8 = 5;
const RV_BIN: u8 = 6;
const RV_CHECKED: u8 = 7;
const RV_NOT: u8 = 8;
const RV_NEG: u8 = 9;
const RV_CAST: u8 = 10;
const RV_TUPLE: u8 = 11;
const RV_ARRAY: u8 = 12;
const RV_ADT: u8 = 13;
const RV_DISCR: u8 = 14;
const RV_LEN: u8 = 15;
const RV_SUBSLICE: u8 = 16; // + borrow kind: 16..=19
const RV_SIZEOF: u8 = 20;
const RV_ALIGNOF: u8 = 21;
const RV_FATPTR: u8 = 22;
const RV_CLOSURE: u8 = 23;
const RV_REF_UNIQUE: u8 = 24;
const RV_ISCOPY: u8 = 25;
const RV_NEEDSDROP: u8 = 26;
const RV_ISSIZED: u8 = 27;
const RV_ELEMSIZE: u8 = 28;
// other statements
const ST_LIVE: u8 = 32;
const ST_DEAD: u8 = 33;
const ST_SETDISCR: u8 = 34;
const ST_FAKEREAD: u8 = 35;
const ST_ASCRIBE: u8 = 36;
const ST_NOP: u8 = 37;
const ST_ASCRIBE_CALL: u8 = 38;
const ST_ASCRIBE_PLACE: u8 = 39;
// terminators
const T_GOTO: u8 = 0;
const T_SWITCH: u8 = 1;
const T_RETURN: u8 = 2;
const T_UNREACHABLE: u8 = 3;
const T_CALL: u8 = 4;
const T_CALL_DIVERGES: u8 = 5;
const T_ASSERT: u8 = 6; // + expected: 6, 7
const T_DROP: u8 = 8;
const T_FALSE_EDGE: u8 = 9;

/// Append `b` to `out`.
pub fn encode_body(b: &Body, out: &mut Vec<u8>) {
    let mut e = Enc { out, lo: 0 };
    e.u(b.func.0 as u64);
    e.u(b.file.0 as u64);
    e.u(b.arg_count as u64);
    e.span(b.span);
    e.u(b.locals.len() as u64);
    e.u(b.blocks.len() as u64);
    for l in &b.locals {
        e.u(l.ty.0 as u64);
        let k = KINDS.iter().position(|&x| x == l.kind).unwrap_or(0) as u8;
        e.byte(k | (l.mutable as u8) << 2 | (l.name.is_some() as u8) << 3);
        if let Some(s) = l.name {
            e.u(s.index() as u64);
        }
        e.span(l.span);
    }
    for bl in &b.blocks {
        e.u(bl.stmts.len() as u64);
        for s in &bl.stmts {
            e.stmt(&s.kind);
            e.span(s.span);
        }
        e.term(&bl.term.kind);
        e.span(bl.term.span);
    }
    e.u(b.box_frees.len() as u64);
    for (t, c) in &b.box_frees {
        e.u(t.0 as u64);
        e.callee(c);
    }
}

struct Enc<'a> {
    out: &'a mut Vec<u8>,
    /// the previous span's lo
    lo: u32,
}

impl Enc<'_> {
    fn u(&mut self, v: u64) {
        leb::u(self.out, v)
    }
    fn byte(&mut self, x: u8) {
        self.out.push(x)
    }
    fn span(&mut self, s: Sp) {
        leb::i(self.out, s.lo as i64 - self.lo as i64);
        leb::i(self.out, s.hi as i64 - s.lo as i64);
        self.lo = s.lo;
    }
    fn callee(&mut self, func: &Callee) {
        match func {
            Callee::Fn(f) => self.u((f.0 as u64) << 2),
            Callee::Ptr(o) => {
                self.u(1);
                self.op(o);
            }
            Callee::Generic(f, ts) | Callee::Trait(f, ts) => {
                self.u((f.0 as u64) << 2 | if matches!(func, Callee::Generic(..)) { 2 } else { 3 });
                self.tys(ts);
            }
            // (Ptr is 1 itself)
            Callee::Virtual(k, f) => {
                self.u((f.0 as u64 + 1) << 2 | 1);
                self.u(*k as u64);
            }
        }
    }
    fn tys(&mut self, ts: &[TyId]) {
        self.u(ts.len() as u64);
        for t in ts {
            self.u(t.0 as u64);
        }
    }
    fn head(p: &Place) -> u64 {
        (p.local.0 as u64) << 1 | !p.proj.is_empty() as u64
    }
    fn tail(&mut self, p: &Place) {
        if p.proj.is_empty() {
            return;
        }
        self.u(p.proj.len() as u64 - 1);
        for pr in &p.proj {
            match *pr {
                Proj::Deref => self.u(0),
                Proj::Field(n) => self.u((n as u64) << 3 | 1),
                Proj::Index(l) => self.u((l.0 as u64) << 3 | 2),
                Proj::Downcast(n) => self.u((n as u64) << 3 | 3),
                Proj::ConstIndex { offset, min_length, from_end } => {
                    self.u((offset as u64) << 3 | 4 | from_end as u64);
                    self.u(min_length as u64);
                }
                Proj::Subslice { from, to, from_end } => {
                    self.u((from as u64) << 3 | 6 | from_end as u64);
                    self.u(to as u64);
                }
            }
        }
    }
    fn place(&mut self, p: &Place) {
        self.u(Self::head(p));
        self.tail(p);
    }
    fn op(&mut self, o: &Operand) {
        match o {
            Operand::Copy(p) | Operand::Move(p) => {
                self.u(Self::head(p) << 2 | matches!(o, Operand::Move(_)) as u64);
                self.tail(p);
            }
            Operand::Const(c) => {
                let (k, x) = match c.kind {
                    ConstKind::Int(v) => (0, v),
                    ConstKind::Float(v) => (1, v),
                    ConstKind::Zst => (2, 0),
                    ConstKind::Str(d) => (3, d.0 as u64),
                    ConstKind::DataAddr(d) => (4, d.0 as u64),
                    ConstKind::FnAddr(f) => (5, f.0 as u64),
                    ConstKind::GenericFnAddr(f, _) => (6, f.0 as u64),
                    ConstKind::Vtable(t, _) => (7, t.0 as u64),
                };
                self.u(k << 2 | 2);
                self.u(c.ty.0 as u64);
                if k != 2 {
                    self.u(x);
                }
                if let ConstKind::GenericFnAddr(_, ts) = &c.kind {
                    self.tys(ts);
                }
                if let ConstKind::Vtable(_, d) = c.kind {
                    self.u(d.0 as u64);
                }
            }
        }
    }
    fn ops(&mut self, os: &[Operand]) {
        self.u(os.len() as u64);
        for o in os {
            self.op(o);
        }
    }
    fn stmt(&mut self, k: &StmtKind) {
        match k {
            StmtKind::Assign(p, rv) => {
                match rv {
                    Rvalue::Use(_) => self.byte(RV_USE),
                    Rvalue::Ref(BorrowKind::Unique, _) => self.byte(RV_REF_UNIQUE),
                    Rvalue::Ref(bk, _) => self.byte(RV_REF + borrow(*bk)),
                    Rvalue::Repeat(..) => self.byte(RV_REPEAT),
                    Rvalue::BinOp(..) => self.byte(RV_BIN),
                    Rvalue::CheckedBinOp(..) => self.byte(RV_CHECKED),
                    Rvalue::UnOp(UnOp::Not, _) => self.byte(RV_NOT),
                    Rvalue::UnOp(UnOp::Neg, _) => self.byte(RV_NEG),
                    Rvalue::Cast(..) => self.byte(RV_CAST),
                    Rvalue::Aggregate(AggKind::Tuple, _) => self.byte(RV_TUPLE),
                    Rvalue::Aggregate(AggKind::Array(_), _) => self.byte(RV_ARRAY),
                    Rvalue::Aggregate(AggKind::Adt(..), _) => self.byte(RV_ADT),
                    Rvalue::Discriminant(_) => self.byte(RV_DISCR),
                    Rvalue::Len(_) => self.byte(RV_LEN),
                    Rvalue::Subslice(bk, ..) => self.byte(RV_SUBSLICE + borrow(*bk)),
                    Rvalue::NullaryOp(NullOp::SizeOf, _) => self.byte(RV_SIZEOF),
                    Rvalue::NullaryOp(NullOp::AlignOf, _) => self.byte(RV_ALIGNOF),
                    Rvalue::NullaryOp(NullOp::IsCopy, _) => self.byte(RV_ISCOPY),
                    Rvalue::NullaryOp(NullOp::NeedsDrop, _) => self.byte(RV_NEEDSDROP),
                    Rvalue::NullaryOp(NullOp::IsSized, _) => self.byte(RV_ISSIZED),
                    Rvalue::NullaryOp(NullOp::ElemSize, _) => self.byte(RV_ELEMSIZE),
                    Rvalue::Aggregate(AggKind::FatPtr(_), _) => self.byte(RV_FATPTR),
                    Rvalue::Aggregate(AggKind::Closure(..), _) => self.byte(RV_CLOSURE),
                }
                self.place(p);
                match rv {
                    Rvalue::Use(o) | Rvalue::UnOp(_, o) => self.op(o),
                    Rvalue::Ref(_, q) | Rvalue::Discriminant(q) | Rvalue::Len(q) => self.place(q),
                    Rvalue::Repeat(o, n) => {
                        self.op(o);
                        self.u(*n as u64);
                    }
                    Rvalue::BinOp(b, x, y) | Rvalue::CheckedBinOp(b, x, y) => {
                        self.byte(binop(*b));
                        self.op(x);
                        self.op(y);
                    }
                    Rvalue::Cast(c, o, t) => {
                        self.byte(CASTS.iter().position(|x| x == c).unwrap_or(0) as u8);
                        self.op(o);
                        self.u(t.0 as u64);
                    }
                    Rvalue::NullaryOp(_, t) => self.u(t.0 as u64),
                    Rvalue::Aggregate(a, os) => {
                        match a {
                            AggKind::Tuple => {}
                            AggKind::Array(t) | AggKind::FatPtr(t) => self.u(t.0 as u64),
                            AggKind::Adt(d, v, ts) => {
                                self.u(d.0 as u64);
                                self.u(*v as u64);
                                self.tys(ts);
                            }
                            // the writer's ClosureId (`.rmeta`'s closure
                            // table, through Remap::closure)
                            AggKind::Closure(c, ts) => {
                                self.u(c.0 as u64);
                                self.tys(ts);
                            }
                        }
                        self.ops(os);
                    }
                    Rvalue::Subslice(_, q, a, b) => {
                        self.place(q);
                        self.op(a);
                        self.op(b);
                    }
                }
            }
            StmtKind::StorageLive(l) | StmtKind::StorageDead(l) => {
                self.byte(if matches!(k, StmtKind::StorageLive(_)) { ST_LIVE } else { ST_DEAD });
                self.u(l.0 as u64);
            }
            StmtKind::SetDiscriminant(p, v) => {
                self.byte(ST_SETDISCR);
                self.place(p);
                self.u(*v as u64);
            }
            StmtKind::FakeRead(p) => {
                self.byte(ST_FAKEREAD);
                self.place(p);
            }
            StmtKind::Ascribe(l, rs) => {
                self.byte(ST_ASCRIBE);
                self.u(l.0 as u64);
                self.u(rs.len() as u64);
                for &r in rs {
                    // u32::MAX ("none") is common: one byte, as 0
                    self.u(r.wrapping_add(1) as u64);
                }
            }
            StmtKind::AscribePlace(p, rs) => {
                self.byte(ST_ASCRIBE_PLACE);
                self.place(p);
                self.regions(rs);
            }
            StmtKind::AscribeCall { lts, targs } => {
                self.byte(ST_ASCRIBE_CALL);
                self.regions(lts);
                self.u(targs.len() as u64);
                for t in targs {
                    self.regions(t);
                }
            }
            StmtKind::Nop => self.byte(ST_NOP),
        }
    }
    /// Regions in Ascribe's encoding: u32::MAX ("none") as 0, one byte.
    fn regions(&mut self, rs: &[u32]) {
        self.u(rs.len() as u64);
        for &r in rs {
            self.u(r.wrapping_add(1) as u64);
        }
    }
    fn term(&mut self, k: &TermKind) {
        match k {
            TermKind::Goto(b) => {
                self.byte(T_GOTO);
                self.u(b.0 as u64);
            }
            TermKind::FalseEdge { real, imaginary } => {
                self.byte(T_FALSE_EDGE);
                self.u(real.0 as u64);
                self.u(imaginary.0 as u64);
            }
            TermKind::SwitchInt { discr, targets, otherwise } => {
                self.byte(T_SWITCH);
                self.op(discr);
                self.u(targets.len() as u64);
                for &(v, b) in targets {
                    self.u(v);
                    self.u(b.0 as u64);
                }
                self.u(otherwise.0 as u64);
            }
            TermKind::Return => self.byte(T_RETURN),
            TermKind::Unreachable => self.byte(T_UNREACHABLE),
            TermKind::Call { func, args, dest, target } => {
                self.byte(if target.is_some() { T_CALL } else { T_CALL_DIVERGES });
                self.callee(func);
                self.ops(args);
                self.place(dest);
                if let Some(b) = target {
                    self.u(b.0 as u64);
                }
            }
            TermKind::Assert { cond, expected, msg, target } => {
                self.byte(T_ASSERT + *expected as u8);
                self.op(cond);
                match msg {
                    AssertKind::Bounds { len, index } => {
                        self.byte(0);
                        self.op(len);
                        self.op(index);
                    }
                    AssertKind::Overflow(b) => {
                        self.byte(1);
                        self.byte(binop(*b));
                    }
                    AssertKind::OverflowNeg => self.byte(2),
                    AssertKind::DivByZero => self.byte(3),
                    AssertKind::RemByZero => self.byte(4),
                }
                self.u(target.0 as u64);
            }
            TermKind::Drop { place, target } => {
                self.byte(T_DROP);
                self.place(place);
                self.u(target.0 as u64);
            }
        }
    }
}

/// Read a body written by [`encode_body`], its ids through `m`. The whole
/// of `blob` must be the one body.
pub fn decode_body(blob: &[u8], m: &Remap) -> R<Body> {
    let mut d = Dec { r: Rd::new(blob), m, lo: 0 };
    let func = m.func(d.r.u32()?)?;
    let file = m.file(d.r.u32()?)?;
    let arg_count = d.r.u32()?;
    let span = d.span()?;
    let nl = d.r.count()?;
    let nb = d.r.count()?;
    let mut locals = Vec::with_capacity(nl);
    for _ in 0..nl {
        let ty = m.ty(d.r.u32()?)?;
        let f = d.r.byte()?;
        let name = if f & 8 != 0 { Some(m.sym(d.r.u32()?)?) } else { None };
        let span = d.span()?;
        if f >> 4 != 0 {
            return Err(bad(Error::Corrupt));
        }
        locals.push(LocalDecl { ty, kind: KINDS[(f & 3) as usize], mutable: f & 4 != 0, name, span });
    }
    let mut blocks = Vec::with_capacity(nb);
    for _ in 0..nb {
        let ns = d.r.count()?;
        let mut stmts = Vec::with_capacity(ns);
        for _ in 0..ns {
            let kind = d.stmt()?;
            stmts.push(Stmt { kind, span: d.span()? });
        }
        let kind = d.term()?;
        blocks.push(Block { stmts, term: Terminator { kind, span: d.span()? } });
    }
    let nf = d.r.count()?;
    let mut box_frees = Vec::with_capacity(nf);
    for _ in 0..nf {
        let t = d.ty()?;
        box_frees.push((t, d.callee()?));
    }
    if !d.r.at_end() {
        return Err(bad(Error::Corrupt));
    }
    Ok(Body { func, file, span, arg_count, locals, blocks, box_frees })
}

struct Dec<'a, 'm> {
    r: Rd<'a>,
    m: &'m Remap,
    lo: u32,
}

impl Dec<'_, '_> {
    fn span(&mut self) -> R<Sp> {
        let lo = self.lo as i64 + self.r.i()?;
        let hi = lo + self.r.i()?;
        if !(0..=u32::MAX as i64).contains(&lo) || !(0..=u32::MAX as i64).contains(&hi) {
            return Err(bad(Error::Corrupt));
        }
        self.lo = lo as u32;
        Ok(Sp { lo: lo as u32, hi: hi as u32 })
    }
    fn ty(&mut self) -> R<TyId> {
        let i = self.r.u32()?;
        self.m.ty(i)
    }
    fn callee(&mut self) -> R<Callee> {
        let x = self.r.u()?;
        let f = || Self::small(x >> 2);
        Ok(match x & 3 {
            0 => Callee::Fn(self.m.func(f()?)?),
            1 if x == 1 => Callee::Ptr(self.op()?),
            1 => {
                let f = self.m.func(Self::small((x >> 2) - 1)?)?;
                Callee::Virtual(Self::small(self.r.u()?)?, f)
            }
            2 => {
                let g = self.m.func(f()?)?;
                Callee::Generic(g, self.tys()?)
            }
            3 => {
                let g = self.m.func(f()?)?;
                Callee::Trait(g, self.tys()?)
            }
            _ => return Err(bad(Error::Corrupt)),
        })
    }
    fn tys(&mut self) -> R<Vec<TyId>> {
        let n = self.r.count()?;
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(self.ty()?);
        }
        Ok(v)
    }
    fn u32(&mut self) -> R<u32> {
        self.r.u32()
    }
    fn bb(&mut self) -> R<Bb> {
        Ok(Bb(self.r.u32()?))
    }
    fn small(x: u64) -> R<u32> {
        u32::try_from(x).map_err(|_| bad(Error::OutOfRange))
    }
    fn place_from(&mut self, head: u64) -> R<Place> {
        let local = Local(Self::small(head >> 1)?);
        let mut proj = Vec::new();
        if head & 1 != 0 {
            let n = self.r.count()? + 1;
            proj.reserve_exact(n);
            for _ in 0..n {
                let x = self.r.u()?;
                let v = Self::small(x >> 3)?;
                proj.push(match x & 7 {
                    0 => Proj::Deref,
                    1 => Proj::Field(v),
                    2 => Proj::Index(Local(v)),
                    3 => Proj::Downcast(v),
                    4 | 5 => Proj::ConstIndex { offset: v, min_length: self.u32()?, from_end: x & 1 != 0 },
                    _ => Proj::Subslice { from: v, to: self.u32()?, from_end: x & 1 != 0 },
                });
            }
        }
        Ok(Place { local, proj })
    }
    fn place(&mut self) -> R<Place> {
        let h = self.r.u()?;
        self.place_from(h)
    }
    fn op(&mut self) -> R<Operand> {
        let x = self.r.u()?;
        match x & 3 {
            0 => Ok(Operand::Copy(self.place_from(x >> 2)?)),
            1 => Ok(Operand::Move(self.place_from(x >> 2)?)),
            2 => {
                let ty = self.ty()?;
                let k = x >> 2;
                let v = if k != 2 { self.r.u()? } else { 0 };
                let kind = match k {
                    0 => ConstKind::Int(v),
                    1 => ConstKind::Float(v),
                    2 => ConstKind::Zst,
                    3 => ConstKind::Str(self.m.data(Self::small(v)?)?),
                    4 => ConstKind::DataAddr(self.m.data(Self::small(v)?)?),
                    5 => ConstKind::FnAddr(self.m.func(Self::small(v)?)?),
                    6 => {
                        let f = self.m.func(Self::small(v)?)?;
                        ConstKind::GenericFnAddr(f, self.tys()?)
                    }
                    7 => ConstKind::Vtable(self.m.ty(Self::small(v)?)?, self.ty()?),
                    _ => return Err(bad(Error::Corrupt)),
                };
                Ok(Operand::Const(Const { ty, kind }))
            }
            _ => Err(bad(Error::Corrupt)),
        }
    }
    fn ops(&mut self) -> R<Vec<Operand>> {
        let n = self.r.count()?;
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(self.op()?);
        }
        Ok(v)
    }
    fn binop(&mut self) -> R<BinOp> {
        BINOPS.get(self.r.byte()? as usize).copied().ok_or_else(|| bad(Error::Corrupt))
    }
    fn regions(&mut self) -> R<Vec<u32>> {
        let n = self.r.count()?;
        let mut rs = Vec::with_capacity(n);
        for _ in 0..n {
            rs.push(self.u32()?.wrapping_sub(1));
        }
        Ok(rs)
    }
    fn stmt(&mut self) -> R<StmtKind> {
        let t = self.r.byte()?;
        Ok(match t {
            ST_LIVE => StmtKind::StorageLive(Local(self.u32()?)),
            ST_DEAD => StmtKind::StorageDead(Local(self.u32()?)),
            ST_SETDISCR => {
                let p = self.place()?;
                StmtKind::SetDiscriminant(p, self.u32()?)
            }
            ST_FAKEREAD => StmtKind::FakeRead(self.place()?),
            ST_ASCRIBE => {
                let l = Local(self.u32()?);
                let n = self.r.count()?;
                let mut rs = Vec::with_capacity(n);
                for _ in 0..n {
                    rs.push(self.u32()?.wrapping_sub(1));
                }
                StmtKind::Ascribe(l, rs)
            }
            ST_ASCRIBE_PLACE => {
                let p = self.place()?;
                StmtKind::AscribePlace(p, self.regions()?)
            }
            ST_ASCRIBE_CALL => {
                let lts = self.regions()?;
                let n = self.r.count()?;
                let mut targs = Vec::with_capacity(n);
                for _ in 0..n {
                    targs.push(self.regions()?);
                }
                StmtKind::AscribeCall { lts, targs }
            }
            ST_NOP => StmtKind::Nop,
            0..=RV_ELEMSIZE => {
                let p = self.place()?;
                let rv = match t {
                    RV_USE => Rvalue::Use(self.op()?),
                    1..=4 => Rvalue::Ref(BORROWS[(t - RV_REF) as usize], self.place()?),
                    RV_REPEAT => {
                        let o = self.op()?;
                        Rvalue::Repeat(o, self.u32()?)
                    }
                    RV_BIN | RV_CHECKED => {
                        let b = self.binop()?;
                        let (x, y) = (self.op()?, self.op()?);
                        if t == RV_BIN {
                            Rvalue::BinOp(b, x, y)
                        } else {
                            Rvalue::CheckedBinOp(b, x, y)
                        }
                    }
                    RV_NOT => Rvalue::UnOp(UnOp::Not, self.op()?),
                    RV_NEG => Rvalue::UnOp(UnOp::Neg, self.op()?),
                    RV_CAST => {
                        let c = *CASTS.get(self.r.byte()? as usize).ok_or_else(|| bad(Error::Corrupt))?;
                        let o = self.op()?;
                        Rvalue::Cast(c, o, self.ty()?)
                    }
                    RV_TUPLE => Rvalue::Aggregate(AggKind::Tuple, self.ops()?),
                    RV_ARRAY => {
                        let t = self.ty()?;
                        Rvalue::Aggregate(AggKind::Array(t), self.ops()?)
                    }
                    RV_ADT => {
                        let a = self.m.adt(self.r.u32()?)?;
                        let v = self.u32()?;
                        let ts = self.tys()?;
                        Rvalue::Aggregate(AggKind::Adt(a, v, ts), self.ops()?)
                    }
                    RV_DISCR => Rvalue::Discriminant(self.place()?),
                    RV_LEN => Rvalue::Len(self.place()?),
                    RV_SIZEOF => Rvalue::NullaryOp(NullOp::SizeOf, self.ty()?),
                    RV_ALIGNOF => Rvalue::NullaryOp(NullOp::AlignOf, self.ty()?),
                    RV_ISCOPY => Rvalue::NullaryOp(NullOp::IsCopy, self.ty()?),
                    RV_NEEDSDROP => Rvalue::NullaryOp(NullOp::NeedsDrop, self.ty()?),
                    RV_ISSIZED => Rvalue::NullaryOp(NullOp::IsSized, self.ty()?),
                    RV_ELEMSIZE => Rvalue::NullaryOp(NullOp::ElemSize, self.ty()?),
                    RV_FATPTR => {
                        let t = self.ty()?;
                        Rvalue::Aggregate(AggKind::FatPtr(t), self.ops()?)
                    }
                    RV_CLOSURE => {
                        let c = self.m.closure(self.u32()?)?;
                        let ts = self.tys()?;
                        Rvalue::Aggregate(AggKind::Closure(c, ts), self.ops()?)
                    }
                    RV_REF_UNIQUE => Rvalue::Ref(BorrowKind::Unique, self.place()?),
                    _ => {
                        let q = self.place()?;
                        let (a, b) = (self.op()?, self.op()?);
                        Rvalue::Subslice(BORROWS[(t - RV_SUBSLICE) as usize], q, a, b)
                    }
                };
                StmtKind::Assign(p, rv)
            }
            _ => return Err(bad(Error::Corrupt)),
        })
    }
    fn term(&mut self) -> R<TermKind> {
        let t = self.r.byte()?;
        Ok(match t {
            T_GOTO => TermKind::Goto(self.bb()?),
            T_FALSE_EDGE => {
                let real = self.bb()?;
                TermKind::FalseEdge { real, imaginary: self.bb()? }
            }
            T_SWITCH => {
                let discr = self.op()?;
                let n = self.r.count()?;
                let mut targets = Vec::with_capacity(n);
                for _ in 0..n {
                    let v = self.r.u()?;
                    targets.push((v, self.bb()?));
                }
                TermKind::SwitchInt { discr, targets, otherwise: self.bb()? }
            }
            T_RETURN => TermKind::Return,
            T_UNREACHABLE => TermKind::Unreachable,
            T_CALL | T_CALL_DIVERGES => {
                let func = self.callee()?;
                let args = self.ops()?;
                let dest = self.place()?;
                let target = if t == T_CALL { Some(self.bb()?) } else { None };
                TermKind::Call { func, args, dest, target }
            }
            6 | 7 => {
                let cond = self.op()?;
                let msg = match self.r.byte()? {
                    0 => {
                        let len = self.op()?;
                        AssertKind::Bounds { len, index: self.op()? }
                    }
                    1 => AssertKind::Overflow(self.binop()?),
                    2 => AssertKind::OverflowNeg,
                    3 => AssertKind::DivByZero,
                    4 => AssertKind::RemByZero,
                    _ => return Err(bad(Error::Corrupt)),
                };
                TermKind::Assert { cond, expected: t == 7, msg, target: self.bb()? }
            }
            T_DROP => {
                let place = self.place()?;
                TermKind::Drop { place, target: self.bb()? }
            }
            _ => return Err(bad(Error::Corrupt)),
        })
    }
}
