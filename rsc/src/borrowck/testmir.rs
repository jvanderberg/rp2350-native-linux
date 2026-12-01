//! Tests only: a small MIR-like text format, parsed into a `Tcx`, bodies
//! and signature lifetimes, so the borrowck tests can be written the way
//! rustc's MIR dumps look (`-Zdump-mir=renumber`), without sema.
//!
//! ```text
//! struct Inner { i32 }                 // fields by position; `copy struct` for Copy,
//!                                      // `drop struct` for a user Drop impl
//! enum E { A(i32), B }
//! struct P<'a, 'b> where 'a: 'b { &'a i32, Tok<'b> }  // lifetime parameters
//! fn mk(&i32) -> P;                    // an ADT's lifetimes elide like refs
//! fn take(Inner) -> i32;               // a signature only
//! fn first<'a>(&'a Buf) -> &'a u8;     // elided refs in params are fresh lifetimes
//! fn spawn(T) -> () where T: 'static;  // type-outlives bounds (`T`, `U`)
//! fn f(mut i32) -> () { .. }           // `mut`: a mutable argument
//! drop struct Box { *mut T }           // std's Box (Lang::boxed): `(*_1)` its contents
//! fn g() -> () { temp _1: Box<S>; box_free S = free; bb0: .. }  // Body::box_frees
//! closure C(&i32, uniq &mut i32, i32);  // a closure's upvar types (`uniq`: a
//!                                      // unique capture); `C<'a>` names its
//!                                      // slots, `C(move _2, ..)` creates one;
//!                                      // `.. body f;` names its body fn
//! dyn, dyn<'a>                         // a trait object (3.4): its object lifetime
//! _3 = unsize(move _2);                // `&T`/`*mut T` to the dest's `&dyn`/`*mut dyn`
//! fn main() -> () {                    // _0 and the arguments come from the header
//!     user mut _1: i32;                // user [mut] | temp
//!     temp _2: &mut i32;
//!     bb0: {
//!         StorageLive(_1);
//!         _1 = const 1;
//!         _2 = &mut _1;                // &, &mut, &two_phase, &fake (a match guard's), &uniq
//!         _3 = take(move _4) -> bb1;   // or `-> !` for a diverging call
//!     }
//! }
//! ```
//!
//! Places: `_1`, `(*_1)`, `_1.0`, `(_1 as 1)`, `_1[_2]`, and constant
//! indexes `_1[0 of 2]` (from the start) and `_1[-1 of 2]` (from the end). Each statement's
//! span is its line number, so tests can check where errors land.

use alloc::string::String;
use alloc::vec::Vec;

use super::SigRegions;
use crate::diag::FileId;
use crate::ir::*;
use crate::syntax::ast::Sp;
use crate::syntax::intern::Sym;
use crate::ty::*;

pub struct TestCrate {
    pub tcx: Tcx,
    pub bodies: Vec<Body>,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Id(String),
    Num(u64),
    Str(String),
    Life(String),
    P(&'static str),
}

struct Lexed {
    toks: Vec<(Tok, u32)>,
}

fn lex(src: &str) -> Lexed {
    let b = src.as_bytes();
    let mut i = 0;
    let mut line = 1u32;
    let mut toks = Vec::new();
    const PUNCT: &[&str] = &["->", "-", "..", "::", "{", "}", "(", ")", "[", "]", "<", ">", ",", ";", ":", ".", "*", "&", "=", "!"];
    'outer: while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            toks.push((Tok::Id(String::from(&src[s..i])), line));
            continue;
        }
        if c.is_ascii_digit() {
            let s = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            // `1_usize` style suffixes are dropped.
            if i < b.len() && b[i] == b'_' {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
            }
            let n: u64 = src[s..i].split('_').next().unwrap().parse().unwrap();
            toks.push((Tok::Num(n), line));
            continue;
        }
        if c == b'"' {
            let s = i + 1;
            i += 1;
            while b[i] != b'"' {
                i += 1;
            }
            toks.push((Tok::Str(String::from(&src[s..i])), line));
            i += 1;
            continue;
        }
        if c == b'\'' {
            let s = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            toks.push((Tok::Life(String::from(&src[s..i])), line));
            continue;
        }
        for p in PUNCT {
            if src[i..].starts_with(p) {
                toks.push((Tok::P(p), line));
                i += p.len();
                continue 'outer;
            }
        }
        panic!("testmir: bad char {:?} at line {}", c as char, line);
    }
    Lexed { toks }
}

struct Parser {
    toks: Vec<(Tok, u32)>,
    pos: usize,
    tcx: Tcx,
    adt_names: Vec<String>,
    fn_names: Vec<String>,
    closure_names: Vec<String>,
    /// (closure, its body fn's name), resolved after the last item.
    closure_bodies: Vec<(usize, String)>,
    bodies: Vec<Body>,
    /// While parsing a signature: lifetime names, and the refs' lifetimes.
    lifetimes: Vec<String>,
    refs: Option<Vec<u32>>,
    /// The lifetime elided output references get (elision rule 2).
    elided_ret: Option<u32>,
    /// Which parameters of the signature being parsed are `mut x`.
    arg_mut: Vec<bool>,
}

const SYM: Sym = Sym::from_index(0);

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks.get(self.pos).map(|t| &t.0).unwrap_or(&Tok::P(";"))
    }
    fn peek2(&self) -> &Tok {
        &self.toks.get(self.pos + 1).map(|t| &t.0).unwrap_or(&Tok::P(";"))
    }
    fn line(&self) -> u32 {
        self.toks.get(self.pos).map(|t| t.1).unwrap_or(0)
    }
    fn next(&mut self) -> Tok {
        let t = self.toks[self.pos].0.clone();
        self.pos += 1;
        t
    }
    fn is(&self, p: &str) -> bool {
        matches!(self.peek(), Tok::P(q) if *q == p) || matches!(self.peek(), Tok::Id(s) if s == p)
    }
    fn eat(&mut self, p: &str) -> bool {
        if self.is(p) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, p: &str) {
        if !self.eat(p) {
            panic!("testmir: expected {:?} at line {}, found {:?}", p, self.line(), self.peek());
        }
    }
    fn ident(&mut self) -> String {
        match self.next() {
            Tok::Id(s) => s,
            t => panic!("testmir: expected an identifier at line {}, found {:?}", self.line(), t),
        }
    }
    fn num(&mut self) -> u64 {
        match self.next() {
            Tok::Num(n) => n,
            t => panic!("testmir: expected a number at line {}, found {:?}", self.line(), t),
        }
    }
    /// `[none, 0, 2]`: regions in Ascribe's encoding.
    fn region_list(&mut self) -> Vec<u32> {
        self.expect("[");
        let mut v = Vec::new();
        while !self.eat("]") {
            v.push(if self.eat("none") { u32::MAX } else { self.num() as u32 });
            self.eat(",");
        }
        v
    }

    fn local_tok(&mut self) -> Local {
        let s = self.ident();
        assert!(s.starts_with('_'), "testmir: expected a local, found {}", s);
        Local(s[1..].parse().unwrap())
    }
    fn bb(&mut self) -> Bb {
        let s = self.ident();
        Bb(s[2..].parse().unwrap())
    }

    fn lifetime(&mut self, name: Option<String>) -> u32 {
        let Some(n) = name else {
            self.lifetimes.push(String::new());
            return self.lifetimes.len() as u32;
        };
        if n == "'static" {
            return 0;
        }
        if let Some(i) = self.lifetimes.iter().position(|x| *x == n) {
            return i as u32 + 1;
        }
        self.lifetimes.push(n);
        self.lifetimes.len() as u32
    }

    /// A region slot of the signature or field being parsed (elided:
    /// `None` or `'_`).
    fn push_life(&mut self, life: Option<String>) {
        if self.refs.is_some() {
            let life = life.filter(|l| l != "'_");
            let l = match (life, self.elided_ret) {
                (None, Some(l)) => l,
                (life, _) => self.lifetime(life),
            };
            self.refs.as_mut().unwrap().push(l);
        }
    }

    fn ty(&mut self) -> TyId {
        let tcx_kind = if self.eat("&") {
            let life = if let Tok::Life(l) = self.peek().clone() {
                self.pos += 1;
                Some(l)
            } else {
                None
            };
            self.push_life(life);
            let m = if self.eat("mut") { Mutbl::Mut } else { Mutbl::Not };
            let t = self.ty();
            TyKind::Ref(m, t)
        } else if self.eat("*") {
            let m = if self.eat("mut") {
                Mutbl::Mut
            } else {
                self.expect("const");
                Mutbl::Not
            };
            TyKind::RawPtr(m, self.ty())
        } else if self.eat("(") {
            let mut ts = Vec::new();
            while !self.eat(")") {
                ts.push(self.ty());
                self.eat(",");
            }
            TyKind::Tuple(ts)
        } else if self.eat("[") {
            let t = self.ty();
            if self.eat(";") {
                let n = self.num() as u32;
                self.expect("]");
                TyKind::Array(t, n)
            } else {
                self.expect("]");
                TyKind::Slice(t)
            }
        } else if self.eat("!") {
            TyKind::Never
        } else if self.eat("fn") {
            // Fn pointer types have no region slots: don't record refs.
            let saved = self.refs.take();
            self.expect("(");
            let mut ps = Vec::new();
            while !self.eat(")") {
                ps.push(self.ty());
                self.eat(",");
            }
            let r = if self.eat("->") { self.ty() } else { self.tcx.unit() };
            self.refs = saved;
            TyKind::FnPtr(ps, r)
        } else {
            let n = self.ident();
            match n.as_str() {
                "i8" => TyKind::Int(IntTy::I8),
                "i16" => TyKind::Int(IntTy::I16),
                "i32" => TyKind::Int(IntTy::I32),
                "i64" => TyKind::Int(IntTy::I64),
                "isize" => TyKind::Int(IntTy::Isize),
                "u8" => TyKind::Int(IntTy::U8),
                "u16" => TyKind::Int(IntTy::U16),
                "u32" => TyKind::Int(IntTy::U32),
                "u64" => TyKind::Int(IntTy::U64),
                "usize" => TyKind::Int(IntTy::Usize),
                "bool" => TyKind::Bool,
                "char" => TyKind::Char,
                "str" => TyKind::Str,
                "f64" => TyKind::Float(FloatTy::F64),
                "T" => TyKind::Param(0),
                "U" => TyKind::Param(1),
                "dyn" => {
                    let life = if self.eat("<") {
                        let Tok::Life(l) = self.next() else { panic!("testmir: dyn<'a>") };
                        self.expect(">");
                        Some(l)
                    } else {
                        None
                    };
                    self.push_life(life);
                    TyKind::Dyn(0, Vec::new())
                }
                _ if self.closure_names.contains(&n) => {
                    let c = self.closure_names.iter().position(|x| *x == n).unwrap();
                    let nr: u32 = self.tcx.closures[c].upvars.iter().map(|u| super::places::nregions(&self.tcx, u.ty)).sum();
                    let mut given = 0;
                    if self.eat("<") {
                        while !self.eat(">") {
                            let Tok::Life(l) = self.next() else { panic!("testmir: closure type arguments are lifetimes") };
                            self.push_life(Some(l));
                            given += 1;
                            self.eat(",");
                        }
                    }
                    while given < nr {
                        self.push_life(None);
                        given += 1;
                    }
                    TyKind::Closure(ClosureId(c as u32), Vec::new())
                }
                _ => {
                    let a = self.adt_names.iter().position(|x| *x == n).unwrap_or_else(|| panic!("testmir: unknown type {}", n));
                    let a = AdtId(a as u32);
                    // Its lifetime slots first (given, or elided), then
                    // its type arguments'.
                    let nl = self.tcx.adt_regions(a).map_or(0, |r| r.count);
                    let mut given = 0;
                    let mut args = Vec::new();
                    if self.eat("<") {
                        while !self.eat(">") {
                            if let Tok::Life(l) = self.peek().clone() {
                                self.pos += 1;
                                self.push_life(Some(l));
                                given += 1;
                            } else {
                                while given < nl {
                                    self.push_life(None);
                                    given += 1;
                                }
                                args.push(self.ty());
                            }
                            self.eat(",");
                        }
                    }
                    while given < nl {
                        self.push_life(None);
                        given += 1;
                    }
                    TyKind::Adt(a, args)
                }
            }
        };
        self.tcx.intern(tcx_kind)
    }

    /// `closure C(ty, ..) [body f];`: its upvars and its body fn (the
    /// parent is fn 0 and the kind Fn, unused by borrowck).
    fn closure(&mut self) {
        let name = self.ident();
        assert!(name != "T" && name != "U", "testmir: T and U are type parameters");
        self.expect("(");
        let mut upvars = Vec::new();
        while !self.eat(")") {
            let uniq = self.eat("uniq");
            let ty = self.ty();
            let kind = match self.tcx.kind(ty) {
                _ if uniq => CaptureKind::Unique,
                TyKind::Ref(Mutbl::Mut, _) => CaptureKind::Mut,
                TyKind::Ref(Mutbl::Not, _) => CaptureKind::Shared,
                _ => CaptureKind::ByValue,
            };
            upvars.push(Upvar { ty, kind, span: Sp::default() });
            self.eat(",");
        }
        // `body f`: the closure's body fn (resolved at the end, as it
        // comes later); without it, none.
        if self.eat("body") {
            let f = self.ident();
            self.closure_bodies.push((self.closure_names.len(), f));
        }
        self.expect(";");
        self.closure_names.push(name);
        self.tcx.closures.push(ClosureDef { parent: FnId(0), body: FnId(u32::MAX), kind: ClosureKind::Fn, upvars, pending: false });
    }

    fn adt(&mut self, kind: AdtKind, copy: bool, drop: bool) {
        let name = self.ident();
        let id = self.adt_names.len();
        if name == "Box" {
            // `drop struct Box { *mut T }`: std's Box (Lang::boxed).
            self.tcx.lang.boxed = Some(AdtId(id as u32));
        }
        self.adt_names.push(name);
        self.tcx.adts.push(AdtDef {
            name: SYM,
            kind,
            variants: Vec::new(),
            is_copy: copy,
            has_drop: drop,
            drop_fn: None,
            span: Sp::default(),
            file: FileId(0),
            generics: 0,
            repr: 0,
        });
        self.lifetimes.clear();
        if self.eat("<") {
            while !self.eat(">") {
                if let Tok::Life(l) = self.next() {
                    self.lifetime(Some(l));
                }
                self.eat(",");
            }
        }
        let count = self.lifetimes.len() as u32;
        let mut bounds = Vec::new();
        if self.eat("where") {
            while let Tok::Life(a) = self.peek().clone() {
                self.pos += 1;
                self.expect(":");
                let Tok::Life(b) = self.next() else { panic!() };
                bounds.push((self.lifetime(Some(a)), self.lifetime(Some(b))));
                self.eat(",");
            }
        }
        if count > 0 {
            // Entered first, so the fields may name the type itself.
            self.tcx.adt_regions.push(AdtRegions { adt: AdtId(id as u32), count, fields: Vec::new(), bounds });
        }
        self.expect("{");
        let mut variants = Vec::new();
        let mut slots: Vec<Vec<Vec<u32>>> = Vec::new();
        if kind == AdtKind::Struct {
            let mut fields = Vec::new();
            let mut fs = Vec::new();
            while !self.eat("}") {
                let (ty, ls) = self.field_ty(count);
                fields.push(FieldDef { name: None, ty });
                fs.push(ls);
                self.eat(",");
            }
            variants.push(VariantDef { name: SYM, fields, discr: 0 });
            slots.push(fs);
        } else {
            while !self.eat("}") {
                self.ident();
                let mut fields = Vec::new();
                let mut fs = Vec::new();
                if self.eat("(") {
                    while !self.eat(")") {
                        let (ty, ls) = self.field_ty(count);
                        fields.push(FieldDef { name: None, ty });
                        fs.push(ls);
                        self.eat(",");
                    }
                }
                let d = variants.len() as i64;
                variants.push(VariantDef { name: SYM, fields, discr: d });
                slots.push(fs);
                self.eat(",");
            }
        }
        self.tcx.adts[id].variants = variants;
        if count > 0 {
            self.tcx.adt_regions.last_mut().unwrap().fields = slots;
        }
    }

    /// A field type and, in an ADT with lifetimes, its slots' lifetimes.
    fn field_ty(&mut self, count: u32) -> (TyId, Vec<u32>) {
        if count == 0 {
            return (self.ty(), Vec::new());
        }
        self.refs = Some(Vec::new());
        let ty = self.ty();
        (ty, self.refs.take().unwrap())
    }

    fn place(&mut self) -> Place {
        let mut p = if self.eat("(") {
            if self.eat("*") {
                let mut p = self.place();
                self.expect(")");
                p.proj.push(Proj::Deref);
                p
            } else {
                let mut p = self.place();
                self.expect("as");
                let v = self.num() as u32;
                self.expect(")");
                p.proj.push(Proj::Downcast(v));
                p
            }
        } else {
            Place::local(self.local_tok())
        };
        loop {
            if self.is(".") && matches!(self.peek2(), Tok::Num(_)) {
                self.pos += 1;
                let n = self.num() as u32;
                p.proj.push(Proj::Field(n));
            } else if self.eat("[") {
                // `[_2]`, a constant index `[0 of 2]` / `[-1 of 2]`, or a
                // subslice `[1 to 3]` (of an array) / `[1 to -0]` (of a slice).
                let from_end = self.eat("-");
                if let Tok::Num(_) = self.peek() {
                    let offset = self.num() as u32;
                    if self.eat("to") {
                        let from_end = self.eat("-");
                        let to = self.num() as u32;
                        self.expect("]");
                        p.proj.push(Proj::Subslice { from: offset, to, from_end });
                        continue;
                    }
                    self.expect("of");
                    let min_length = self.num() as u32;
                    self.expect("]");
                    p.proj.push(Proj::ConstIndex { offset, min_length, from_end });
                    continue;
                }
                let i = self.local_tok();
                self.expect("]");
                p.proj.push(Proj::Index(i));
            } else {
                return p;
            }
        }
    }

    fn operand(&mut self) -> Operand {
        if self.eat("copy") {
            Operand::Copy(self.place())
        } else if self.eat("move") {
            Operand::Move(self.place())
        } else {
            self.expect("const");
            let (ty, kind) = match self.next() {
                Tok::Num(n) => (self.tcx.intern(TyKind::Int(IntTy::I32)), ConstKind::Int(n)),
                Tok::Id(s) if s == "true" || s == "false" => (self.tcx.intern(TyKind::Bool), ConstKind::Int((s == "true") as u64)),
                Tok::Str(_) => {
                    let s = self.tcx.intern(TyKind::Str);
                    let r = self.tcx.intern(TyKind::Ref(Mutbl::Not, s));
                    let d = self.tcx.add_data(DataDef::Bytes(Vec::new()));
                    (r, ConstKind::Str(d))
                }
                Tok::P("(") => {
                    self.expect(")");
                    (self.tcx.unit(), ConstKind::Zst)
                }
                t => panic!("testmir: bad constant {:?}", t),
            };
            Operand::Const(Const { ty, kind })
        }
    }

    fn operands(&mut self, close: &str) -> Vec<Operand> {
        let mut v = Vec::new();
        while !self.eat(close) {
            v.push(self.operand());
            self.eat(",");
        }
        v
    }

    fn rvalue(&mut self, dest_ty: Option<TyId>) -> Rvalue {
        if self.eat("&") {
            let k = if self.eat("mut") {
                BorrowKind::Mut
            } else if self.eat("two_phase") {
                BorrowKind::TwoPhaseMut
            } else if self.eat("fake") {
                BorrowKind::Fake
            } else if self.eat("uniq") {
                BorrowKind::Unique
            } else {
                BorrowKind::Shared
            };
            return Rvalue::Ref(k, self.place());
        }
        if let Tok::Id(s) = self.peek().clone() {
            if matches!(self.peek2(), Tok::P("(")) {
                let bin = |s: &str| {
                    Some(match s {
                        "Add" => BinOp::Add,
                        "Sub" => BinOp::Sub,
                        "Mul" => BinOp::Mul,
                        "Lt" => BinOp::Lt,
                        "Le" => BinOp::Le,
                        "Gt" => BinOp::Gt,
                        "Ge" => BinOp::Ge,
                        "Eq" => BinOp::Eq,
                        "Ne" => BinOp::Ne,
                        _ => return None,
                    })
                };
                if let Some(op) = bin(&s) {
                    self.pos += 2;
                    let a = self.operand();
                    self.expect(",");
                    let b = self.operand();
                    self.expect(")");
                    return Rvalue::BinOp(op, a, b);
                }
                if let Some(op) = s.strip_prefix("Checked").and_then(bin) {
                    self.pos += 2;
                    let a = self.operand();
                    self.expect(",");
                    let b = self.operand();
                    self.expect(")");
                    return Rvalue::CheckedBinOp(op, a, b);
                }
                match s.as_str() {
                    "Len" | "discriminant" => {
                        self.pos += 2;
                        let p = self.place();
                        self.expect(")");
                        return if s == "Len" { Rvalue::Len(p) } else { Rvalue::Discriminant(p) };
                    }
                    "Not" | "Neg" => {
                        self.pos += 2;
                        let o = self.operand();
                        self.expect(")");
                        return Rvalue::UnOp(if s == "Not" { UnOp::Not } else { UnOp::Neg }, o);
                    }
                    "unsize" => {
                        self.pos += 2;
                        let o = self.operand();
                        self.expect(")");
                        let vt = Operand::Const(Const { ty: self.tcx.unit(), kind: ConstKind::Zst });
                        return Rvalue::Aggregate(AggKind::FatPtr(dest_ty.unwrap()), vec![o, vt]);
                    }
                    "subslice" => {
                        self.pos += 2;
                        self.expect("&");
                        let k = if self.eat("mut") { BorrowKind::Mut } else { BorrowKind::Shared };
                        let p = self.place();
                        self.expect(",");
                        let a = self.operand();
                        self.expect(",");
                        let b = self.operand();
                        self.expect(")");
                        return Rvalue::Subslice(k, p, a, b);
                    }
                    _ => {}
                }
            }
            if let Some(c) = self.closure_names.iter().position(|x| *x == s) {
                self.pos += 1;
                self.expect("(");
                let ops = self.operands(")");
                return Rvalue::Aggregate(AggKind::Closure(ClosureId(c as u32), Vec::new()), ops);
            }
            if let Some(a) = self.adt_names.iter().position(|x| *x == s) {
                // `S { ops }` or `E::Variant(ops)` / `E::Variant`.
                self.pos += 1;
                let args = match dest_ty.map(|t| self.tcx.kind(t).clone()) {
                    Some(TyKind::Adt(_, args)) => args,
                    _ => Vec::new(),
                };
                if self.eat("{") {
                    let ops = self.operands("}");
                    return Rvalue::Aggregate(AggKind::Adt(AdtId(a as u32), 0, args), ops);
                }
                self.expect("::");
                let v = self.num() as u32;
                let ops = if self.eat("(") { self.operands(")") } else { Vec::new() };
                return Rvalue::Aggregate(AggKind::Adt(AdtId(a as u32), v, args), ops);
            }
        }
        if self.eat("(") {
            return Rvalue::Aggregate(AggKind::Tuple, self.operands(")"));
        }
        if self.eat("[") {
            let first = self.operand();
            if self.eat(";") {
                let n = self.num() as u32;
                self.expect("]");
                return Rvalue::Repeat(first, n);
            }
            self.eat(",");
            let mut ops = vec_of(first);
            ops.extend(self.operands("]"));
            let elem = match dest_ty.map(|t| self.tcx.kind(t).clone()) {
                Some(TyKind::Array(e, _)) => e,
                _ => self.tcx.intern(TyKind::Int(IntTy::I32)),
            };
            return Rvalue::Aggregate(AggKind::Array(elem), ops);
        }
        let o = self.operand();
        if self.eat("as") {
            let t = self.ty();
            let k = if self.eat("(") {
                let k = match self.ident().as_str() {
                    "Unsize" => CastKind::Unsize,
                    "PtrToPtr" => CastKind::PtrToPtr,
                    _ => CastKind::IntToInt,
                };
                self.expect(")");
                k
            } else {
                CastKind::IntToInt
            };
            return Rvalue::Cast(k, o, t);
        }
        Rvalue::Use(o)
    }

    fn sig(&mut self) -> (String, Vec<TyId>, TyId, SigRegions, u32) {
        let line = self.line();
        let name = self.ident();
        self.lifetimes.clear();
        self.arg_mut.clear();
        if self.eat("<") {
            while !self.eat(">") {
                if let Tok::Life(l) = self.next() {
                    self.lifetime(Some(l));
                }
                self.eat(",");
            }
        }
        self.refs = Some(Vec::new());
        self.expect("(");
        let mut params = Vec::new();
        while !self.eat(")") {
            let m = self.eat("mut");
            self.arg_mut.push(m);
            params.push(self.ty());
            self.eat(",");
        }
        let mut distinct: Vec<u32> = self.refs.clone().unwrap();
        distinct.sort();
        distinct.dedup();
        if distinct.len() == 1 {
            self.elided_ret = Some(distinct[0]);
        }
        let ret = if self.eat("->") { self.ty() } else { self.tcx.unit() };
        self.elided_ret = None;
        let refs = self.refs.take().unwrap();
        let mut bounds = Vec::new();
        // `where 'a: 'b, T: 'a` (`T`, `U`: Param 0, 1).
        let mut param_bounds = Vec::new();
        if self.eat("where") {
            loop {
                let t = match self.peek().clone() {
                    Tok::Life(a) => Err(a),
                    Tok::Id(t) if t == "T" || t == "U" => Ok((t == "U") as u32),
                    _ => break,
                };
                self.pos += 1;
                self.expect(":");
                let Tok::Life(b) = self.next() else { panic!() };
                match t {
                    Err(a) => {
                        let (a, b) = (self.lifetime(Some(a)), self.lifetime(Some(b)));
                        bounds.push((a, b));
                    }
                    Ok(n) => param_bounds.push((n, self.lifetime(Some(b)))),
                }
                self.eat(",");
            }
        }
        param_bounds.sort();
        let count = self.lifetimes.len() as u32;
        // Elided lifetimes are the unnamed ones.
        let elided = (1..=count).filter(|&l| self.lifetimes[l as usize - 1].is_empty()).collect();
        (name, params, ret, SigRegions { count, refs, bounds, elided, param_bounds, self_ty: None }, line)
    }

    fn item_fn(&mut self) {
        let (name, params, ret, sig, line) = self.sig();
        let id = FnId(self.tcx.fns.len() as u32);
        self.fn_names.push(name.clone());
        let has_body = self.is("{");
        self.tcx.fns.push(FnDef {
            name: SYM,
            symbol: name,
            kind: if has_body { FnKind::Local } else { FnKind::Extern },
            params: params.clone(),
            ret,
            diverges: false,
            regions: Some(sig.clone()),
            span: Sp { lo: line, hi: line + 1 },
            file: FileId(0),
            generics: 0, copy_params: 0, instance_of: None,
        });
        if !has_body {
            self.expect(";");
            return;
        }
        self.expect("{");
        let sp = |l: u32| Sp { lo: l, hi: l + 1 };
        let mut locals = Vec::new();
        locals.push(LocalDecl { ty: ret, kind: LocalKind::ReturnPlace, mutable: true, name: None, span: sp(line) });
        for (i, &p) in params.iter().enumerate() {
            let mutable = self.arg_mut[i];
            locals.push(LocalDecl { ty: p, kind: LocalKind::Arg, mutable, name: None, span: sp(line) });
        }
        while self.is("user") || self.is("temp") {
            let l = self.line();
            let kind = if self.ident() == "user" { LocalKind::User } else { LocalKind::Temp };
            let mutable = self.eat("mut") || kind == LocalKind::Temp;
            let n = self.local_tok();
            assert_eq!(n.0 as usize, locals.len(), "testmir: locals must be declared in order");
            self.expect(":");
            let ty = self.ty();
            self.expect(";");
            locals.push(LocalDecl { ty, kind, mutable, name: Some(SYM), span: sp(l) });
        }
        let mut box_frees = Vec::new();
        while self.eat("box_free") {
            let t = self.ty();
            self.expect("=");
            let f = self.ident();
            let f = self.fn_names.iter().position(|x| *x == f).unwrap_or_else(|| panic!("testmir: unknown fn {}", f));
            self.expect(";");
            box_frees.push((t, Callee::Fn(FnId(f as u32))));
        }
        let mut blocks = Vec::new();
        while !self.eat("}") {
            let b = self.bb();
            assert_eq!(b.0 as usize, blocks.len(), "testmir: blocks must be in order");
            self.expect(":");
            self.expect("{");
            let mut stmts = Vec::new();
            let term = loop {
                let l = self.line();
                if let Some(t) = self.terminator(&locals) {
                    break Terminator { kind: t, span: sp(l) };
                }
                let kind = self.statement(&locals);
                self.expect(";");
                stmts.push(Stmt { kind, span: sp(l) });
            };
            self.expect("}");
            blocks.push(Block { stmts, term });
        }
        self.bodies.push(Body { func: id, file: FileId(0), span: sp(line), arg_count: params.len() as u32, locals, blocks, box_frees });
    }

    fn statement(&mut self, locals: &[LocalDecl]) -> StmtKind {
        for (kw, live) in [("StorageLive", true), ("StorageDead", false)] {
            if self.eat(kw) {
                self.expect("(");
                let l = self.local_tok();
                self.expect(")");
                return if live { StmtKind::StorageLive(l) } else { StmtKind::StorageDead(l) };
            }
        }
        if self.eat("FakeRead") {
            self.expect("(");
            let p = self.place();
            self.expect(")");
            return StmtKind::FakeRead(p);
        }
        if self.eat("Ascribe") {
            // `Ascribe(_1, 0, 2, none)`: per region slot, 'static, a
            // signature lifetime, or none.
            self.expect("(");
            let l = self.local_tok();
            let mut slots = Vec::new();
            while self.eat(",") {
                slots.push(if self.eat("none") { u32::MAX } else { self.num() as u32 });
            }
            self.expect(")");
            return StmtKind::Ascribe(l, slots);
        }
        if self.eat("AscribePlace") {
            // `AscribePlace(_1.0, 0, 2, none)`: a place, then Ascribe's
            // slots.
            self.expect("(");
            let p = self.place();
            let mut slots = Vec::new();
            while self.eat(",") {
                slots.push(if self.eat("none") { u32::MAX } else { self.num() as u32 });
            }
            self.expect(")");
            return StmtKind::AscribePlace(p, slots);
        }
        if self.eat("AscribeCall") {
            // `AscribeCall([none, 0], [[], [2]])`: the lifetimes written,
            // then each type argument's region slots, as Ascribe's.
            self.expect("(");
            let lts = self.region_list();
            self.expect(",");
            self.expect("[");
            let mut targs = Vec::new();
            while !self.eat("]") {
                targs.push(self.region_list());
                self.eat(",");
            }
            self.expect(")");
            return StmtKind::AscribeCall { lts, targs };
        }
        if self.eat("nop") {
            return StmtKind::Nop;
        }
        let p = self.place();
        self.expect("=");
        let dty = if p.proj.is_empty() { Some(locals[p.local.0 as usize].ty) } else { None };
        StmtKind::Assign(p, self.rvalue(dty))
    }

    /// A terminator, if the next tokens are one (consumes the `;`).
    fn terminator(&mut self, _locals: &[LocalDecl]) -> Option<TermKind> {
        let t = if self.eat("goto") {
            self.expect("->");
            TermKind::Goto(self.bb())
        } else if self.eat("falseEdge") {
            self.expect("->");
            self.expect("[");
            self.expect("real");
            self.expect(":");
            let real = self.bb();
            self.expect(",");
            self.expect("imaginary");
            self.expect(":");
            let imaginary = self.bb();
            self.expect("]");
            TermKind::FalseEdge { real, imaginary }
        } else if self.eat("return") {
            TermKind::Return
        } else if self.eat("unreachable") {
            TermKind::Unreachable
        } else if self.eat("switchInt") {
            self.expect("(");
            let discr = self.operand();
            self.expect(")");
            self.expect("->");
            self.expect("[");
            let mut targets = Vec::new();
            let otherwise;
            loop {
                if self.eat("otherwise") {
                    self.expect(":");
                    otherwise = self.bb();
                    self.expect("]");
                    break;
                }
                let v = self.num();
                self.expect(":");
                targets.push((v, self.bb()));
                self.expect(",");
            }
            TermKind::SwitchInt { discr, targets, otherwise }
        } else if self.eat("assert") {
            self.expect("(");
            let expected = !self.eat("!");
            let cond = self.operand();
            self.expect(")");
            self.expect("->");
            TermKind::Assert { cond, expected, msg: AssertKind::Overflow(BinOp::Add), target: self.bb() }
        } else if self.eat("drop") {
            self.expect("(");
            let place = self.place();
            self.expect(")");
            self.expect("->");
            TermKind::Drop { place, target: self.bb() }
        } else {
            // `place = f(args) -> bbN` ?
            let save = self.pos;
            if !matches!(self.peek(), Tok::Id(x) if x.starts_with('_')) && !matches!(self.peek(), Tok::P("(")) {
                return None;
            }
            let dest = self.place();
            if !self.eat("=") {
                self.pos = save;
                return None;
            }
            let f = match self.peek().clone() {
                Tok::Id(s) if matches!(self.peek2(), Tok::P("(")) => self.fn_names.iter().position(|x| *x == s),
                _ => None,
            };
            let Some(f) = f else {
                self.pos = save;
                return None;
            };
            self.pos += 2;
            let args = self.operands(")");
            self.expect("->");
            let target = if self.eat("!") { None } else { Some(self.bb()) };
            TermKind::Call { func: Callee::Fn(FnId(f as u32)), args, dest, target }
        };
        self.expect(";");
        Some(t)
    }
}

fn vec_of(o: Operand) -> Vec<Operand> {
    let mut v = Vec::new();
    v.push(o);
    v
}

pub fn parse(src: &str) -> TestCrate {
    let mut p = Parser {
        toks: lex(src).toks,
        pos: 0,
        tcx: Tcx::new(),
        adt_names: Vec::new(),
        fn_names: Vec::new(),
        closure_names: Vec::new(),
        closure_bodies: Vec::new(),
        bodies: Vec::new(),
        lifetimes: Vec::new(),
        refs: None,
        elided_ret: None,
        arg_mut: Vec::new(),
    };
    // Option (None = 0, Some = 1) and Result (Ok = 0, Err = 1), generic.
    let t0 = p.tcx.intern(TyKind::Param(0));
    let t1 = p.tcx.intern(TyKind::Param(1));
    for (name, vs) in [("Option", [&[][..], &[t0][..]]), ("Result", [&[t0][..], &[t1][..]])] {
        p.adt_names.push(String::from(name));
        let variants = vs
            .iter()
            .enumerate()
            .map(|(i, fs)| VariantDef {
                name: SYM,
                fields: fs.iter().map(|&ty| FieldDef { name: None, ty }).collect(),
                discr: i as i64,
            })
            .collect();
        p.tcx.adts.push(AdtDef { name: SYM, kind: AdtKind::Enum, variants, is_copy: true, has_drop: false, drop_fn: None, span: Sp::default(), file: FileId(0), generics: 0, repr: 0 });
    }
    p.tcx.lang.option = Some(AdtId(0));
    p.tcx.lang.result = Some(AdtId(1));
    while p.pos < p.toks.len() {
        let copy = p.eat("copy");
        let drop = p.eat("drop");
        if p.eat("struct") {
            p.adt(AdtKind::Struct, copy, drop);
        } else if p.eat("enum") {
            p.adt(AdtKind::Enum, copy, drop);
        } else if p.eat("closure") {
            p.closure();
        } else {
            p.expect("fn");
            p.item_fn();
        }
    }
    for (c, f) in core::mem::take(&mut p.closure_bodies) {
        let f = p.fn_names.iter().position(|x| *x == f).unwrap_or_else(|| panic!("testmir: unknown closure body {}", f));
        p.tcx.closures[c].body = FnId(f as u32);
    }
    TestCrate { tcx: p.tcx, bodies: p.bodies }
}
