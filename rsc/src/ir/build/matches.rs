//! `match`, `if let`, `while let`, `let else` and destructuring `let`:
//! patterns compiled to a decision tree of `SwitchInt`s, with the
//! exhaustiveness check folded in. A row is one arm (or one alternative
//! of an or-pattern) with its pending tests; irrefutable structure
//! (tuples, structs, bindings, derefs) is expanded away first, so each
//! remaining test is a refutable head: an enum variant, an integer, char
//! or bool range, a string or a float. The first row's first test picks
//! the place to branch on; each branch specializes the rows.
//!
//! An integer place splits its domain into disjoint segments at every
//! pattern boundary. A segment no row covers is the witness of a
//! non-exhaustive match (E0004), reported once per match.

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::sema::consts::int_range;
use crate::sema::typeck::PRes;
use crate::syntax::ast::{ExprKind, Member, PatId, PatKind};

#[derive(Clone, Debug)]
struct Test {
    place: Place,
    pat: PatId,
    /// The pattern's implicit derefs are in `place` already.
    norm: bool,
}

#[derive(Clone, Debug)]
struct Row {
    tests: Vec<Test>,
    binds: Vec<(VarId, Place)>,
    /// `name @ ..` of a slice pattern: the slice place, and how many
    /// elements before and after the subslice.
    subs: Vec<(VarId, Place, u32, u32)>,
    arm: usize,
    guard: Option<ExprId>,
    /// The row's place in rustc's leaf order: its arm, then the index of
    /// the alternative taken at each or-pattern (lexicographic).
    key: Vec<u32>,
    /// An alternative of one of its or-patterns comes after it.
    more: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Head {
    Variant(u32),
    Range(i128, i128),
    Str(Vec<u8>),
    Float(f64),
}

/// A level's rows after its switch, their block, and the failure to
/// restore (compile_rows).
type Rest = Option<(Vec<Row>, Bb, Fail)>;

#[derive(Clone, Copy)]
enum Fail {
    /// Report this code ("E0004", "E0005").
    Error(&'static str),
    Goto(Bb),
}

struct Cx {
    arm_bbs: Vec<Bb>,
    /// The locals each arm binds (from its first leaf).
    arm_locals: Vec<Option<Vec<Local>>>,
    fail: Fail,
    span: Sp,
    /// The fake borrows held over each guard (taken before it, read after
    /// it): the temp and its place.
    fakes: Vec<(Local, Place)>,
    /// The rows `compile` has seen, against PATTERN_COMPLEXITY_LIMIT.
    work: u64,
    /// Per row key, the block where that row is first the first row
    /// (rustc's `false_edge_start_block`): the target of the false edges
    /// from the leaf before it.
    /// (sorted by key: a Vec, not a BTreeMap, for the board's text)
    starts: Vec<(Vec<u32>, Bb)>,
    /// The false edges made so far (from a leaf's pre-binding block, and
    /// from its guard's failure), their imaginary targets set once every
    /// start is known: the block and the leaf's key.
    edges: Vec<(Bb, Vec<u32>)>,
    /// Inside the rows after an arm without a guard: reached only by
    /// false edges (rustc lowers them all the same), so a failure there
    /// is no exhaustiveness error.
    shadow: u32,
}

/// rustc counts the rows of each matrix its usefulness check visits and
/// stops at `#![pattern_complexity_limit]` ("reached pattern complexity
/// limit"); stable rustc has no default, and runs (practically) forever
/// on 30 independent bool tests. rsc's decision tree is bounded instead:
/// far above what real matches need (the corpus peaks under 20,000, in
/// rustc_match_large_match_mir_gen; a 1,000-arm string match is ~500,000).
const PATTERN_COMPLEXITY_LIMIT: u64 = 1_000_000;

impl<'a> B<'a> {
    #[inline(never)]
    pub fn match_expr(&mut self, dest: Place, e: ExprId, scrut: ExprId, arms: crate::syntax::ast::List<crate::syntax::ast::Arm>) {
        let span = self.sp(e);
        let arms: &'a [crate::syntax::ast::Arm] = { let a: &'a Ast = self.ast; a.list(arms) };
        let sty = self.ety(scrut);
        let place = if crate::sema::typeck::is_place(self.ast, scrut) {
            self.place_adj(scrut)
        } else {
            let l = self.temp(sty, span);
            self.expr_into(Place::local(l), scrut);
            self.initialized(l);
            Place::local(l)
        };
        self.stmt(StmtKind_::FakeRead(place.clone()), span);
        // G118: `match e {}` on a `!` or an empty enum (Infallible) can't
        // be reached, where rustc's exhaustiveness says so
        if arms.is_empty() && (sty == self.s.p.never || matches!(*self.s.tcx.kind(sty), TyKind::Adt(a, _) if self.s.tcx.adt(a).variants.is_empty())) {
            self.term(TermKind::Unreachable, span);
            return;
        }
        for a in arms.iter() {
            self.ascribe_pat(a.pat, &place, span);
        }
        // with guards: the shallow fake borrows taken before each guard, so
        // a guard can't write what the match tests (E0510): rustc's
        // collect_fake_borrows, over every arm
        let mut fakes = Vec::new();
        if arms.iter().any(|a| a.guard.is_some()) {
            let mut ps: Vec<Place> = Vec::new();
            for a in arms.iter() {
                self.fake_walk(a.pat, place.clone(), &mut ps);
            }
            for p in ps {
                let t = self.place_ty(&p);
                let rt = self.ty(TyKind::Ref(Mutbl::Not, t));
                let l = self.temp(rt, span);
                fakes.push((l, p));
            }
        }
        let mut cx = Cx { arm_bbs: Vec::new(), arm_locals: Vec::new(), fail: Fail::Error("E0004"), span: self.sp(scrut), fakes, work: 0, starts: Vec::new(), edges: Vec::new(), shadow: 0 };
        let mut rows = Vec::new();
        for (i, a) in arms.iter().enumerate() {
            cx.arm_bbs.push(self.new_block());
            cx.arm_locals.push(None);
            rows.push(Row { tests: alloc::vec![Test { place: place.clone(), pat: a.pat, norm: false }], binds: Vec::new(), subs: Vec::new(), arm: i, guard: a.guard, key: alloc::vec![i as u32], more: false });
        }
        self.match_failed = false;
        self.compile(rows, &mut cx);
        self.false_edge_targets(&cx);
        let join = self.new_block();
        let mut ends = Vec::new();
        for (i, a) in arms.iter().enumerate() {
            let m = self.ext_made_len();
            self.cur = cx.arm_bbs[i];
            self.push_scope();
            if let Some(ls) = &cx.arm_locals[i] {
                for &l in ls.iter() {
                    self.in_scope(l);
                }
            }
            self.expr_into(dest.clone(), a.body);
            self.pop_scope(self.sp(a.body));
            ends.push((self.cur, m, self.ext_made_len()));
        }
        self.join_branches(&ends, join, span);
        self.cur = join;
    }

    /// A destructuring `let` (and `for`'s pattern): must not fail.
    pub fn irrefutable(&mut self, pat: PatId, place: Place, span: Sp) {
        let ok = self.new_block();
        let mut cx = Cx { arm_bbs: alloc::vec![ok], arm_locals: alloc::vec![None], fail: Fail::Error("E0005"), span, fakes: Vec::new(), work: 0, starts: Vec::new(), edges: Vec::new(), shadow: 0 };
        self.match_failed = false;
        let rows = alloc::vec![Row { tests: alloc::vec![Test { place, pat, norm: false }], binds: Vec::new(), subs: Vec::new(), arm: 0, guard: None, key: alloc::vec![0], more: false }];
        self.compile(rows, &mut cx);
        self.false_edge_targets(&cx);
        self.cur = ok;
        if let Some(ls) = cx.arm_locals[0].take() {
            for &l in ls.iter() {
                match self.bind_scope {
                    Some(d) => self.in_scope_at(l, d),
                    None => self.in_scope(l),
                }
            }
        }
    }

    /// `if let` / `while let` / `let else`: falls through on a match (the
    /// bindings made), jumps to `else_bb` otherwise.
    pub fn refutable(&mut self, pat: PatId, place: Place, else_bb: Bb, span: Sp) {
        let ls = self.refutable_binds(pat, place, else_bb, span);
        self.scope_binds(&ls);
    }

    /// `refutable`, but the bindings' locals are returned instead of put
    /// in a scope (`let`-`else`: not before its `else` block).
    pub fn refutable_binds(&mut self, pat: PatId, place: Place, else_bb: Bb, span: Sp) -> Vec<Local> {
        let ok = self.new_block();
        let mut cx = Cx { arm_bbs: alloc::vec![ok], arm_locals: alloc::vec![None], fail: Fail::Goto(else_bb), span, fakes: Vec::new(), work: 0, starts: Vec::new(), edges: Vec::new(), shadow: 0 };
        let rows = alloc::vec![Row { tests: alloc::vec![Test { place, pat, norm: false }], binds: Vec::new(), subs: Vec::new(), arm: 0, guard: None, key: alloc::vec![0], more: false }];
        self.compile(rows, &mut cx);
        self.false_edge_targets(&cx);
        self.cur = ok;
        cx.arm_locals[0].take().unwrap_or_default()
    }

    /// Bindings' locals into `bind_scope` (or the innermost scope).
    pub fn scope_binds(&mut self, ls: &[Local]) {
        for &l in ls.iter() {
            match self.bind_scope {
                Some(d) => self.in_scope_at(l, d),
                None => self.in_scope(l),
            }
        }
    }

    // ------------------------------------------------------------ rows

    /// Expands the irrefutable structure of `r`'s tests; or-patterns give
    /// one row per alternative, in order.
    fn expand(&mut self, mut r: Row, out: &mut Vec<Row>) {
        let mut i = 0;
        while i < r.tests.len() {
            if r.tests[i].norm {
                i += 1;
                continue;
            }
            let Test { place, pat, .. } = r.tests[i].clone();
            let mut place = place;
            for _ in 0..self.t.pat_derefs[pat.index()] {
                place.proj.push(Proj::Deref);
            }
            let pk = self.ast[pat].kind;
            let mut repl: Vec<Test> = Vec::new();
            match pk {
                PatKind::Paren(x) => repl.push(Test { place, pat: x, norm: false }),
                PatKind::Wild | PatKind::Rest | PatKind::Err | PatKind::Macro(_) => {}
                PatKind::Slice(pats) => {
                    let ty = self.t.pat_ty[pat.index()];
                    match *self.s.tcx.kind(ty) {
                        // an array's shape is known: element tests
                        TyKind::Array(_, n) => {
                            let pats: &'a [PatId] = { let a: &'a Ast = self.ast; a.list(pats) };
                            self.elem_tests(&pats, &place, Some(n as u32), n as u32, &mut repl, &mut r.subs);
                        }
                        _ => repl.push(Test { place, pat, norm: true }),
                    }
                }
                PatKind::Ident { sub, .. } => match self.t.pat_res[pat.index()] {
                    PRes::Binding(v) => {
                        // `x @ sub`: rustc binds sub's bindings first (a
                        // by-value `x` would move what they copy or borrow).
                        // A binding inside `x`'s pattern has a place that
                        // extends `x`'s, so it goes before it.
                        let at = r.binds.iter().position(|(_, p)| p.local == place.local && place.proj.starts_with(&p.proj)).unwrap_or(r.binds.len());
                        r.binds.insert(at, (v, place.clone()));
                        if let Some(s) = sub {
                            repl.push(Test { place, pat: s, norm: false });
                        }
                    }
                    _ => repl.push(Test { place, pat, norm: true }),
                },
                PatKind::Tuple(pats) => {
                    let pats: &'a [PatId] = { let a: &'a Ast = self.ast; a.list(pats) };
                    let n = match self.s.tcx.kind(self.t.pat_ty[pat.index()]) {
                        TyKind::Tuple(ts) => ts.len(),
                        _ => pats.len(),
                    };
                    self.fields_of(&pats, n, &place, &mut repl);
                }
                PatKind::TupleStruct(..) | PatKind::Struct(..) | PatKind::Path(_)
                    if matches!(self.t.pat_res[pat.index()], PRes::Ctor(a, _) if self.s.tcx.adt(a).kind == AdtKind::Struct) =>
                {
                    self.ctor_fields(pat, &place, None, &mut repl);
                }
                PatKind::Ref(_, x) => repl.push(Test { place: proj(&place, Proj::Deref), pat: x, norm: false }),
                PatKind::Or(alts) => {
                    let alts: &'a [PatId] = { let a: &'a Ast = self.ast; a.list(alts) };
                    // literals and ranges at an integer, under a guard: one
                    // test of the set (rustc's merged trivial subcandidates),
                    // so the guard is built once, not per alternative
                    let int = matches!(self.s.tcx.kind(self.t.pat_ty[pat.index()]), TyKind::Int(_) | TyKind::Char | TyKind::Bool);
                    if r.guard.is_some() && int && alts.iter().all(|&x| matches!(self.ast[x].kind, PatKind::Lit(_) | PatKind::Range(..))) {
                        repl.push(Test { place, pat, norm: true });
                        let n = repl.len();
                        r.tests.splice(i..i + 1, repl);
                        i += n;
                        continue;
                    }
                    for (k, &alt) in alts.iter().enumerate() {
                        let mut r2 = r.clone();
                        r2.tests[i] = Test { place: place.clone(), pat: alt, norm: false };
                        r2.key.push(k as u32);
                        r2.more |= k + 1 < alts.len();
                        self.expand(r2, out);
                    }
                    return;
                }
                _ => repl.push(Test { place, pat, norm: true }),
            }
            let n = repl.len();
            r.tests.splice(i..i + 1, repl);
            let _ = n;
        }
        out.push(r);
    }

    /// Field tests of a tuple-like list of subpatterns (with `..`).
    fn fields_of(&mut self, pats: &[PatId], n: usize, place: &Place, out: &mut Vec<Test>) {
        let rest = pats.iter().position(|&x| matches!(self.ast[x].kind, PatKind::Rest));
        match rest {
            None => {
                for (i, &x) in pats.iter().enumerate() {
                    out.push(Test { place: proj(place, Proj::Field(i as u32)), pat: x, norm: false });
                }
            }
            Some(r) => {
                let after = pats.len() - r - 1;
                for (i, &x) in pats[..r].iter().enumerate() {
                    out.push(Test { place: proj(place, Proj::Field(i as u32)), pat: x, norm: false });
                }
                for (j, &x) in pats[r + 1..].iter().enumerate() {
                    let fi = (n - after + j) as u32;
                    out.push(Test { place: proj(place, Proj::Field(fi)), pat: x, norm: false });
                }
            }
        }
    }

    /// The field tests of a constructor pattern; `downcast`: the variant.
    fn ctor_fields(&mut self, pat: PatId, place: &Place, downcast: Option<u32>, out: &mut Vec<Test>) {
        let PRes::Ctor(a, v) = self.t.pat_res[pat.index()] else { return };
        let base = match downcast {
            Some(d) => proj(place, Proj::Downcast(d)),
            None => place.clone(),
        };
        let n = self.s.tcx.adt(a).variants[v as usize].fields.len();
        match self.ast[pat].kind {
            PatKind::TupleStruct(_, pats) => {
                let pats: &'a [PatId] = { let a: &'a Ast = self.ast; a.list(pats) };
                self.fields_of(&pats, n, &base, out);
            }
            PatKind::Struct(_, fps, _) => {
                for &fp in { let a: &'a Ast = self.ast; a.list(fps) }.iter() {
                    let fields = &self.s.tcx.adt(a).variants[v as usize].fields;
                    let idx = match fp.name {
                        Member::Named(nm) => fields.iter().position(|f| f.name == Some(nm)),
                        Member::Index(i) => Some(i as usize),
                    };
                    if let Some(i) = idx {
                        out.push(Test { place: proj(&base, Proj::Field(i as u32)), pat: fp.pat, norm: false });
                    }
                }
            }
            _ => {}
        }
    }

    /// The places a match with guards fake-borrows for `pat` at `place`,
    /// as rustc's FakeBorrowCollector over its match pairs: each place a
    /// pattern tests (a variant of an enum with more than one, a constant,
    /// a range short of the whole domain, a slice length) and its prefixes
    /// ending before a deref; for a binding, only those prefixes.
    /// Irrefutable structure tests nothing.
    fn fake_walk(&mut self, pat: PatId, mut place: Place, out: &mut Vec<Place>) {
        for _ in 0..self.t.pat_derefs[pat.index()] {
            place.proj.push(Proj::Deref);
        }
        let mut tests = Vec::new();
        let mut tested = false;
        match self.ast[pat].kind {
            PatKind::Paren(x) => tests.push(Test { place: place.clone(), pat: x, norm: false }),
            PatKind::Wild | PatKind::Rest | PatKind::Err | PatKind::Macro(_) => {}
            PatKind::Ident { sub, .. } if matches!(self.t.pat_res[pat.index()], PRes::Binding(_)) => {
                if let Some(s) = sub {
                    self.fake_walk(s, place.clone(), out);
                }
                fake_deref_prefixes(&place, out);
            }
            PatKind::Tuple(pats) => {
                let pats: &'a [PatId] = { let a: &'a Ast = self.ast; a.list(pats) };
                let n = match self.s.tcx.kind(self.t.pat_ty[pat.index()]) {
                    TyKind::Tuple(ts) => ts.len(),
                    _ => pats.len(),
                };
                self.fields_of(&pats, n, &place, &mut tests);
            }
            PatKind::Ref(_, x) => tests.push(Test { place: proj(&place, Proj::Deref), pat: x, norm: false }),
            PatKind::Or(alts) => {
                for &alt in { let a: &'a Ast = self.ast; a.list(alts) }.iter() {
                    self.fake_walk(alt, place.clone(), out);
                }
            }
            PatKind::Slice(pats) => {
                let pats: &'a [PatId] = { let a: &'a Ast = self.ast; a.list(pats) };
                let mut subs = Vec::new();
                match *self.s.tcx.kind(self.t.pat_ty[pat.index()]) {
                    TyKind::Array(_, n) => self.elem_tests(&pats, &place, Some(n as u32), n as u32, &mut tests, &mut subs),
                    _ => {
                        let rest = pats.iter().any(|&x| crate::sema::typeck::is_rest_pat(self.ast, x));
                        tested = !(rest && pats.len() == 1);
                        let fixed = (pats.len() - rest as usize) as u32;
                        self.elem_tests(&pats, &place, None, fixed, &mut tests, &mut subs);
                    }
                }
                if !subs.is_empty() {
                    fake_deref_prefixes(&place, out);
                }
            }
            PatKind::Lit(_) => tested = true,
            PatKind::Range(..) => {
                let ty = self.t.pat_ty[pat.index()];
                let (lo, hi) = self.int_domain(ty);
                let t = Test { place: place.clone(), pat, norm: true };
                tested = self.head(&t, ty) != Some(Head::Range(lo, hi)) || !matches!(self.s.tcx.kind(ty), TyKind::Int(_) | TyKind::Char);
            }
            _ => match self.t.pat_res[pat.index()] {
                PRes::Ctor(a, v) => {
                    let enum_ = self.s.tcx.adt(a).kind == AdtKind::Enum;
                    tested = enum_ && self.s.tcx.adt(a).variants.len() > 1;
                    self.ctor_fields(pat, &place, if enum_ { Some(v) } else { None }, &mut tests);
                }
                PRes::Const(_) => tested = true,
                _ => {}
            },
        }
        if tested {
            if !out.contains(&place) {
                out.push(place.clone());
            }
            fake_deref_prefixes(&place, out);
        }
        for t in tests {
            self.fake_walk(t.pat, t.place, out);
        }
    }

    /// The value of a literal or const pattern end.
    fn pat_value(&mut self, e: ExprId) -> Option<Head> {
        let ex = self.ast[self.peel_e(e)];
        match ex.kind {
            ExprKind::Lit(l) => self.lit_head(e, l, false),
            ExprKind::Unary(crate::syntax::ast::UnOp::Neg, x) => {
                let x = self.peel_e(x);
                match self.ast[x].kind {
                    ExprKind::Lit(l) => self.lit_head(x, l, true),
                    _ => None,
                }
            }
            ExprKind::Path(_) => match self.t.res(self.peel_e(e)) {
                Res::Const(c) => {
                    let v = self.s.const_value(c)?;
                    self.cval_head(&v)
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn peel_e(&self, mut e: ExprId) -> ExprId {
        while let ExprKind::Paren(x) = self.ast[e].kind {
            e = x;
        }
        e
    }

    fn lit_head(&mut self, e: ExprId, l: crate::syntax::ast::Lit, neg: bool) -> Option<Head> {
        let text = self.s.lit_text(self.file, self.sp(e)).to_vec();
        Some(match l.kind {
            LitKind::Int if !matches!(l.suffix, Suffix::F32 | Suffix::F64) => {
                let v = lit::int_value(&text).unwrap_or(0) as i128;
                if matches!(self.s.tcx.kind(self.ety(e)), TyKind::Float(_)) {
                    Head::Float(if neg { -(v as f64) } else { v as f64 })
                } else {
                    let v = if neg { -v } else { v };
                    Head::Range(v, v)
                }
            }
            LitKind::Int | LitKind::Float => {
                // an f32 pattern is rounded once, to f32
                let f = match self.s.tcx.kind(self.ety(e)) {
                    TyKind::Float(FloatTy::F32) => lit::float_value_f32(&text, l.suffix) as f64,
                    _ => lit::float_value(&text, l.suffix),
                };
                Head::Float(if neg { -f } else { f })
            }
            LitKind::Bool(b) => Head::Range(b as i128, b as i128),
            LitKind::Char | LitKind::Byte => {
                let c = lit::char_value(&text) as i128;
                Head::Range(c, c)
            }
            // (G146: a byte string's bytes, compared as a str's)
            LitKind::Str | LitKind::ByteStr => {
                let mut out = Vec::new();
                lit::str_value(&text, &mut out);
                Head::Str(out)
            }
            _ => return None,
        })
    }

    fn cval_head(&mut self, v: &CVal) -> Option<Head> {
        Some(match v {
            CVal::Int(i) => Head::Range(*i, *i),
            CVal::Bool(b) => Head::Range(*b as i128, *b as i128),
            CVal::Char(c) => Head::Range(*c as i128, *c as i128),
            CVal::Float(f) => Head::Float(*f),
            CVal::Str(d) => match &self.s.tcx.data[d.0 as usize] {
                crate::ty::DataDef::Bytes(b) => Head::Str(b.clone()),
                _ => return None,
            },
            CVal::Variant(v, xs) if xs.is_empty() => Head::Variant(*v),
            _ => return None,
        })
    }

    /// The domain of an integer-like type.
    fn int_domain(&self, ty: TyId) -> (i128, i128) {
        match *self.s.tcx.kind(ty) {
            TyKind::Int(it) => int_range(it),
            TyKind::Char => (0, 0x10ffff),
            TyKind::Bool => (0, 1),
            _ => (0, 0),
        }
    }

    fn head(&mut self, t: &Test, ty: TyId) -> Option<Head> {
        let pat = t.pat;
        match self.ast[pat].kind {
            PatKind::Lit(e) => self.pat_value(e),
            PatKind::Range(a, b, limits) => {
                let (dmin, dmax) = self.int_domain(ty);
                let lo = match a {
                    Some(x) => match self.pat_value(x)? {
                        Head::Range(v, _) => v,
                        _ => return None,
                    },
                    None => dmin,
                };
                let hi = match b {
                    Some(x) => match self.pat_value(x)? {
                        Head::Range(v, _) => {
                            if limits == RangeLimits::HalfOpen {
                                v - 1
                            } else {
                                v
                            }
                        }
                        _ => return None,
                    },
                    None => dmax,
                };
                Some(Head::Range(lo, hi))
            }
            _ => match self.t.pat_res[pat.index()] {
                PRes::Ctor(_, v) => Some(Head::Variant(v)),
                PRes::Const(c) => {
                    let v = self.s.const_value(c)?;
                    self.cval_head(&v)
                }
                _ => None,
            },
        }
    }

    // ------------------------------------------------------------ the tree

    fn compile(&mut self, rows: Vec<Row>, cx: &mut Cx) {
        let shadow = cx.shadow;
        self.compile_rows(rows, cx);
        cx.shadow = shadow;
    }

    /// The imaginary targets of the false edges, as rustc's
    /// lower_match_tree: a leaf's go to the next leaf's start (its
    /// next_candidate_start_block: the first start after its key that
    /// isn't an alternative inside it); the last leaf's, of an `if let` or
    /// `let else`, to the failure block, of a `match` or `let`, nowhere.
    fn false_edge_targets(&mut self, cx: &Cx) {
        for (b, key) in cx.edges.iter() {
            let after = cx.starts.partition_point(|x| x.0 <= *key);
            let next = cx.starts[after..].iter().find(|(k, _)| !k.starts_with(key)).map(|&(_, b)| b);
            let next = next.or(match cx.fail {
                Fail::Goto(f) => Some(f),
                Fail::Error(_) => None,
            });
            let t = &mut self.sc.blks[b.0 as usize].term.kind;
            if let TermKind::FalseEdge { real, .. } = *t {
                *t = match next {
                    Some(imaginary) => TermKind::FalseEdge { real, imaginary },
                    None => TermKind::Goto(real),
                };
            }
        }
    }

    /// A false edge from the current block, its imaginary target set later
    /// (`false_edge_targets`); the code goes on in its real one. None when
    /// no leaf can follow row `r` (the last arm's last alternative, of a
    /// `match` or `let`): the code that runs has no extra block.
    fn false_edge(&mut self, r: &Row, cx: &mut Cx) {
        if r.arm + 1 >= cx.arm_bbs.len() && !r.more && matches!(cx.fail, Fail::Error(_)) {
            return;
        }
        let key = &r.key;
        let from = self.cur;
        let real = self.new_block();
        self.term(TermKind::FalseEdge { real, imaginary: real }, cx.span);
        cx.edges.push((from, key.to_vec()));
        self.cur = real;
    }

    /// G180: the rows' tree, by compile_level, whose string and float
    /// tests (switch_eq) hand back the rows that fail them for the next
    /// level here, in a loop: a recursion per such arm was ~1 KiB of board
    /// stack each. `pend` holds each such level's continuation: its rows
    /// after the switch (`rest`) and the `cx.shadow` that compile() would
    /// restore.
    fn compile_rows(&mut self, rows: Vec<Row>, cx: &mut Cx) {
        let mut pend: Vec<(Rest, u32)> = Vec::new();
        let mut rows = rows;
        let mut fresh = true;
        loop {
            match self.compile_level(rows, fresh, cx) {
                Some((no, rest)) => {
                    pend.push((rest, cx.shadow));
                    (rows, fresh) = (no, true);
                }
                None => loop {
                    let Some((rest, shadow)) = pend.pop() else { return };
                    cx.shadow = shadow;
                    if let Some((r, rb, fail)) = rest {
                        cx.fail = fail;
                        self.cur = rb;
                        (rows, fresh) = (r, false);
                        break;
                    }
                },
            }
        }
    }

    /// compile_rows's level: the tree of `rows` (counted and expanded when
    /// `fresh`; a level's `rest` isn't), until a string or float test
    /// leaves rows to try next: then those, and this level's `rest`.
    fn compile_level(&mut self, rows: Vec<Row>, fresh: bool, cx: &mut Cx) -> Option<(Vec<Row>, Rest)> {
        let mut rows = rows;
        if fresh {
            cx.work += rows.len() as u64;
            if cx.work > PATTERN_COMPLEXITY_LIMIT {
                if cx.work - (rows.len() as u64) <= PATTERN_COMPLEXITY_LIMIT {
                    self.s.error(self.file, cx.span, None, String::from("reached pattern complexity limit"));
                }
                self.term(TermKind::Unreachable, cx.span);
                return None;
            }
            let mut rows0 = Vec::new();
            for r in rows {
                self.expand(r, &mut rows0);
            }
            rows = rows0;
        }
        loop {
            if rows.is_empty() {
                self.fail(cx, "_");
                return None;
            }
            // the first time this row is the first: its start, an empty
            // block for the false edges into it (the current one when
            // nothing is in it yet). The very first row's is never a
            // target.
            let at = cx.starts.binary_search_by(|x| x.0.cmp(&rows[0].key));
            if let (true, Err(at)) = (rows[0].key.iter().any(|&k| k != 0), at) {
                if self.sc.blks[self.cur.0 as usize].head.2 != 0 {
                    let b = self.new_block();
                    self.goto(b, cx.span);
                    self.cur = b;
                }
                cx.starts.insert(at, (rows[0].key.clone(), self.cur));
            }
            if rows[0].tests.is_empty() {
                let r = rows.remove(0);
                // the pre-binding block: a false edge to the next leaf's
                // start, so borrowck sees the later arms' tests (and
                // guards and bodies) as reachable from here
                self.false_edge(&r, cx);
                let (locals, deferred) = self.bind_row(&r);
                if cx.arm_locals[r.arm].is_none() {
                    cx.arm_locals[r.arm] = Some(locals.clone());
                }
                match r.guard {
                    None => {
                        let target = cx.arm_bbs[r.arm];
                        self.goto(target, cx.span);
                        // the rows after it never run, but rustc lowers
                        // them (from an unreachable block) for the false
                        // edges into them
                        if rows.is_empty() {
                            return None;
                        }
                        cx.shadow += 1;
                        continue;
                    }
                    Some(g) => {
                        // the deferred by-value bindings, by reference in
                        // the guard
                        let g0 = self.guard_refs.len();
                        let mut refs = Vec::new();
                        for (v, place) in deferred.iter() {
                            let vt = self.t.vars[*v as usize].ty;
                            let rt = self.ty(TyKind::Ref(Mutbl::Not, vt));
                            let rl = self.new_local(rt, LocalKind::Temp, false, None, cx.span);
                            self.stmt(StmtKind_::StorageLive(rl), cx.span);
                            self.assign(Place::local(rl), Rvalue::Ref(BorrowKind::Shared, place.clone()), cx.span);
                            self.guard_refs.push((*v, rl));
                            refs.push(rl);
                        }
                        for i in 0..cx.fakes.len() {
                            let (fl, fp) = cx.fakes[i].clone();
                            self.assign(Place::local(fl), Rvalue::Ref(BorrowKind::Fake, fp), cx.span);
                        }
                        let no = self.new_block();
                        // A guard is lowered once per row that reaches it
                        // (a range arm is a row in each segment it covers):
                        // the variables its own `let`s declare get fresh
                        // locals in each copy, so every copy has their
                        // StorageLive, scope and drops (`var` makes them
                        // only on first use).
                        let declared: Vec<bool> = self.var_local.iter().map(|x| x.is_some()).collect();
                        self.push_scope();
                        self.cond(g, no);
                        for i in 0..self.var_local.len() {
                            if !declared.get(i).copied().unwrap_or(false) {
                                self.var_local[i] = None;
                            }
                        }
                        self.guard_refs.truncate(g0);
                        // the guard passed: the fake borrows end here, and
                        // the by-value bindings' guard references are read
                        // (so the guard can't have written their places)
                        for i in 0..cx.fakes.len() {
                            self.stmt(StmtKind_::FakeRead(Place::local(cx.fakes[i].0)), cx.span);
                        }
                        for &rl in refs.iter() {
                            self.stmt(StmtKind_::FakeRead(Place::local(rl)), cx.span);
                        }
                        self.pop_scope(cx.span);
                        for &rl in refs.iter().rev() {
                            self.stmt(StmtKind_::StorageDead(rl), cx.span);
                        }
                        for (v, place) in deferred.iter() {
                            self.bind_one(*v, place.clone());
                        }
                        let target = cx.arm_bbs[r.arm];
                        self.goto(target, cx.span);
                        self.cur = no;
                        for &rl in refs.iter().rev() {
                            self.stmt(StmtKind_::StorageDead(rl), cx.span);
                        }
                        for &l in locals.iter().rev() {
                            if !deferred.iter().any(|d| self.var_local[d.0 as usize] == Some(l)) {
                                self.stmt(StmtKind_::StorageDead(l), cx.span);
                            }
                        }
                        // the guard failed: a false edge to the next leaf's
                        // start too (rustc's new_otherwise)
                        self.false_edge(&r, cx);
                        continue;
                    }
                }
            }
            let t0 = rows[0].tests[0].clone();
            // the rows from the first that doesn't test t0's place on are
            // compiled once, where the earlier ones fail (rustc's remaining
            // candidates), not again in each of the switch's branches: a
            // guard in them would be lowered once per case before it. Only
            // where no exhaustiveness error can come from them (they don't
            // know what the earlier rows matched; rustc's check is a pass
            // of its own): a failure that goes somewhere, or a catch-all
            // row among them.
            let mut split = rows.iter().position(|r| self.test_at(r, &t0.place).is_none());
            // and after a guarded row the switch would cut into segments
            // (`p @ 0..=99 if g` beside `3..=53`): its guard once, the rows
            // after it once (rustc's binary range test sorts them so)
            if let Some(g) = self.guard_split(&rows, &t0.place) {
                split = Some(split.map_or(g, |s| s.min(g)));
            }
            let rest = match split {
                Some(k) if matches!(cx.fail, Fail::Goto(_)) || rows[k..].iter().any(|r| r.tests.is_empty() && r.guard.is_none()) => {
                    let rest = rows.split_off(k);
                    let rb = self.new_block();
                    Some((rest, rb, core::mem::replace(&mut cx.fail, Fail::Goto(rb))))
                }
                _ => None,
            };
            let ty = self.place_ty(&t0.place);
            let no = match self.s.tcx.kind(ty).clone() {
                TyKind::Adt(a, args) if self.s.tcx.adt(a).kind == AdtKind::Enum => {
                    self.switch_variant(rows, &t0.place, a, args, cx);
                    None
                }
                TyKind::Int(_) | TyKind::Char | TyKind::Bool => {
                    self.switch_int(rows, &t0.place, ty, cx);
                    None
                }
                // (G146: `&[u8]` and `&[u8; N]` against byte strings)
                TyKind::Ref(_, i) if matches!(*self.s.tcx.kind(i), TyKind::Str | TyKind::Slice(_) | TyKind::Array(..)) => self.switch_eq(rows, &t0.place, ty, cx),
                TyKind::Float(_) => self.switch_eq(rows, &t0.place, ty, cx),
                TyKind::Slice(_) => {
                    self.switch_len(rows, &t0.place, cx);
                    None
                }
                _ => {
                    self.s.unsupported(self.file, self.ast[t0.pat].sp, "this pattern");
                    self.term(TermKind::Unreachable, cx.span);
                    None
                }
            };
            if let Some(no) = no {
                return Some((no, rest));
            }
            let Some((r, rb, fail)) = rest else { return None };
            cx.fail = fail;
            self.cur = rb;
            rows = r;
        }
    }

    /// One past the first guarded row whose range at `place` (an integer,
    /// char or bool) another row's bound cuts, if rows follow it.
    fn guard_split(&mut self, rows: &[Row], place: &Place) -> Option<usize> {
        let ty = self.place_ty(place);
        if !matches!(self.s.tcx.kind(ty), TyKind::Int(_) | TyKind::Char | TyKind::Bool) || !rows.iter().any(|r| r.guard.is_some()) {
            return None;
        }
        let mut rg = Vec::new();
        for r in rows {
            let h = match self.test_at(r, place) {
                Some(i) => self.ranges(&r.tests[i], ty),
                None => Vec::new(),
            };
            rg.push(h);
        }
        (0..rows.len().saturating_sub(1)).find(|&k| rows[k].guard.is_some() && rg[k].iter().any(|&(lo, hi)| rg.iter().flatten().any(|&(a, b)| lo < a && a <= hi || lo <= b && b < hi))).map(|k| k + 1)
    }

    fn fail(&mut self, cx: &Cx, witness: &str) {
        if cx.shadow > 0 {
            self.term(TermKind::Unreachable, cx.span);
            return;
        }
        match cx.fail {
            Fail::Goto(b) => self.goto(b, cx.span),
            Fail::Error(code) => {
                if !self.match_failed {
                    self.match_failed = true;
                    let m = if code == "E0005" {
                        cat(&["refutable pattern in local binding: `", witness, "` not covered"])
                    } else {
                        cat(&["non-exhaustive patterns: `", witness, "` not covered"])
                    };
                    self.s.error(self.file, cx.span, Some(code), m);
                }
                self.term(TermKind::Unreachable, cx.span);
            }
        }
    }

    /// Binds row `r`'s variables, all but (with a guard) its by-value
    /// bindings: those are returned, for after the guard, which sees them
    /// through shared references (rustc's, Copy or not). The locals are
    /// all of the row's.
    fn bind_row(&mut self, r: &Row) -> (Vec<Local>, Vec<(VarId, Place)>) {
        let mut out = Vec::new();
        let mut deferred = Vec::new();
        for (v, place) in r.binds.iter() {
            let vi = self.t.vars[*v as usize];
            if r.guard.is_some() && vi.by_ref.is_none() {
                out.push(self.var_decl(*v));
                deferred.push((*v, place.clone()));
                continue;
            }
            out.push(self.bind_one(*v, place.clone()));
        }
        for (v, place, pre, suf) in r.subs.iter() {
            let l = self.var_decl(*v);
            self.stmt(StmtKind_::StorageLive(l), self.body.locals[l.0 as usize].span);
            let vi = self.t.vars[*v as usize];
            // the elements between the prefix and the suffix, as MIR's
            // Subslice: `[T; n - pre - suf]` of an array, `[T]` of a slice
            let bt = self.place_ty(place);
            let sub = match *self.s.tcx.kind(bt) {
                TyKind::Array(_, n) => Proj::Subslice { from: *pre, to: n as u32 - *suf, from_end: false },
                _ => Proj::Subslice { from: *pre, to: *suf, from_end: true },
            };
            let sp = proj(place, sub);
            let rv = match vi.by_ref {
                Some(Mutbl::Mut) => Rvalue::Ref(BorrowKind::Mut, sp),
                Some(Mutbl::Not) => Rvalue::Ref(BorrowKind::Shared, sp),
                None => Rvalue::Use(self.use_place_sp(sp, vi.ty, vi.sp)),
            };
            self.assign(Place::local(l), rv, vi.sp);
            out.push(l);
        }
        (out, deferred)
    }

    /// StorageLive and the binding of variable `v` to `place`.
    fn bind_one(&mut self, v: VarId, place: Place) -> Local {
        let l = self.var_decl(v);
        self.stmt(StmtKind_::StorageLive(l), self.body.locals[l.0 as usize].span);
        let vi = self.t.vars[v as usize];
        let rv = match vi.by_ref {
            Some(Mutbl::Mut) => Rvalue::Ref(BorrowKind::Mut, place.clone()),
            Some(Mutbl::Not) => Rvalue::Ref(BorrowKind::Shared, place.clone()),
            None => Rvalue::Use(self.use_place_sp(place, vi.ty, vi.sp)),
        };
        self.assign(Place::local(l), rv, vi.sp);
        l
    }

    /// Splits `rows` on the test of `place`: for each row, None if it has
    /// no test there, else the index of that test.
    fn test_at(&self, r: &Row, place: &Place) -> Option<usize> {
        r.tests.iter().position(|t| t.place == *place)
    }

    fn switch_variant(&mut self, rows: Vec<Row>, place: &Place, a: crate::ty::AdtId, args: Vec<TyId>, cx: &mut Cx) {
        let span = cx.span;
        let nv = self.s.tcx.adt(a).variants.len();
        let isz = self.s.p.isize_;
        let mut covered = alloc::vec![false; nv];
        let mut heads: Vec<Option<(usize, Head)>> = Vec::new();
        let pty = self.place_ty(place);
        for r in rows.iter() {
            match self.test_at(r, place) {
                Some(i) => {
                    let h = self.head(&r.tests[i], pty).unwrap_or(Head::Variant(u32::MAX));
                    if let Head::Variant(v) = h {
                        if (v as usize) < nv {
                            covered[v as usize] = true;
                        }
                    }
                    heads.push(Some((i, h)));
                }
                None => heads.push(None),
            }
        }
        let defaults: Vec<Row> = rows.iter().zip(heads.iter()).filter(|(_, h)| h.is_none()).map(|(r, _)| r.clone()).collect();
        let mut targets = Vec::new();
        let mut work = Vec::new();
        for v in 0..nv {
            if !covered[v] {
                continue;
            }
            let mut rv = Vec::new();
            for (r, h) in rows.iter().zip(heads.iter()) {
                match h {
                    None => rv.push(r.clone()),
                    Some((i, Head::Variant(w))) if *w as usize == v => {
                        let mut r2 = r.clone();
                        let t = r2.tests.remove(*i);
                        let mut sub = Vec::new();
                        self.ctor_fields(t.pat, &t.place, Some(v as u32), &mut sub);
                        for (k, s) in sub.into_iter().enumerate() {
                            r2.tests.insert(*i + k, s);
                        }
                        rv.push(r2);
                    }
                    _ => {}
                }
            }
            let bb = self.new_block();
            let discr = self.s.tcx.adt(a).variants[v].discr;
            targets.push(((discr as i32) as u32 as u64, bb));
            work.push((bb, rv));
        }
        let all = covered.iter().all(|&c| c);
        let otherwise = self.new_block();
        if nv == 1 && all {
            // a single-variant enum: no discriminant read (rustc's; so a
            // closure captures just the fields it binds, 1.1.1)
            self.goto(work[0].0, span);
        } else {
            let d = self.rv_temp(Rvalue::Discriminant(place.clone()), isz, span);
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets, otherwise }, span);
        }
        for (bb, rv) in work {
            self.cur = bb;
            self.compile(rv, cx);
        }
        self.cur = otherwise;
        if all {
            self.term(TermKind::Unreachable, span);
        } else if defaults.is_empty() {
            let v = covered.iter().position(|&c| !c).unwrap_or(0);
            let w = self.variant_witness(a, &args, v);
            self.fail(cx, &w);
        } else {
            self.compile(defaults, cx);
        }
    }

    fn variant_witness(&self, a: crate::ty::AdtId, _args: &[TyId], v: usize) -> String {
        let ad = self.s.tcx.adt(a);
        let vd = &ad.variants[v];
        let mut w = String::new();
        let builtin = Some(a) == self.s.tcx.lang.option || Some(a) == self.s.tcx.lang.result;
        if !builtin {
            w.push_str(self.s.name(ad.name));
            w.push_str("::");
        }
        w.push_str(self.s.name(vd.name));
        match self.s.adtinfo[a.0 as usize].ctors[v] {
            crate::sema::CtorKind::Tuple => {
                w.push('(');
                for i in 0..vd.fields.len() {
                    if i > 0 {
                        w.push_str(", ");
                    }
                    w.push('_');
                }
                w.push(')');
            }
            crate::sema::CtorKind::Named => w.push_str(" { .. }"),
            crate::sema::CtorKind::Unit => {}
        }
        w
    }

    /// The ranges test `t` (at an integer, char or bool `ty`) matches: one,
    /// or a merged or-pattern's (expand), clamped to the domain.
    fn ranges(&mut self, t: &Test, ty: TyId) -> Vec<(i128, i128)> {
        let (dmin, dmax) = self.int_domain(ty);
        let alts: Vec<PatId> = match self.ast[t.pat].kind {
            PatKind::Or(l) => self.ast.list(l).to_vec(),
            _ => alloc::vec![t.pat],
        };
        let mut out = Vec::new();
        for p in alts {
            if let Some(Head::Range(lo, hi)) = self.head(&Test { place: t.place.clone(), pat: p, norm: true }, ty) {
                if lo.max(dmin) <= hi.min(dmax) {
                    out.push((lo.max(dmin), hi.min(dmax)));
                }
            }
        }
        out
    }

    fn switch_int(&mut self, rows: Vec<Row>, place: &Place, ty: TyId, cx: &mut Cx) {
        let span = cx.span;
        let (dmin, dmax) = self.int_domain(ty);
        let mut heads: Vec<Option<(usize, Vec<(i128, i128)>)>> = Vec::new();
        let mut bounds: Vec<i128> = alloc::vec![dmin, dmax + 1];
        for r in rows.iter() {
            match self.test_at(r, place) {
                Some(i) => {
                    let rs = self.ranges(&r.tests[i], ty);
                    for &(lo, hi) in rs.iter() {
                        bounds.push(lo);
                        bounds.push(hi + 1);
                    }
                    heads.push(Some((i, rs)));
                }
                None => heads.push(None),
            }
        }
        sort_dedup(&mut bounds);
        // segments, each with the rows that cover it
        let mut segs: Vec<(i128, i128, Vec<u32>)> = Vec::new();
        for w in bounds.windows(2) {
            let (lo, hi) = (w[0], w[1] - 1);
            let mut set = Vec::new();
            for (k, h) in heads.iter().enumerate() {
                match h {
                    None => set.push(k as u32),
                    Some((_, rs)) if rs.iter().any(|&(a, b)| a <= lo && hi <= b) => set.push(k as u32),
                    _ => {}
                }
            }
            // merge with the previous segment if it has the same rows
            if let Some(last) = segs.last_mut() {
                if last.2 == set && last.1 + 1 == lo {
                    last.1 = hi;
                    continue;
                }
            }
            segs.push((lo, hi, set));
        }
        let default_set: Vec<u32> = heads.iter().enumerate().filter(|(_, h)| h.is_none()).map(|(k, _)| k as u32).collect();
        let is_char = *self.s.tcx.kind(ty) == TyKind::Char;
        let it = match *self.s.tcx.kind(ty) {
            TyKind::Int(it) => Some(it),
            _ => None,
        };
        let bits = |v: i128| -> u64 {
            match it {
                Some(it) => crate::sema::consts::int_bits(v, it),
                None => v as u64,
            }
        };
        let specialize = |b: &mut B, set: &[u32]| -> Vec<Row> {
            let mut out = Vec::new();
            for &k in set {
                let mut r = rows[k as usize].clone();
                if let Some((i, _)) = heads[k as usize] {
                    r.tests.remove(i);
                }
                out.push(r);
            }
            let _ = b;
            out
        };
        // a segment nobody covers: the surrogate gap of char is no value
        let missing = |lo: i128, hi: i128| -> bool { !(is_char && lo >= 0xd800 && hi <= 0xdfff) };
        let singles = segs.iter().all(|(lo, hi, set)| *set == default_set || lo == hi);
        if singles {
            // values with the same rows share one subtree (`43 | 65 if g`
            // lowers g once)
            let mut targets = Vec::new();
            let mut work: Vec<(Bb, &Vec<u32>)> = Vec::new();
            for (lo, _, set) in segs.iter() {
                if *set == default_set {
                    continue;
                }
                let bb = match work.iter().find(|w| w.1 == set) {
                    Some(w) => w.0,
                    None => {
                        let bb = self.new_block();
                        work.push((bb, set));
                        bb
                    }
                };
                targets.push((bits(*lo), bb));
            }
            let otherwise = self.new_block();
            self.term(TermKind::SwitchInt { discr: Operand::Copy(place.clone()), targets, otherwise }, span);
            for (bb, set) in work {
                self.cur = bb;
                let rv = specialize(self, set);
                self.compile(rv, cx);
            }
            self.cur = otherwise;
            let gap = segs.iter().find(|(lo, hi, set)| *set == default_set && missing(*lo, *hi)).map(|(lo, hi, _)| (*lo, *hi));
            if default_set.is_empty() {
                match gap {
                    Some((lo, hi)) => {
                        let w = self.int_witness(ty, lo, hi);
                        self.fail(cx, &w);
                    }
                    None => self.term(TermKind::Unreachable, span),
                }
            } else {
                let rv = specialize(self, &default_set);
                self.compile(rv, cx);
            }
            return;
        }
        // a chain of `<=` tests, one per segment boundary; segments with
        // the same rows share one subtree
        let p = self.s.p;
        let n = segs.len();
        let mut done: Vec<(Bb, &Vec<u32>)> = Vec::new();
        for (k, (lo, hi, set)) in segs.iter().enumerate() {
            let seen = if set.is_empty() { None } else { done.iter().find(|w| w.1 == set).map(|w| w.0) };
            let target = match seen {
                Some(bb) => bb,
                None => self.new_block(),
            };
            let mut resume = None;
            if k + 1 < n {
                let c = self.rv_temp(Rvalue::BinOp(BinOp::Le, Operand::Copy(place.clone()), self.c_int(ty, bits(*hi))), p.bool_, span);
                let next = self.new_block();
                self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, next)], otherwise: target }, span);
                resume = Some(next);
            } else {
                self.goto(target, span);
            }
            if seen.is_none() {
                self.cur = target;
                if set.is_empty() && missing(*lo, *hi) {
                    let w = self.int_witness(ty, *lo, *hi);
                    self.fail(cx, &w);
                } else if set.is_empty() {
                    self.term(TermKind::Unreachable, span);
                } else {
                    done.push((target, set));
                    let rv = specialize(self, set);
                    self.compile(rv, cx);
                }
            }
            if let Some(next) = resume {
                self.cur = next;
            }
        }
    }

    fn int_witness(&self, ty: TyId, lo: i128, hi: i128) -> String {
        let one = |v: i128| -> String {
            match *self.s.tcx.kind(ty) {
                TyKind::Bool => String::from(if v != 0 { "true" } else { "false" }),
                TyKind::Char => {
                    let mut s = String::from("'");
                    s.push(char::from_u32(v as u32).unwrap_or('?'));
                    s.push('\'');
                    s
                }
                TyKind::Int(it) => {
                    let (min, max) = int_range(it);
                    let name = crate::sema::int_name(it);
                    if v == min && it.signed() || v == max {
                        cat(&[name, if v == max { "::MAX" } else { "::MIN" }])
                    } else {
                        let mut s = String::new();
                        if v < 0 {
                            s.push('-');
                        }
                        s.push_str(&crate::sema::num(v.unsigned_abs() as u64));
                        s.push('_');
                        s.push_str(name);
                        s
                    }
                }
                _ => String::from("_"),
            }
        };
        if lo == hi {
            one(lo)
        } else {
            cat(&[&one(lo), "..=", &one(hi)])
        }
    }

    /// Equality tests against string or float constants, one at a time:
    /// the rows that fail this one are returned, for compile_rows to try
    /// next (None: none are left, and the failure is lowered).
    fn switch_eq(&mut self, rows: Vec<Row>, place: &Place, ty: TyId, cx: &mut Cx) -> Option<Vec<Row>> {
        let span = cx.span;
        let i0 = self.test_at(&rows[0], place).unwrap_or(0);
        let h0 = self.head(&rows[0].tests[i0], ty);
        let mut yes = Vec::new();
        let mut no = Vec::new();
        // (by move: a clone only of a row that goes both ways)
        for mut r in rows {
            match self.test_at(&r, place) {
                None => {
                    yes.push(r.clone());
                    no.push(r);
                }
                Some(i) => {
                    if self.head(&r.tests[i], ty) == h0 {
                        r.tests.remove(i);
                        yes.push(r);
                    } else {
                        no.push(r);
                    }
                }
            }
        }
        let p = self.s.p;
        let c = match h0 {
            Some(Head::Str(s)) => {
                let lit = self.c_str(&s);
                let f = self.str_eq_fn();
                // G146: a `&[u8; N]` (unsized) or `&[u8]` place as the
                // `&str` rs.str_eq takes
                let mut op = Operand::Copy(place.clone());
                if let TyKind::Ref(m, i) = *self.s.tcx.kind(ty) {
                    if let TyKind::Array(el, _) = *self.s.tcx.kind(i) {
                        let sl = self.ty(TyKind::Slice(el));
                        let st = self.ty(TyKind::Ref(m, sl));
                        op = Operand::Move(Place::local(self.rv_temp(Rvalue::Cast(CastKind::Unsize, op, st), st, span)));
                    }
                    if *self.s.tcx.kind(i) != TyKind::Str {
                        op = Operand::Move(Place::local(self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, op, p.str_ref), p.str_ref, span)));
                    }
                }
                self.call(f, alloc::vec![op, lit], span)
            }
            Some(Head::Float(f)) => {
                let TyKind::Float(ft) = *self.s.tcx.kind(ty) else { return None };
                let k = float_const(ty, ft, f);
                self.rv_temp(Rvalue::BinOp(BinOp::Eq, Operand::Copy(place.clone()), k), p.bool_, span)
            }
            _ => {
                self.s.unsupported(self.file, cx.span, "this pattern");
                return None;
            }
        };
        let ybb = self.new_block();
        let nbb = self.new_block();
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, nbb)], otherwise: ybb }, span);
        self.cur = ybb;
        self.compile(yes, cx);
        self.cur = nbb;
        if no.is_empty() {
            self.fail(cx, "_");
            return None;
        }
        Some(no)
    }
}

impl<'a> B<'a> {
    /// Element `k` of the array or slice at `base` (with `from_end`,
    /// element `len - k`), whose length is known to be `min` or more.
    fn elem_place(&self, base: &Place, from_end: bool, k: u32, min: u32) -> Place {
        proj(base, Proj::ConstIndex { offset: k, min_length: min, from_end })
    }

    /// The element tests of slice subpatterns `pats` at `base`: `len` is
    /// the length if known (an array, or a slice after its length test),
    /// else it is `min` or more.
    fn elem_tests(&mut self, pats: &[PatId], base: &Place, len: Option<u32>, min: u32, out: &mut Vec<Test>, subs: &mut Vec<(VarId, Place, u32, u32)>) {
        let min = len.unwrap_or(min);
        let rest = pats.iter().position(|&x| crate::sema::typeck::is_rest_pat(self.ast, x));
        let pre = rest.unwrap_or(pats.len());
        let suf = match rest {
            Some(r) => pats.len() - r - 1,
            None => 0,
        };
        for (i, &x) in pats[..pre].iter().enumerate() {
            let pl = self.elem_place(base, false, i as u32, min);
            out.push(Test { place: pl, pat: x, norm: false });
        }
        let Some(r) = rest else { return };
        if let PatKind::Ident { sub: Some(_), .. } = self.ast[pats[r]].kind {
            if let PRes::Binding(v) = self.t.pat_res[pats[r].index()] {
                subs.push((v, base.clone(), pre as u32, suf as u32));
            }
        }
        for (j, &x) in pats[r + 1..].iter().enumerate() {
            let pl = match len {
                Some(n) => self.elem_place(base, false, n - suf as u32 + j as u32, min),
                None => self.elem_place(base, true, (suf - j) as u32, min),
            };
            out.push(Test { place: pl, pat: x, norm: false });
        }
    }

    /// A slice place: a switch on its length. Lengths below `l` (longer
    /// than every fixed pattern, and than any prefix plus any suffix) are
    /// told apart; `l` and up is one case, where elements are counted from
    /// both ends.
    fn switch_len(&mut self, rows: Vec<Row>, place: &Place, cx: &mut Cx) {
        let span = cx.span;
        let p = self.s.p;
        // per row: None (no test here) or (test index, pats, fixed count, has rest)
        let mut shapes: Vec<Option<(usize, &'a [PatId], u32, bool)>> = Vec::new();
        let (mut max_fixed, mut max_pre, mut max_suf) = (0u32, 0u32, 0u32);
        let mut any_fixed = false;
        for r in rows.iter() {
            match self.test_at(r, place) {
                Some(i) => {
                    let PatKind::Slice(ps) = self.ast[r.tests[i].pat].kind else {
                        shapes.push(None);
                        continue;
                    };
                    let ps: &'a [PatId] = { let a: &'a Ast = self.ast; a.list(ps) };
                    let rest = ps.iter().position(|&x| crate::sema::typeck::is_rest_pat(self.ast, x));
                    let n = (ps.len() - rest.is_some() as usize) as u32;
                    match rest {
                        Some(k) => {
                            max_pre = max_pre.max(k as u32);
                            max_suf = max_suf.max((ps.len() - k - 1) as u32);
                        }
                        None => {
                            any_fixed = true;
                            max_fixed = max_fixed.max(n);
                        }
                    }
                    shapes.push(Some((i, ps, n, rest.is_some())));
                }
                None => shapes.push(None),
            }
        }
        let l = (max_pre + max_suf).max(if any_fixed { max_fixed + 1 } else { 0 });
        let d = self.rv_temp(Rvalue::Len(place.clone()), p.usize_, span);
        let mut targets = Vec::new();
        let mut bbs = Vec::new();
        for k in 0..l {
            let bb = self.new_block();
            targets.push((k as u64, bb));
            bbs.push(bb);
        }
        let big = self.new_block();
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets, otherwise: big }, span);
        for k in 0..=l {
            self.cur = if k < l { bbs[k as usize] } else { big };
            let exact = if k < l { Some(k) } else { None };
            let mut out = Vec::new();
            for (r, sh) in rows.iter().zip(shapes.iter()) {
                let Some((i, ps, n, has_rest)) = sh else {
                    out.push(r.clone());
                    continue;
                };
                let fits = match exact {
                    Some(k) => if *has_rest { *n <= k } else { *n == k },
                    None => *has_rest,
                };
                if !fits {
                    continue;
                }
                let mut r2 = r.clone();
                r2.tests.remove(*i);
                let mut sub = Vec::new();
                self.elem_tests(ps, place, exact, l, &mut sub, &mut r2.subs);
                for (j, t) in sub.into_iter().enumerate() {
                    r2.tests.insert(*i + j, t);
                }
                out.push(r2);
            }
            if out.is_empty() {
                let mut w = String::from("[");
                for j in 0..k {
                    if j > 0 {
                        w.push_str(", ");
                    }
                    w.push('_');
                }
                if exact.is_none() {
                    w.push_str(if k > 0 { ", .." } else { ".." });
                }
                w.push(']');
                self.fail(cx, &w);
            } else {
                self.compile(out, cx);
            }
        }
    }
}

fn sort_dedup(v: &mut Vec<i128>) {
    // insertion sort: few elements, and no driftsort text (see sort_diags)
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 && v[j - 1] > v[j] {
            v.swap(j - 1, j);
            j -= 1;
        }
    }
    v.dedup();
}

/// The prefixes of `place` that end just before one of its derefs (rustc's
/// fake_borrow_deref_prefixes), into `out`.
fn fake_deref_prefixes(place: &Place, out: &mut Vec<Place>) {
    for i in (0..place.proj.len()).rev() {
        if place.proj[i] == Proj::Deref {
            let p = Place { local: place.local, proj: place.proj[..i].to_vec() };
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
}
