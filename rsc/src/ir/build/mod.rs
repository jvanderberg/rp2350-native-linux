//! The IR builder: a type-checked body (the AST plus `sema::typeck::Tables`)
//! to a `Body`, following the conventions in `ir/mod.rs`. Owner:
//! workstream E.
//!
//! Lowering is MIR-builder style: `into(dest, e)` evaluates `e` into a
//! place, `operand(e)` gives an operand (a constant, a place read, or a
//! temporary), `place(e)` the place of a place expression. Code after
//! something that diverges goes into a fresh block with no predecessors;
//! such blocks are removed at the end.

mod clone;
mod closure;
mod drop;
mod eq;
mod fmt;
mod intrinsics;
mod matches;
mod ord;

pub use clone::{clone_fn, default_fn, from_fn, hash_fn, op_fn, str_fn};
pub use closure::{array_iter_fn, fn_call_decl, once_shim};
pub use eq::eq_fn;
pub use ord::cmp_fn;
pub use drop::{drop_glue, drops_to_calls};
pub use fmt::{debug_fn, display_fn, finish_synthesized_fns, fmt_impl_fn, str_eq_fn};
#[cfg(not(feature = "board"))]
pub use fmt::build_static_inits;

use alloc::vec::Vec;

use super::*;
use crate::diag::FileId;
use crate::sema::consts::int_bits;
use crate::sema::typeck::{Adjust, Builtin, Res, Tables, VarId};
use crate::sema::{cat, CVal, Sema};
use crate::syntax::ast::{self, Ast, BinOp as AB, BlockId, ExprId, ExprKind, LitKind, PatKind, RangeLimits, StmtKind, Suffix, UnOp as AU};
use crate::syntax::lit;
use crate::ty::{AdtKind, FloatTy, Mutbl, TyKind};

struct LoopFrame {
    expr: ExprId,
    brk: Bb,
    cont: Option<Bb>,
    dest: Place,
    depth: usize,
}

pub struct B<'a> {
    pub s: &'a mut Sema,
    pub ast: &'a Ast,
    pub t: &'a Tables,
    pub body: Body,
    pub cur: Bb,
    pub file: FileId,
    var_local: Vec<Option<Local>>,
    /// Storage scopes, flat: the locals to StorageDead when each ends, and
    /// where each scope's start in that list.
    scope_locals: Vec<Local>,
    scope_marks: Vec<u32>,
    loops: Vec<LoopFrame>,
    /// Temporary lifetime extension (rustc's): the borrow expressions of a
    /// `let` initializer that are extending, and the scope their operand's
    /// temporary lives in instead of the statement's.
    ext: Vec<ExprId>,
    ext_depth: usize,
    /// Set while lowering an extending borrow's operand: the scope the
    /// next value temporary goes to.
    ext_target: Option<usize>,
    /// The extended temporaries made so far (for `join_branches`).
    ext_made: Vec<Local>,
    /// The scope a `let` pattern's bindings go to (None: the innermost).
    pub bind_scope: Option<usize>,
    /// In a match guard: the by-value bindings not bound yet, each read
    /// through a shared reference to its place (rustc's guard binding).
    pub guard_refs: Vec<(VarId, Local)>,
    /// E0004/E0005 reported for the current match already.
    pub match_failed: bool,
    /// A `#[track_caller]` fn's hidden location argument.
    pub caller_loc: Option<Local>,
    /// Building a closure's body: its own variables (`ClosureTy::vars`);
    /// the others are captured, places rooted at a stand-in local each
    /// (`roots`: the variable, its local, its first mention) until the
    /// capture analysis rewrites them (closure.rs).
    outer: Option<(u32, u32)>,
    roots: Vec<(VarId, Local, u32)>,
    /// The blocks' terminators and every statement in emission order
    /// (with its block), made into `body.blocks` by `finish`.
    sc: Scratch,
}

/// The builder's buffers, kept in `Sema` between bodies. An open block's
/// statements are collected in chunks of `CHUNK` (each under the board
/// allocator's 2 KiB small-block limit, and reused); when the block gets
/// its terminator they are moved once into a Vec of their final size, and
/// the chunks go back for the next block. So only open blocks hold chunks,
/// there is no Vec doubling with its copies, and no allocation over 2 KiB
/// but a big block's own Vec (plan 4.3). The blocks themselves are in
/// pages of BLK_PAGE (G191: a fn of thousands of blocks had three Vecs
/// of them doubling, 1.4 MB, beside `finish`'s copy).
#[derive(Default)]
pub struct Scratch {
    blks: Blks,
    /// The chunks in use: statements and the next chunk of the block.
    chunks: Vec<(Vec<Stmt>, u32)>,
    /// Entries of `chunks` free for reuse.
    free: Vec<u32>,
    /// Empty chunks to reuse (at most SPARE).
    spare: Vec<Vec<Stmt>>,
    /// Per local: something borrows a place based on it (not through a
    /// Deref), so its storage markers stay.
    borrowed: Vec<bool>,
    locals: Vec<LocalDecl>,
}

/// A block being built: its terminator, its first and last chunk (NONE if
/// none) with how many statements they hold, and its statements so far,
/// once terminated.
struct Blk {
    term: Terminator,
    head: (u32, u32, u32),
    done: Vec<Stmt>,
}

/// The blocks, in pages of BLK_PAGE (each under the board allocator's 2
/// KiB small-block limit): no doubling copies, and `finish` frees each
/// page once it has moved its blocks out.
#[derive(Default)]
struct Blks {
    pages: Vec<Vec<Blk>>,
    n: usize,
}

const BLK_PAGE: usize = 16;

impl Blks {
    fn len(&self) -> usize {
        self.n
    }

    fn push(&mut self, b: Blk) {
        let p = self.n / BLK_PAGE;
        if p == self.pages.len() {
            self.pages.push(Vec::with_capacity(BLK_PAGE));
        }
        self.pages[p].push(b);
        self.n += 1;
    }

    /// Empty, the first page kept for the next body.
    fn clear(&mut self) {
        self.pages.truncate(1);
        if let Some(p) = self.pages.first_mut() {
            p.clear();
        }
        self.n = 0;
    }
}

impl core::ops::Index<usize> for Blks {
    type Output = Blk;
    fn index(&self, i: usize) -> &Blk {
        &self.pages[i / BLK_PAGE][i % BLK_PAGE]
    }
}

impl core::ops::IndexMut<usize> for Blks {
    fn index_mut(&mut self, i: usize) -> &mut Blk {
        &mut self.pages[i / BLK_PAGE][i % BLK_PAGE]
    }
}

impl Scratch {
    /// Drops the buffers grown over `SCRATCH_MAX` bytes.
    fn trim(&mut self) {
        fn t<T>(v: &mut Vec<T>) {
            if v.capacity() * core::mem::size_of::<T>() > SCRATCH_MAX {
                *v = Vec::new();
            }
        }
        t(&mut self.chunks);
        t(&mut self.free);
        t(&mut self.borrowed);
        t(&mut self.locals);
    }
}

/// The most each of the builder's buffers keeps between bodies.
const SCRATCH_MAX: usize = 64 * 1024;
const CHUNK: usize = 12;
/// A terminated block whose statements take more than this keeps its
/// (full) chunks until `finish`, which copies it once without the storage
/// markers it drops: no allocation over the board's 2 KiB small-block
/// limit for statements it then throws away.
const SEAL_MAX: usize = 2048;
const SPARE: usize = 32;
const NONE: u32 = u32::MAX;

/// Builds the IR of user function `f`, whose body expression is `e`.
pub fn build_fn(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, e: ExprId) -> Body {
    let fd = s.tcx.func(f);
    let (ret, params, file, span) = (fd.ret, fd.params.clone(), s.fninfo[f.0 as usize].file, ast[e].sp);
    let mut b = B::new(s, ast, t, f, file, span, ret);
    // the arguments' scope, around the body's: they are dropped last
    b.push_scope();
    for (i, &pt) in params.iter().enumerate() {
        let Some(&info) = b.s.fninfo[f.0 as usize].params.get(i) else {
            // `#[track_caller]`: the caller's location
            let l = b.new_local(pt, LocalKind::Arg, false, None, span);
            b.caller_loc = Some(l);
            continue;
        };
        let l = b.new_local(pt, LocalKind::Arg, info.mutable, info.name, info.sp);
        b.in_scope(l);
        if let Some(Some(v)) = t.params.get(i) {
            b.var_local[*v as usize] = Some(l);
        }
    }
    b.body.arg_count = params.len() as u32;
    b.push_scope();
    // G77: the parameters that are patterns, bound from their locals
    for &(i, p) in t.param_pats.iter() {
        b.irrefutable(p, Place::local(Local(1 + i)), span);
    }
    b.expr_into(Place::local(RETURN_PLACE), e);
    let end = Sp { lo: span.hi.saturating_sub(1), hi: span.hi };
    b.pop_scope(end);
    b.pop_scope(end);
    b.term(TermKind::Return, end);
    b.finish()
}

pub fn proj(p: &Place, x: Proj) -> Place {
    let mut v = Vec::with_capacity(p.proj.len() + 1);
    v.extend_from_slice(&p.proj);
    v.push(x);
    Place { local: p.local, proj: v }
}

impl<'a> B<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(s: &'a mut Sema, ast: &'a Ast, t: &'a Tables, f: FnId, file: FileId, span: Sp, ret: TyId) -> B<'a> {
        let mut sc = core::mem::take(&mut s.ir_scratch);
        sc.blks.clear();
        debug_assert!(sc.chunks.is_empty());
        sc.chunks.clear();
        sc.free.clear();
        sc.borrowed.clear();
        let mut locals = core::mem::take(&mut sc.locals);
        locals.clear();
        let body = Body { func: f, file, span, arg_count: 0, locals, blocks: Vec::new(), box_frees: Vec::new() };
        let mut b = B {
            s,
            ast,
            t,
            body,
            cur: Bb(0),
            file,
            var_local: alloc::vec![None; t.vars.len()],
            scope_locals: Vec::new(),
            scope_marks: Vec::new(),
            loops: Vec::new(),
            ext: Vec::new(),
            ext_depth: 0,
            ext_target: None,
            ext_made: Vec::new(),
            bind_scope: None,
            guard_refs: Vec::new(),
            match_failed: false,
            caller_loc: None,
            outer: None,
            roots: Vec::new(),
            sc,
        };
        b.new_local(ret, LocalKind::ReturnPlace, true, None, span);
        b.cur = b.new_block();
        b
    }

    /// Removes blocks nothing reaches and renumbers the rest.
    pub fn finish(mut self) -> Body {
        // the open block: nothing reaches it unless something jumped there
        let n = self.sc.blks.len();
        let mut seen = alloc::vec![false; n];
        let mut stack = alloc::vec![0usize];
        seen[0] = true;
        while let Some(i) = stack.pop() {
            for_succs(&self.sc.blks[i].term.kind, |s| {
                let s = s.0 as usize;
                if !seen[s] {
                    seen[s] = true;
                    stack.push(s);
                }
            });
        }
        let mut map = alloc::vec![u32::MAX; n];
        let mut k = 0;
        for i in 0..n {
            if seen[i] {
                map[i] = k;
                k += 1;
            }
        }
        // Storage markers only where they matter (G): on user locals, and
        // on temporaries something borrows (a Ref or Subslice of a place
        // based on the temporary itself, through Field/Index but not a
        // Deref). A temporary that only holds a reference needs none
        // (borrowck's unborrowed_temp_markers_dont_matter checks this).
        let nl = self.body.locals.len();
        let mut keep = alloc::vec![false; nl];
        for (l, d) in self.body.locals.iter().enumerate() {
            keep[l] = d.kind != LocalKind::Temp || self.sc.borrowed.get(l).copied().unwrap_or(false);
        }
        let marker = |st: &Stmt| match st.kind {
            StmtKind_::StorageLive(l) | StmtKind_::StorageDead(l) => !keep[l.0 as usize],
            _ => false,
        };
        let mut blocks: Vec<Block> = Vec::with_capacity(k as usize);
        for i in 0..n {
            // (each page freed once its blocks are moved out)
            if i % BLK_PAGE == 0 && i > 0 {
                self.sc.blks.pages[i / BLK_PAGE - 1] = Vec::new();
            }
            if !seen[i] {
                // an unreachable block's statements: the chunks back
                self.drop_chunks(i);
                continue;
            }
            let bk = &mut self.sc.blks[i];
            let mut term = core::mem::replace(&mut bk.term, Terminator { kind: TermKind::Unreachable, span: Sp::default() });
            remap(&mut term.kind, &map);
            let mut stmts = core::mem::take(&mut bk.done);
            let (mut c, _, _) = bk.head;
            if c == NONE {
                // (small: the shrink is a small block's copy, and the body
                // then goes on to borrowck and codegen at its exact size)
                stmts.retain(|s| !marker(s));
                if stmts.len() < stmts.capacity() {
                    stmts.shrink_to_fit();
                }
            } else {
                // a big block still in chunks (or the open one): copied once
                let mut count = stmts.iter().filter(|s| !marker(s)).count();
                while c != NONE {
                    let ch = &self.sc.chunks[c as usize];
                    count += ch.0.iter().filter(|s| !marker(s)).count();
                    c = ch.1;
                }
                let mut all = Vec::with_capacity(count);
                all.extend(stmts.drain(..).filter(|s| !marker(s)));
                let (mut c, _, _) = self.sc.blks[i].head;
                while c != NONE {
                    let ch = &mut self.sc.chunks[c as usize];
                    all.extend(ch.0.drain(..).filter(|s| !marker(s)));
                    c = ch.1;
                }
                self.drop_chunks(i);
                stmts = all;
            }
            blocks.push(Block { stmts, term });
        }
        self.sc.blks.clear();
        self.sc.chunks.clear();
        self.sc.free.clear();
        self.body.blocks = blocks;
        // the locals at their final size; the buffer goes back for the next body
        let exact = self.body.locals.as_slice().to_vec();
        self.sc.locals = core::mem::replace(&mut self.body.locals, exact);
        // a big body's buffers are not kept: borrowck and codegen of this
        // body come next, and most bodies are small
        self.sc.trim();
        self.s.ir_scratch = core::mem::take(&mut self.sc);
        self.body
    }

    // ------------------------------------------------------------ blocks, locals

    pub fn new_block(&mut self) -> Bb {
        self.sc.blks.push(Blk { term: Terminator { kind: TermKind::Unreachable, span: Sp::default() }, head: (NONE, NONE, 0), done: Vec::new() });
        Bb(self.sc.blks.len() as u32 - 1)
    }

    /// Moves block `b`'s chunked statements into its own Vec, and the
    /// chunks back for reuse.
    fn seal(&mut self, b: usize) {
        let sc = &mut self.sc;
        let (mut c, _, count) = sc.blks[b].head;
        if c == NONE || (count as usize + sc.blks[b].done.len()) * core::mem::size_of::<Stmt>() > SEAL_MAX {
            return;
        }
        let v = &mut sc.blks[b].done;
        v.reserve_exact(count as usize);
        while c != NONE {
            let ch = &mut sc.chunks[c as usize];
            let next = ch.1;
            v.append(&mut ch.0);
            let chunk = core::mem::take(&mut ch.0);
            if sc.spare.len() < SPARE && chunk.capacity() > 0 {
                sc.spare.push(chunk);
            }
            sc.free.push(c);
            c = next;
        }
        sc.blks[b].head = (NONE, NONE, 0);
    }

    /// Discards block `b`'s chunked statements.
    fn drop_chunks(&mut self, b: usize) {
        let sc = &mut self.sc;
        let (mut c, _, _) = sc.blks[b].head;
        while c != NONE {
            let ch = &mut sc.chunks[c as usize];
            let next = ch.1;
            let mut chunk = core::mem::take(&mut ch.0);
            chunk.clear();
            if sc.spare.len() < SPARE && chunk.capacity() > 0 {
                sc.spare.push(chunk);
            }
            sc.free.push(c);
            c = next;
        }
        sc.blks[b].head = (NONE, NONE, 0);
    }

    pub fn stmt(&mut self, kind: StmtKind_, span: Sp) {
        let sc = &mut self.sc;
        if let StmtKind_::Assign(_, Rvalue::Ref(_, pl) | Rvalue::Subslice(_, pl, _, _)) = &kind {
            if !pl.proj.iter().any(|x| matches!(x, Proj::Deref)) {
                let l = pl.local.0 as usize;
                if sc.borrowed.len() <= l {
                    sc.borrowed.resize(l + 1, false);
                }
                sc.borrowed[l] = true;
            }
        }
        let b = self.cur.0 as usize;
        let (first, last, count) = sc.blks[b].head;
        let last = if last == NONE || sc.chunks[last as usize].0.len() == CHUNK {
            let v = sc.spare.pop().unwrap_or_else(|| Vec::with_capacity(CHUNK));
            let c = match sc.free.pop() {
                Some(c) => {
                    sc.chunks[c as usize] = (v, NONE);
                    c
                }
                None => {
                    sc.chunks.push((v, NONE));
                    sc.chunks.len() as u32 - 1
                }
            };
            if last != NONE {
                sc.chunks[last as usize].1 = c;
            }
            sc.blks[b].head = (if first == NONE { c } else { first }, c, count + 1);
            c
        } else {
            sc.blks[b].head.2 = count + 1;
            last
        };
        sc.chunks[last as usize].0.push(Stmt { kind, span });
    }

    pub fn assign(&mut self, p: Place, rv: Rvalue, span: Sp) {
        self.stmt(StmtKind_::Assign(p, rv), span);
    }

    /// Ends the current block; code that follows goes to a fresh block.
    pub fn term(&mut self, kind: TermKind, span: Sp) {
        // in a `#[track_caller]` fn a check panics at the caller's location
        let kind = match kind {
            TermKind::Assert { cond, expected, msg, target } if self.caller_loc.is_some() => {
                let fail = self.new_block();
                let targets = alloc::vec![(expected as u64, target)];
                let b = self.cur.0 as usize;
                self.sc.blks[b].term = Terminator { kind: TermKind::SwitchInt { discr: cond, targets, otherwise: fail }, span };
                self.seal(b);
                self.cur = fail;
                self.panic_check(msg, span);
                return;
            }
            k => k,
        };
        let b = self.cur.0 as usize;
        self.sc.blks[b].term = Terminator { kind, span };
        self.seal(b);
        self.cur = self.new_block();
    }

    pub fn goto(&mut self, target: Bb, span: Sp) {
        self.term(TermKind::Goto(target), span);
    }

    pub fn new_local(&mut self, ty: TyId, kind: LocalKind, mutable: bool, name: Option<Sym>, span: Sp) -> Local {
        self.body.locals.push(LocalDecl { ty, kind, mutable, name, span });
        Local(self.body.locals.len() as u32 - 1)
    }

    /// A temporary, live until the innermost scope ends.
    pub fn temp(&mut self, ty: TyId, span: Sp) -> Local {
        let l = self.new_local(ty, LocalKind::Temp, true, None, span);
        self.stmt(StmtKind_::StorageLive(l), span);
        self.in_scope(l);
        l
    }

    pub fn push_scope(&mut self) {
        self.scope_marks.push(self.scope_locals.len() as u32);
    }

    pub fn pop_scope(&mut self, span: Sp) {
        let start = self.scope_marks.pop().unwrap_or(0) as usize;
        self.end_locals(start, span);
        self.scope_locals.truncate(start);
    }

    /// The end of the scope locals from `start` on, last first: each is
    /// dropped (if its type needs it), then StorageDead (not an argument).
    fn end_locals(&mut self, start: usize, span: Sp) {
        for i in (start..self.scope_locals.len()).rev() {
            let l = self.scope_locals[i];
            self.drop_place(Place::local(l), span);
            if self.body.locals[l.0 as usize].kind != LocalKind::Arg {
                self.stmt(StmtKind_::StorageDead(l), span);
            }
        }
    }

    /// A temporary in scope `depth` (an extended one), not the innermost.
    fn temp_in(&mut self, ty: TyId, depth: usize, span: Sp) -> Local {
        let l = self.new_local(ty, LocalKind::Temp, true, None, span);
        self.stmt(StmtKind_::StorageLive(l), span);
        self.in_scope_at(l, depth);
        l
    }

    /// `l` dies when scope `depth` ends.
    pub fn in_scope_at(&mut self, l: Local, depth: usize) {
        let at = match self.scope_marks.get(depth + 1) {
            Some(&m) => m as usize,
            None => self.scope_locals.len(),
        };
        self.scope_locals.insert(at, l);
        for m in self.scope_marks.iter_mut().skip(depth + 1) {
            *m += 1;
        }
    }

    /// `l`'s value is now initialized: its drop is scheduled here, after
    /// the temporaries made while computing it (rustc's as_temp schedules
    /// the value drop after `expr_into_dest`), so they drop after it. `l`
    /// moves to the end of its scope's locals.
    pub fn initialized(&mut self, l: Local) {
        let Some(i) = self.scope_locals.iter().rposition(|&x| x == l) else { return };
        let end = self.scope_marks.iter().map(|&m| m as usize).filter(|&m| m > i).min().unwrap_or(self.scope_locals.len());
        if i + 1 < end {
            self.scope_locals.remove(i);
            self.scope_locals.insert(end - 1, l);
        }
    }

    /// Marks the extending borrows of `let` initializer `e` (rustc's
    /// temporary lifetime extension): `&e`, and through tuples, arrays,
    /// struct literals and constructor calls, casts, parentheses, block
    /// tails, `if`/`else` branches and match arms.
    fn mark_extending(&mut self, e: ExprId) {
        match self.ast[e].kind {
            ExprKind::Ref(_, x) => {
                self.ext.push(e);
                self.mark_extending(x);
            }
            ExprKind::Paren(x) | ExprKind::Cast(x, _) => self.mark_extending(x),
            ExprKind::Tuple(l) | ExprKind::Array(l) => {
                for &x in self.ast.list(l) {
                    self.mark_extending(x);
                }
            }
            ExprKind::Struct(_, fs, _) => {
                for f in self.ast.list(fs) {
                    self.mark_extending(f.expr);
                }
            }
            ExprKind::Block(b, _) => {
                if let Some(t) = self.ast[b].tail {
                    self.mark_extending(t);
                }
            }
            // tuple struct and variant constructors
            ExprKind::Call(_, l) if matches!(self.t.res(e), Res::Ctor(..)) => {
                for &x in self.ast.list(l) {
                    self.mark_extending(x);
                }
            }
            ExprKind::If(_, then, els) => {
                if let Some(t) = self.ast[then].tail {
                    self.mark_extending(t);
                }
                if let Some(x) = els {
                    self.mark_extending(x);
                }
            }
            ExprKind::Match(_, arms) => {
                for arm in self.ast.list(arms) {
                    self.mark_extending(arm.body);
                }
            }
            _ => {}
        }
    }

    /// How many scopes are open.
    pub fn scope_depth(&self) -> usize {
        self.scope_marks.len()
    }

    /// StorageDead for every scope above `depth`, without ending them (a
    /// `break`, `continue` or `return` leaving them).
    fn dead_above(&mut self, depth: usize, span: Sp) {
        let Some(&start) = self.scope_marks.get(depth) else { return };
        self.end_locals(start as usize, span);
    }

    /// `l` dies when the innermost scope ends (if there is one).
    pub fn in_scope(&mut self, l: Local) {
        if !self.scope_marks.is_empty() {
            self.scope_locals.push(l);
        }
    }

    /// The place of user variable `v` (in a guard, maybe `*ref`).
    pub fn var_place(&mut self, v: VarId, span: Sp) -> Place {
        if let Some(&(_, r)) = self.guard_refs.iter().rev().find(|x| x.0 == v) {
            return proj(&Place::local(r), Proj::Deref);
        }
        if self.outer.is_some_and(|(lo, hi)| v < lo || v >= hi) {
            return Place::local(self.root(v, span));
        }
        Place::local(self.var(v, span))
    }

    /// The local of user variable `v`, made on first use without storage
    /// (pattern bindings emit their own StorageLive).
    pub fn var_decl(&mut self, v: VarId) -> Local {
        if let Some(l) = self.var_local[v as usize] {
            return l;
        }
        let vi = self.t.vars[v as usize];
        let l = self.new_local(vi.ty, LocalKind::User, vi.mutable, Some(vi.name), vi.sp);
        self.var_local[v as usize] = Some(l);
        l
    }

    /// The local of user variable `v`, made (and StorageLive) on first use.
    pub fn var(&mut self, v: VarId, span: Sp) -> Local {
        if let Some(l) = self.var_local[v as usize] {
            return l;
        }
        let vi = self.t.vars[v as usize];
        let l = self.new_local(vi.ty, LocalKind::User, vi.mutable, Some(vi.name), vi.sp);
        self.var_local[v as usize] = Some(l);
        self.stmt(StmtKind_::StorageLive(l), span);
        self.in_scope(l);
        l
    }

    pub fn local_ty(&self, l: Local) -> TyId {
        self.body.locals[l.0 as usize].ty
    }

    /// The type of a place.
    pub fn place_ty(&mut self, p: &Place) -> TyId {
        let mut t = self.local_ty(p.local);
        let mut variant = 0u32;
        for x in p.proj.iter() {
            t = match (*x, self.s.tcx.kind(t).clone()) {
                (Proj::Deref, TyKind::Ref(_, i)) | (Proj::Deref, TyKind::RawPtr(_, i)) => i,
                // a Box's contents (Lang::boxed)
                (Proj::Deref, TyKind::Adt(a, args)) if Some(a) == self.s.tcx.lang.boxed => args[0],
                (Proj::Field(n), TyKind::Tuple(ts)) => ts[n as usize],
                (Proj::Field(n), TyKind::Adt(a, args)) => self.s.tcx.field_ty(a, &args, variant, n),
                (Proj::Field(n), TyKind::Closure(c, args)) => {
                    let t = self.s.tcx.closures[c.0 as usize].upvars[n as usize].ty;
                    self.s.tcx.subst(t, &args)
                },
                (Proj::Index(_) | Proj::ConstIndex { .. }, TyKind::Array(e, _)) | (Proj::Index(_) | Proj::ConstIndex { .. }, TyKind::Slice(e)) => e,
                (Proj::Subslice { from, to, from_end: false }, TyKind::Array(e, _)) => self.ty(TyKind::Array(e, to.saturating_sub(from) as _)),
                (Proj::Subslice { .. }, TyKind::Slice(e)) => self.ty(TyKind::Slice(e)),
                (Proj::Downcast(v), _) => {
                    variant = v;
                    continue;
                }
                _ => t,
            };
            variant = 0;
        }
        t
    }

    pub fn ty(&mut self, k: TyKind) -> TyId {
        self.s.tcx.intern(k)
    }

    /// `use_place` of a value the user wrote. A move out of a Box's
    /// contents (`*b`, `(*b).f`, a by-value binding in `match *b`; rustc's
    /// built-in Box allows it) records each Box it goes through in
    /// `box_frees` (M5 step 5b): drop elaboration frees such a Box with
    /// `box_free` instead of dropping it.
    pub fn use_place_sp(&mut self, p: Place, ty: TyId, _span: Sp) -> Operand {
        let op = self.use_place(p, ty);
        if let Operand::Move(p) = &op {
            for k in 0..p.proj.len() {
                if p.proj[k] == Proj::Deref {
                    let q = Place { local: p.local, proj: p.proj[..k].to_vec() };
                    let t = self.place_ty(&q);
                    if let TyKind::Adt(a, args) = self.s.tcx.kind(t) {
                        if Some(*a) == self.s.lang_box {
                            let t = args[0];
                            self.box_free_for(t);
                        }
                    }
                }
            }
        }
        op
    }

    /// The `box_frees` entry for a Box of `t` (`box_free::<t>`), made once.
    fn box_free_for(&mut self, t: TyId) {
        let Some(bf) = self.s.box_free else { return };
        if self.body.box_frees.iter().any(|(u, _)| *u == t) {
            return;
        }
        // elaboration adds the call, after need_refs saw the body
        self.s.need(bf);
        let c = self.s.callee(bf, alloc::vec![t]);
        self.body.box_frees.push((t, c));
    }

    pub fn use_place(&self, p: Place, ty: TyId) -> Operand {
        // in a generic body, a `T: Copy` param is copied too
        let cp = self.s.tcx.func(self.body.func).copy_params;
        if self.s.tcx.is_copy_in(ty, cp) {
            Operand::Copy(p)
        } else {
            Operand::Move(p)
        }
    }

    pub fn c_int(&self, ty: TyId, v: u64) -> Operand {
        Operand::Const(Const { ty, kind: ConstKind::Int(v) })
    }

    pub fn c_usize(&self, v: u64) -> Operand {
        self.c_int(self.s.p.usize_, v)
    }

    pub fn c_bool(&self, b: bool) -> Operand {
        self.c_int(self.s.p.bool_, b as u64)
    }

    pub fn c_unit(&self) -> Operand {
        Operand::Const(Const { ty: self.s.p.unit, kind: ConstKind::Zst })
    }

    pub fn c_str(&mut self, bytes: &[u8]) -> Operand {
        let d = self.s.str_data(bytes);
        Operand::Const(Const { ty: self.s.p.str_ref, kind: ConstKind::Str(d) })
    }

    pub fn c_data(&self, d: DataId, ty: TyId) -> Operand {
        Operand::Const(Const { ty, kind: ConstKind::DataAddr(d) })
    }

    /// Whether `c` is a `static` (a place, not an inlined value).
    /// G221: `C.a.b` of a constant (not a static): that field's value,
    /// without building all of C (Z's rsc-bloat-ee4a88ad).
    fn const_field(&mut self, e: ExprId) -> Option<CVal> {
        let (ExprKind::Field(b, _), Res::Field(i)) = (self.ast[e].kind, self.t.res(e)) else { return None };
        if self.t.adj(b) != Adjust::default() {
            return None;
        }
        let v = match (self.ast[b].kind, self.t.res(b)) {
            (ExprKind::Path(_), Res::Const(c)) if !self.is_static(c) && self.s.const_init(c).is_none() => self.s.const_value(c)?,
            (ExprKind::Field(..), _) => self.const_field(b)?,
            _ => return None,
        };
        match v {
            CVal::Agg(mut xs) if (i as usize) < xs.len() => Some(xs.swap_remove(i as usize)),
            _ => None,
        }
    }

    pub fn is_static(&self, c: crate::sema::ConstId) -> bool {
        self.s.consts[c.0 as usize].is_static
    }

    /// A use of static `c`: the place `*_t`, `_t = const` its data's
    /// address, typed `&'static T` (rustc's `*&STATIC`).
    pub fn static_place(&mut self, c: crate::sema::ConstId, span: Sp) -> Place {
        let d = self.s.static_data(c);
        let ty = self.s.consts[c.0 as usize].ty;
        // G169: a `static mut` through `*mut T` (borrowck lets it be
        // written, and tracks no loans on it, as rustc's)
        let rt = if self.s.consts[c.0 as usize].mutable { self.ty(TyKind::RawPtr(Mutbl::Mut, ty)) } else { self.ty(TyKind::Ref(Mutbl::Not, ty)) };
        let op = self.c_data(d, rt);
        let l = self.to_temp(op, rt, span);
        proj(&Place::local(l), Proj::Deref)
    }

    /// An operand held in a fresh temporary (for `Index`, which needs a local).
    pub fn to_temp(&mut self, op: Operand, ty: TyId, span: Sp) -> Local {
        if let Operand::Copy(p) | Operand::Move(p) = &op {
            if p.proj.is_empty() && self.body.locals[p.local.0 as usize].kind == LocalKind::Temp {
                return p.local;
            }
        }
        let l = self.temp(ty, span);
        self.assign(Place::local(l), Rvalue::Use(op), span);
        l
    }

    /// `rv` into a fresh temporary of type `ty`.
    pub fn rv_temp(&mut self, rv: Rvalue, ty: TyId, span: Sp) -> Local {
        let l = self.temp(ty, span);
        self.assign(Place::local(l), rv, span);
        l
    }

    /// A call; returns the destination. `diverges`: no return block.
    pub fn call(&mut self, f: FnId, args: Vec<Operand>, span: Sp) -> Local {
        let fd = self.s.tcx.func(f);
        let (ret, div) = (fd.ret, fd.diverges);
        let dest = self.temp(ret, span);
        self.call_into(Callee::Fn(f), args, Place::local(dest), div, span);
        dest
    }

    pub fn call_into(&mut self, func: Callee, args: Vec<Operand>, dest: Place, diverges: bool, span: Sp) {
        let mut args = args;
        if let Callee::Fn(f) | Callee::Generic(f, _) | Callee::Trait(f, _) = &func {
            if self.s.is_track_caller(*f) {
                let loc = self.loc(span);
                args.push(loc);
            }
        }
        if diverges {
            // the destination of a call that never returns has type `!`
            let dest = match &func {
                Callee::Fn(f) if self.place_ty(&dest) != self.s.tcx.func(*f).ret => {
                    let r = self.s.tcx.func(*f).ret;
                    Place::local(self.temp(r, span))
                }
                _ => dest,
            };
            self.term(TermKind::Call { func, args, dest, target: None }, span);
        } else {
            let next = self.new_block();
            self.term(TermKind::Call { func, args, dest, target: Some(next) }, span);
            self.cur = next;
        }
    }

    pub fn ety(&self, e: ExprId) -> TyId {
        self.t.ty(e)
    }

    pub fn sp(&self, e: ExprId) -> Sp {
        self.ast[e].sp
    }

    fn peel(&self, mut e: ExprId) -> ExprId {
        while let ExprKind::Paren(x) = self.ast[e].kind {
            e = x;
        }
        e
    }

    // ------------------------------------------------------------ operands and places

    /// The value of `e`, adjustments applied.
    /// The operands of `es`, evaluated in order. As rustc's as_operand,
    /// an operand that reads a place is copied (or moved) to a temporary
    /// when it is reached, so a later operand that writes, moves or
    /// mutably borrows that place can't change what is passed; skipped
    /// when every later operand is `inert` (the common case).
    pub fn operands_in_order(&mut self, es: &[ExprId]) -> Vec<Operand> {
        let last = es.iter().rposition(|&x| !self.inert(x)).unwrap_or(0);
        let mut ops = Vec::with_capacity(es.len());
        for (i, &x) in es.iter().enumerate() {
            let o = self.operand(x);
            ops.push(if i < last { self.pin_operand(o, x) } else { o });
        }
        ops
    }

    /// A call's arguments: as `operands_in_order`, and each that reads through
    /// a deref in a temporary too, as rustc's `as_operand` does (every place
    /// argument): `w.push(w[0])`'s shared loan of `w` (Index's) then ends
    /// before the call activates the two-phase `&mut w` (bug 15).
    fn call_operands(&mut self, es: &[ExprId]) -> Vec<Operand> {
        let mut ops = self.operands_in_order(es);
        for (o, &e) in ops.iter_mut().zip(es.iter()) {
            *o = self.pin_deref(o.clone(), e);
        }
        ops
    }

    /// `o` (operand `e`'s) in a temporary if it reads through a deref.
    fn pin_deref(&mut self, o: Operand, e: ExprId) -> Operand {
        if matches!(&o, Operand::Copy(p) | Operand::Move(p) if p.proj.contains(&Proj::Deref)) {
            return self.pin_operand(o, e);
        }
        o
    }

    /// `o` (operand `e`'s), in a temporary of its own if it reads a place
    /// someone else could write.
    fn pin_operand(&mut self, o: Operand, e: ExprId) -> Operand {
        match &o {
            Operand::Copy(pl) | Operand::Move(pl) if !(pl.proj.is_empty() && self.body.locals[pl.local.0 as usize].kind == LocalKind::Temp) => {
                let ty = self.adjusted_ty(e, self.ety(e));
                let span = self.sp(e);
                Operand::Move(Place::local(self.to_temp(o, ty, span)))
            }
            _ => o,
        }
    }

    /// Whether evaluating `e` can't write, move or mutably borrow any
    /// place (so an earlier operand can be read at the use).
    fn inert(&self, e: ExprId) -> bool {
        let adj = self.t.adj(e);
        if adj.autoref >= 2 {
            return false;
        }
        match self.ast[e].kind {
            ExprKind::Lit(_) | ExprKind::Path(_) => true,
            ExprKind::Paren(x) | ExprKind::Field(x, _) | ExprKind::Cast(x, _) | ExprKind::Ref(crate::syntax::ast::Mutability::Not, x) => self.inert(x),
            ExprKind::Unary(_, x) => self.inert(x) && !matches!(self.t.res(e), Res::Method(_)),
            ExprKind::Index(a, i) => self.inert(a) && self.inert(i),
            _ => false,
        }
    }

    pub fn operand(&mut self, e: ExprId) -> Operand {
        let adj = self.t.adj(e);
        if adj == Adjust::default() {
            return self.operand_raw(e);
        }
        self.adjusted(e, adj)
    }

    /// G80: closure `c` of this body (built) as a fn: its shim, or E0308
    /// if it captures.
    fn closure_fn_of(&mut self, c: crate::ty::ClosureId, pa: &[TyId], span: Sp) -> Option<FnId> {
        if !self.s.tcx.closures[c.0 as usize].upvars.is_empty() {
            let m = alloc::string::String::from("mismatched types: closures can only be coerced to `fn` types if they do not capture any variables");
            self.s.error(self.file, span, Some("E0308"), m);
            return None;
        }
        let x = self.t.closures.iter().find(|x| x.id == c)?;
        let (ps, r) = (x.params.clone(), x.ret);
        let id: Vec<TyId> = (0..pa.len() as u32).map(|i| self.ty(TyKind::Param(i))).collect();
        let ct = self.ty(TyKind::Closure(c, id));
        Some(closure::closure_fn(self.s, ct, ps, r))
    }

    /// The fn pointer type of `f` at `targs`: its signature at them.
    fn fn_ptr_ty(&mut self, f: FnId, targs: &[TyId]) -> TyId {
        let fd = self.s.tcx.func(f);
        let (ps, r) = (fd.params.clone(), fd.ret);
        let ps = ps.iter().map(|&t| self.s.tcx.subst(t, targs)).collect();
        let r = self.s.tcx.subst(r, targs);
        self.ty(TyKind::FnPtr(ps, r))
    }

    fn adjusted(&mut self, e: ExprId, adj: Adjust) -> Operand {
        let span = self.sp(e);
        let mut ty = self.ety(e);
        if adj.reify {
            let op = self.operand_raw(e);
            let (f, targs) = match self.s.tcx.kind(ty).clone() {
                TyKind::FnDef(f, targs) => (f, targs),
                TyKind::Closure(c, pa) => match self.closure_fn_of(c, &pa, span) {
                    Some(f) => (f, pa),
                    // (E0308: a placeholder of the pointer's type)
                    None => return Operand::Const(Const { ty: self.adjusted_ty(e, ty), kind: ConstKind::Zst }),
                },
                _ => return op,
            };
            let fp = self.fn_ptr_ty(f, &targs);
            let kind = self.fn_addr(f, targs, span);
            return Operand::Const(Const { ty: fp, kind });
        }
        // autoref of `a[r]` (a range): a subslice
        let pe = self.peel(e);
        if adj.autoref > 0 && adj.derefs == 0 {
            if let ExprKind::Index(base, idx) = self.ast[pe].kind {
                let bt = self.adjusted_ty(base, self.ety(base));
                let it = self.ety(idx);
                if matches!(self.ast[self.peel(idx)].kind, ExprKind::Range(..)) && self.overloaded_target(bt, 2, &[it]).is_none() {
                    let bk = if adj.autoref >= 2 { BorrowKind::Mut } else { BorrowKind::Shared };
                    let (op, t) = self.subslice(pe, base, idx, bk);
                    return self.unsize(op, t, adj.unsize, span);
                }
            }
        }
        let mut place = if adj.derefs > 0 || adj.autoref > 0 { self.place(e) } else { Place::local(self.to_temp_e(e)) };
        let m = self.t.is_mut(e);
        for _ in 0..adj.derefs {
            (place, ty) = self.deref_place_m(place, ty, m, span);
        }
        let mut op = if adj.autoref > 0 {
            let m = if adj.autoref >= 2 { Mutbl::Mut } else { Mutbl::Not };
            let bk = match adj.autoref {
                1 => BorrowKind::Shared,
                2 => BorrowKind::Mut,
                _ => BorrowKind::TwoPhaseMut,
            };
            ty = self.ty(TyKind::Ref(m, ty));
            let l = self.rv_temp(Rvalue::Ref(bk, place), ty, span);
            Operand::Move(Place::local(l))
        } else {
            self.use_place_sp(place, ty, span)
        };
        if adj.unsize {
            let r = self.unsize(op, ty, true, span);
            op = r;
        }
        if adj.ptr {
            let pt = self.adjusted_ty(e, self.ety(e));
            let rv = self.cast(op, ty, pt, span);
            op = Operand::Move(Place::local(self.rv_temp(rv, pt, span)));
        }
        if adj.dyn_ {
            op = self.dyn_unsize(e, op, ty, span);
        }
        op
    }

    /// `op` (a `&T`, `*T` or `Box<T>`, type `ty`) as `e`'s dyn target
    /// (3.4.4): `FatPtr[data, vtable]`; a Box's pointer by `into_raw`,
    /// then a `Box { ptr: FatPtr[..] }`. T a dyn already (a pointer to the
    /// same dyn, 3.4.8): a `Cast(PtrToPtr)`, borrowck's coercion point.
    fn dyn_unsize(&mut self, e: ExprId, op: Operand, ty: TyId, span: Sp) -> Operand {
        let to = self.t.margs_at(e.index() as u32 | crate::sema::typeck::DYN_KEY)[0];
        let (x, d) = match (self.s.tcx.kind(ty).clone(), self.s.tcx.kind(to).clone()) {
            (TyKind::Ref(_, x) | TyKind::RawPtr(_, x), TyKind::Ref(_, d) | TyKind::RawPtr(_, d)) => (x, d),
            (TyKind::Adt(_, xs), TyKind::Adt(_, ds)) => (xs[0], ds[0]),
            _ => return op,
        };
        if matches!(self.s.tcx.kind(x), TyKind::Dyn(..)) {
            return Operand::Move(Place::local(self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, op, to), to, span)));
        }
        let kind = if crate::sema::mono::has_param(&self.s.tcx, x) { ConstKind::Vtable(x, d) } else { ConstKind::DataAddr(self.s.vtable(x, d)) };
        let vt = Operand::Const(Const { ty: self.s.p.ptr_c, kind });
        let bx = match *self.s.tcx.kind(to) {
            TyKind::Adt(b, _) => Some(b),
            _ => None,
        };
        let (mut data, mut ft) = (op, to);
        if let Some(b) = bx {
            let raw = self.s.sy.intern(b"into_raw");
            let Some(crate::sema::Def::Fn(f)) = self.s.methods.iter().find(|m| m.adt == b && m.name == raw).map(|m| m.def) else { return data };
            let pt = self.ty(TyKind::RawPtr(Mutbl::Mut, x));
            let p = self.temp(pt, span);
            let c = self.s.callee(f, alloc::vec![x]);
            self.call_into(c, alloc::vec![data], Place::local(p), false, span);
            (data, ft) = (Operand::Move(Place::local(p)), self.ty(TyKind::RawPtr(Mutbl::Mut, d)));
        }
        let mut r = Operand::Move(Place::local(self.rv_temp(Rvalue::Aggregate(AggKind::FatPtr(ft), alloc::vec![data, vt]), ft, span)));
        if let Some(b) = bx {
            r = Operand::Move(Place::local(self.rv_temp(Rvalue::Aggregate(AggKind::Adt(b, 0, alloc::vec![d]), alloc::vec![r]), to, span)));
        }
        r
    }

    /// `&[T; N]` (or `&mut`) to `&[T]`.
    fn unsize(&mut self, op: Operand, ty: TyId, yes: bool, span: Sp) -> Operand {
        if !yes {
            return op;
        }
        let TyKind::Ref(m, inner) = *self.s.tcx.kind(ty) else { return op };
        let TyKind::Array(el, _) = *self.s.tcx.kind(inner) else { return op };
        let sl = self.ty(TyKind::Slice(el));
        let to = self.ty(TyKind::Ref(m, sl));
        let l = self.rv_temp(Rvalue::Cast(CastKind::Unsize, op, to), to, span);
        Operand::Move(Place::local(l))
    }

    /// The unadjusted value of `e` in a temporary.
    fn to_temp_e(&mut self, e: ExprId) -> Local {
        let ty = self.ety(e);
        let span = self.sp(e);
        let l = match self.ext_target.take() {
            Some(d) => {
                let l = self.temp_in(ty, d, span);
                self.ext_made.push(l);
                l
            }
            None => self.temp(ty, span),
        };
        self.into_raw(Place::local(l), e);
        self.initialized(l);
        l
    }

    /// The value of `e` without its adjustments.
    fn operand_raw(&mut self, e: ExprId) -> Operand {
        crate::sys::stack_check();
        let ex = self.ast[e];
        let ty = self.ety(e);
        match ex.kind {
            ExprKind::Paren(x) => {
                if self.t.adj(x) == Adjust::default() {
                    self.operand_raw(x)
                } else {
                    self.operand(x)
                }
            }
            ExprKind::Lit(l) => self.lit(e, l, false),
            ExprKind::Unary(AU::Neg, x) if matches!(self.ast[self.peel(x)].kind, ExprKind::Lit(_)) && self.t.adj(x) == Adjust::default() => {
                let x = self.peel(x);
                let ExprKind::Lit(l) = self.ast[x].kind else { unreachable!() };
                self.lit(x, l, true)
            }
            ExprKind::Path(_) => match self.t.res(e) {
                Res::Local(v) => {
                    let p = self.var_place(v, ex.sp);
                    self.use_place(p, ty)
                }
                Res::Const(c) if self.is_static(c) => {
                    let p = self.static_place(c, ex.sp);
                    self.use_place(p, ty)
                }
                Res::Const(c) => self.const_operand(c, ty, ex.sp),
                Res::Fn(_) => Operand::Const(Const { ty, kind: ConstKind::Zst }),
                _ => {
                    let l = self.to_temp_e(e);
                    self.use_place(Place::local(l), ty)
                }
            },
            ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Unary(AU::Deref, _) => {
                if let Some(v) = self.const_field(e) {
                    return self.cval_operand(&v, ty, ex.sp);
                }
                let p = self.place(e);
                self.use_place_sp(p, ty, ex.sp)
            }
            _ => {
                if self.is_zst_unit(ty) && self.produces_nothing(e) {
                    return self.c_unit();
                }
                let l = self.to_temp_e(e);
                self.use_place(Place::local(l), ty)
            }
        }
    }

    fn is_zst_unit(&self, ty: TyId) -> bool {
        ty == self.s.p.unit
    }

    fn produces_nothing(&self, e: ExprId) -> bool {
        matches!(self.ast[e].kind, ExprKind::Tuple(l) if l.len == 0)
    }

    /// The place of a place expression (adjustments of `e` not applied);
    /// anything else goes into a temporary.
    pub fn place(&mut self, e: ExprId) -> Place {
        let ex = self.ast[e];
        let span = ex.sp;
        match ex.kind {
            ExprKind::Paren(x) => self.place_adj(x),
            ExprKind::Path(_) => match self.t.res(e) {
                Res::Local(v) => self.var_place(v, span),
                Res::Const(c) if self.is_static(c) => self.static_place(c, span),
                _ => Place::local(self.to_temp_e(e)),
            },
            ExprKind::Field(base, _) => {
                let Res::Field(i) = self.t.res(e) else { return Place::local(self.to_temp_e(e)) };
                if let Some(v) = self.const_field(e) {
                    let ty = self.ety(e);
                    let op = self.cval_operand(&v, ty, span);
                    return Place::local(self.to_temp(op, ty, span));
                }
                let bp = self.place_adj(base);
                proj(&bp, Proj::Field(i))
            }
            ExprKind::Index(base, idx) => {
                // `*Index::index(&base, idx)` (`index_mut`), located at its `[`
                let bt = self.adjusted_ty(base, self.ety(base));
                let it = self.ety(idx);
                if let Some(out) = self.overloaded_target(bt, 2, &[it]) {
                    let bp = self.place_adj(base);
                    let at = Sp { lo: self.sp(base).hi, hi: span.hi };
                    let m = self.t.is_mut(e) && self.mut_impl(bt, 3, &[it]);
                    return self.ops_call(if m { 3 } else { 2 }, bp, bt, &[it], alloc::vec![out], Some(idx), m, at);
                }
                if matches!(self.ast[self.peel(idx)].kind, ExprKind::Range(..)) {
                    // `a[r]` as a place: `*(&a[r])`
                    let (op, t) = self.subslice(e, base, idx, BorrowKind::Shared);
                    let l = self.to_temp(op, t, span);
                    return proj(&Place::local(l), Proj::Deref);
                }
                let bp = self.place_adj(base);
                // an extended borrow's temporary is the base's, not the
                // index's
                self.ext_target = None;
                let iop = self.operand(idx);
                let usz = self.s.p.usize_;
                let il = self.to_temp(iop, usz, self.sp(idx));
                // a Vec's index is rustc's `Index::index` call, located at
                // its `[` (an array's or slice's, at the expression)
                let mut bt = self.ety(base);
                while let TyKind::Ref(_, i) = *self.s.tcx.kind(bt) {
                    bt = i;
                }
                let at = match *self.s.tcx.kind(bt) {
                    TyKind::Adt(a, _) if Some(a) == self.s.lang_vec => Sp { lo: self.sp(base).hi, hi: span.hi },
                    _ => span,
                };
                self.bounds_check(&bp, il, at);
                proj(&bp, Proj::Index(il))
            }
            ExprKind::Unary(AU::Deref, x) => {
                let xt = self.ety(x);
                let xt = self.adjusted_ty(x, xt);
                let p = if crate::sema::typeck::is_place(self.ast, x) && self.t.adj(x) == Adjust::default() {
                    self.place(x)
                } else {
                    let op = self.operand(x);
                    Place::local(self.to_temp(op, xt, span))
                };
                let m = self.t.is_mut(e);
                self.deref_place_m(p, xt, m, span).0
            }
            _ => Place::local(self.to_temp_e(e)),
        }
    }

    /// The place of `e` with its derefs applied.
    pub fn place_adj(&mut self, e: ExprId) -> Place {
        let adj = self.t.adj(e);
        if adj.autoref > 0 || adj.unsize || adj.reify || adj.ptr || adj.dyn_ {
            let op = self.operand(e);
            let ty = self.adjusted_ty(e, self.ety(e));
            return Place::local(self.to_temp(op, ty, self.sp(e)));
        }
        let mut p = self.place(e);
        let mut ty = self.ety(e);
        let span = self.sp(e);
        let m = self.t.is_mut(e);
        for _ in 0..adj.derefs {
            (p, ty) = self.deref_place_m(p, ty, m, span);
        }
        p
    }

    /// `*place` of type `ty`: a reference's or raw pointer's deref, Box's
    /// built-in one (`*b`, the Box place's own), or an overloaded `Deref`
    /// (Vec's, String's, a user type's). With its type.
    pub fn deref_place(&mut self, place: Place, ty: TyId, span: Sp) -> (Place, TyId) {
        self.deref_place_m(place, ty, false, span)
    }

    /// As `deref_place`; `m`: the place is used mutably (an overloaded
    /// deref is `deref_mut`).
    pub fn deref_place_m(&mut self, place: Place, ty: TyId, m: bool, span: Sp) -> (Place, TyId) {
        if let Some(target) = self.overloaded_target(ty, 0, &[]) {
            // `*Deref::deref(&place)`, `*DerefMut::deref_mut(&mut place)`
            let m = m && self.mut_impl(ty, 1, &[]);
            let p = self.ops_call(if m { 1 } else { 0 }, place, ty, &[], alloc::vec![target], None, m, span);
            return (p, target);
        }
        match self.s.tcx.kind(ty).clone() {
            TyKind::Ref(_, i) | TyKind::RawPtr(_, i) => (proj(&place, Proj::Deref), i),
            // a Box's contents: a deref of the Box place itself (Lang::boxed;
            // codegen's is its `ptr`'s)
            TyKind::Adt(a, args) if Some(a) == self.s.lang_box => (proj(&place, Proj::Deref), args[0]),
            _ => (proj(&place, Proj::Deref), ty),
        }
    }

    /// `ty`'s associated type for std::ops trait `which` (0 Deref, 2 Index)
    /// at trait arguments `pre`, if `ty` has an impl or bound of it (not
    /// the built-in or compiler-known derefs).
    fn overloaded_target(&mut self, ty: TyId, which: usize, pre: &[TyId]) -> Option<TyId> {
        match self.s.tcx.kind(ty) {
            // Box's deref is built in (its Deref impl's body is `&**self`)
            TyKind::Adt(a, _) if Some(*a) == self.s.lang_box && which == 0 => return None,
            TyKind::Adt(..) | TyKind::Param(_) => {}
            // `&a + &b` (a reference's deref and index are built in)
            TyKind::Ref(..) if which >= 4 => {}
            _ => return None,
        }
        let tr = self.s.op_trait(which)?;
        let d = self.s.traits[tr as usize].declared as usize;
        let bounds = self.s.fninfo[self.body.func.0 as usize].bounds.clone();
        let env = self.s.bound_closure(&bounds);
        // (G86: with the body's `T: Copy` bits, for an impl bounded by one)
        let copy = self.s.tcx.func(self.body.func).copy_params;
        self.s.project_in(ty, tr, pre, d, &env, copy)
    }

    /// Whether `ty` has DerefMut (`which` 1) or IndexMut (3) at `pre`. If
    /// not, a mutable use is through the shared `deref` (`index`), which
    /// borrowck rejects as rustc does (E0594, E0596).
    fn mut_impl(&mut self, ty: TyId, which: usize, pre: &[TyId]) -> bool {
        let Some(tr) = self.s.op_trait(which) else { return false };
        let bounds = self.s.fninfo[self.body.func.0 as usize].bounds.clone();
        let env = self.s.bound_closure(&bounds);
        let copy = self.s.tcx.func(self.body.func).copy_params;
        self.s.select(ty, tr, pre, &env, copy).is_some()
    }

    /// `*Trait::method(&place, idx)` of std::ops trait `which`'s first
    /// method (`&mut place` if `m`), at `[ty, pre.., assoc..]`. The index
    /// is evaluated after the autoref, as rustc's (not two-phase: in
    /// `v[v.len() - 1] = x` the `len` borrows `v` while `&mut v` lives).
    #[allow(clippy::too_many_arguments)]
    fn ops_call(&mut self, which: usize, place: Place, ty: TyId, pre: &[TyId], assoc: Vec<TyId>, idx: Option<ExprId>, m: bool, span: Sp) -> Place {
        let Some(tr) = self.s.op_trait(which) else { return place };
        let decl = self.s.traits[tr as usize].items[0].decl;
        let out = assoc[0];
        let mut args = alloc::vec![ty];
        args.extend_from_slice(pre);
        args.extend(assoc);
        let c = self.s.callee(decl, args);
        let (mu, bk) = if m { (Mutbl::Mut, BorrowKind::Mut) } else { (Mutbl::Not, BorrowKind::Shared) };
        let rt = self.ty(TyKind::Ref(mu, ty));
        let r = self.rv_temp(Rvalue::Ref(bk, place), rt, span);
        let ot = self.ty(TyKind::Ref(mu, out));
        let l = self.temp(ot, span);
        let mut ops = alloc::vec![Operand::Move(Place::local(r))];
        ops.extend(idx.map(|i| self.operand(i)));
        self.call_into(c, ops, Place::local(l), false, span);
        proj(&Place::local(l), Proj::Deref)
    }

    /// Whether an operator on `t` is its std::ops trait's call (typeck's
    /// `overloadable`).
    fn op_overloaded(&self, t: TyId) -> bool {
        matches!(self.s.tcx.kind(t), TyKind::Adt(..) | TyKind::Param(_) | TyKind::Ref(..))
    }

    /// `Trait::method(args)` of std::ops trait `which`'s method at
    /// `[t, pre.., Output]` (no Output for the `*Assign`s), into `dest`.
    fn op_call(&mut self, dest: Place, which: usize, t: TyId, pre: &[TyId], args: Vec<Operand>, span: Sp) {
        let Some(tr) = self.s.op_trait(which) else { return };
        let decl = self.s.traits[tr as usize].items[0].decl;
        let mut targs = alloc::vec![t];
        targs.extend_from_slice(pre);
        targs.extend(self.overloaded_target(t, which, pre));
        let c = self.s.callee(decl, targs);
        self.call_into(c, args, dest, false, span);
    }

    /// `*x`'s type for `x: ty` (as `deref_place`).
    pub fn deref_ty(&mut self, ty: TyId) -> TyId {
        if let Some(t) = self.overloaded_target(ty, 0, &[]) {
            return t;
        }
        match self.s.tcx.kind(ty).clone() {
            TyKind::Ref(_, i) | TyKind::RawPtr(_, i) => i,
            TyKind::Adt(a, args) if Some(a) == self.s.lang_box => args[0],
            _ => ty,
        }
    }

    /// The index of `a`'s field `name` (0 if it has none so named).
    pub fn field_named(&self, a: crate::ty::AdtId, name: &[u8]) -> u32 {
        let fs = &self.s.tcx.adt(a).variants[0].fields;
        fs.iter().position(|f| f.name.is_some_and(|n| self.s.sy.get(n) == name)).unwrap_or(0) as u32
    }

    /// The type of `e`'s value after its adjustments.
    pub fn adjusted_ty(&mut self, e: ExprId, mut ty: TyId) -> TyId {
        let adj = self.t.adj(e);
        for _ in 0..adj.derefs {
            ty = self.deref_ty(ty);
        }
        if adj.autoref > 0 {
            let m = if adj.autoref >= 2 { Mutbl::Mut } else { Mutbl::Not };
            ty = self.ty(TyKind::Ref(m, ty));
        }
        if adj.unsize {
            if let TyKind::Ref(m, i) = *self.s.tcx.kind(ty) {
                if let TyKind::Array(el, _) = *self.s.tcx.kind(i) {
                    let sl = self.ty(TyKind::Slice(el));
                    ty = self.ty(TyKind::Ref(m, sl));
                }
            }
        }
        if adj.reify {
            match self.s.tcx.kind(ty).clone() {
                TyKind::FnDef(f, targs) => ty = self.fn_ptr_ty(f, &targs),
                TyKind::Closure(c, _) => {
                    if let Some(x) = self.t.closures.iter().find(|x| x.id == c) {
                        let (ps, r) = (x.params.clone(), x.ret);
                        ty = self.ty(TyKind::FnPtr(ps, r));
                    }
                }
                _ => {}
            }
        }
        if adj.ptr {
            if let TyKind::Ref(m, i) | TyKind::RawPtr(m, i) = *self.s.tcx.kind(ty) {
                let m = if adj.autoref > 0 { m } else { Mutbl::Not };
                ty = self.ty(TyKind::RawPtr(m, i));
            }
        }
        if adj.dyn_ {
            ty = self.t.margs_at(e.index() as u32 | crate::sema::typeck::DYN_KEY)[0];
        }
        ty
    }

    /// `Len` of an array or slice place, as an operand.
    pub fn len_of(&mut self, p: &Place, span: Sp) -> Operand {
        let t = self.place_ty(p);
        match *self.s.tcx.kind(t) {
            // (not a const parameter's marker: Len, sized after mono)
            TyKind::Array(_, n) if n < crate::ty::LENP => self.c_usize(n as u64),
            _ => {
                let usz = self.s.p.usize_;
                let l = self.rv_temp(Rvalue::Len(p.clone()), usz, span);
                Operand::Copy(Place::local(l))
            }
        }
    }

    fn bounds_check(&mut self, base: &Place, idx: Local, span: Sp) {
        let len = self.len_of(base, span);
        let p = self.s.p;
        let lt = self.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(idx)), len.clone()), p.bool_, span);
        let next = self.new_block();
        self.term(
            TermKind::Assert {
                cond: Operand::Move(Place::local(lt)),
                expected: true,
                msg: AssertKind::Bounds { len, index: Operand::Copy(Place::local(idx)) },
                target: next,
            },
            span,
        );
        self.cur = next;
    }

    /// `&base[idx]` for a range `idx`: the checks, then `Subslice`.
    /// Returns the fat pointer and its type.
    fn subslice(&mut self, e: ExprId, base: ExprId, idx: ExprId, bk: BorrowKind) -> (Operand, TyId) {
        let span = self.sp(e);
        let bp = self.place_adj(base);
        // an extended borrow's temporary is the base's, not the bounds'
        self.ext_target = None;
        let bt = self.place_ty(&bp);
        let p = self.s.p;
        let (is_str, el) = match *self.s.tcx.kind(bt) {
            TyKind::Str => (true, p.u8_),
            TyKind::Array(el, _) | TyKind::Slice(el) => (false, el),
            _ => (false, p.u8_),
        };
        let r = self.peel(idx);
        let ExprKind::Range(lo, hi, limits) = self.ast[r].kind else { unreachable!() };
        let len = if is_str {
            // the length of a str place: through `&str as &[u8]`
            let sr = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, bp.clone()), p.str_ref, span);
            let br = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(sr)), p.bytes_ref), p.bytes_ref, span);
            let l = self.rv_temp(Rvalue::Len(proj(&Place::local(br), Proj::Deref)), p.usize_, span);
            Operand::Copy(Place::local(l))
        } else {
            self.len_of(&bp, span)
        };
        let start = match lo {
            Some(x) => {
                let op = self.operand(x);
                Operand::Copy(Place::local(self.to_temp(op, p.usize_, span)))
            }
            None => self.c_usize(0),
        };
        let mut end = match hi {
            Some(x) => {
                let op = self.operand(x);
                Operand::Copy(Place::local(self.to_temp(op, p.usize_, span)))
            }
            None => len.clone(),
        };
        if limits == RangeLimits::Closed && hi.is_some() {
            // a..=b: the exclusive end b + 1 (b == usize::MAX overflows: core
            // panics with "attempt to add with overflow"-like slice errors;
            // a checked add gives the same class)
            let tt = self.ty(TyKind::Tuple(alloc::vec![p.usize_, p.bool_]));
            let c = self.rv_temp(Rvalue::CheckedBinOp(BinOp::Add, end, self.c_usize(1)), tt, span);
            let next = self.new_block();
            self.term(
                TermKind::Assert {
                    cond: Operand::Move(proj(&Place::local(c), Proj::Field(1))),
                    expected: false,
                    msg: AssertKind::Overflow(BinOp::Add),
                    target: next,
                },
                span,
            );
            self.cur = next;
            end = Operand::Copy(Place::local(self.rv_temp(Rvalue::Use(Operand::Copy(proj(&Place::local(c), Proj::Field(0)))), p.usize_, span)));
        }
        // rustc's location for a range index is the `[`
        let at = self.sp(base).hi;
        let locop = self.loc(Sp { lo: at, hi: at });
        if is_str {
            // order, end, then char boundaries: rs_panic_str_slice picks the message
            let sref = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, bp.clone()), p.str_ref, span);
            let bad = self.str_slice_bad(sref, &start, &end, &len, span);
            let fail = self.new_block();
            let ok = self.new_block();
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(bad)), targets: alloc::vec![(0, ok)], otherwise: fail }, span);
            self.cur = fail;
            let f = self.s.rt_fn(crate::sema::rt::RtFn::PanicStrSlice);
            self.call(f, alloc::vec![Operand::Copy(Place::local(sref)), start.clone(), end.clone(), locop], span);
            self.cur = ok;
        } else {
            if lo.is_some() && hi.is_some() {
                self.slice_check(BinOp::Le, start.clone(), end.clone(), crate::sema::rt::RtFn::PanicSliceOrder, alloc::vec![start.clone(), end.clone(), locop.clone()], span);
            }
            if hi.is_some() {
                self.slice_check(BinOp::Le, end.clone(), len.clone(), crate::sema::rt::RtFn::PanicSliceEnd, alloc::vec![end.clone(), len.clone(), locop.clone()], span);
            } else if lo.is_some() {
                self.slice_check(BinOp::Le, start.clone(), len.clone(), crate::sema::rt::RtFn::PanicSliceStart, alloc::vec![start.clone(), len.clone(), locop], span);
            }
        }
        let m = if matches!(bk, BorrowKind::Shared) { Mutbl::Not } else { Mutbl::Mut };
        let inner = if is_str { p.str_ } else { self.ty(TyKind::Slice(el)) };
        let rt = self.ty(TyKind::Ref(m, inner));
        let l = self.rv_temp(Rvalue::Subslice(bk, bp, start, end), rt, span);
        (Operand::Move(Place::local(l)), rt)
    }

    fn slice_check(&mut self, op: BinOp, a: Operand, b: Operand, f: crate::sema::rt::RtFn, args: Vec<Operand>, span: Sp) {
        let p = self.s.p;
        let c = self.rv_temp(Rvalue::BinOp(op, a, b), p.bool_, span);
        let ok = self.new_block();
        let fail = self.new_block();
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, fail)], otherwise: ok }, span);
        self.cur = fail;
        let fid = self.s.rt_fn(f);
        self.call(fid, args, span);
        self.cur = ok;
    }

    /// Whether `s[start..end]` is out of bounds, reversed, or not on char
    /// boundaries: a bool local.
    fn str_slice_bad(&mut self, sref: Local, start: &Operand, end: &Operand, len: &Operand, span: Sp) -> Local {
        let p = self.s.p;
        let bad = self.temp(p.bool_, span);
        let done = self.new_block();
        let set_bad = self.new_block();
        // start <= end <= len
        for (a, b) in [(start.clone(), end.clone()), (end.clone(), len.clone())] {
            let c = self.rv_temp(Rvalue::BinOp(BinOp::Le, a, b), p.bool_, span);
            let next = self.new_block();
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, set_bad)], otherwise: next }, span);
            self.cur = next;
        }
        let br = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(sref)), p.bytes_ref), p.bytes_ref, span);
        // a boundary: i == len, or bytes[i] is not a continuation byte
        for i in [start.clone(), end.clone()] {
            let at_end = self.rv_temp(Rvalue::BinOp(BinOp::Eq, i.clone(), len.clone()), p.bool_, span);
            let check = self.new_block();
            let next = self.new_block();
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(at_end)), targets: alloc::vec![(0, check)], otherwise: next }, span);
            self.cur = check;
            let il = self.to_temp(i, p.usize_, span);
            let byte = self.rv_temp(Rvalue::Use(Operand::Copy(proj(&proj(&Place::local(br), Proj::Deref), Proj::Index(il)))), p.u8_, span);
            let masked = self.rv_temp(Rvalue::BinOp(BinOp::BitAnd, Operand::Copy(Place::local(byte)), self.c_int(p.u8_, 0xc0)), p.u8_, span);
            let cont = self.rv_temp(Rvalue::BinOp(BinOp::Eq, Operand::Copy(Place::local(masked)), self.c_int(p.u8_, 0x80)), p.bool_, span);
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(cont)), targets: alloc::vec![(0, next)], otherwise: set_bad }, span);
            self.cur = next;
        }
        self.assign(Place::local(bad), Rvalue::Use(self.c_bool(false)), span);
        self.goto(done, span);
        self.cur = set_bad;
        self.assign(Place::local(bad), Rvalue::Use(self.c_bool(true)), span);
        self.goto(done, span);
        self.cur = done;
        bad
    }

    // ------------------------------------------------------------ constants

    fn lit(&mut self, e: ExprId, l: ast::Lit, neg: bool) -> Operand {
        let ty = self.ety(e);
        let span = self.sp(e);
        let s: &Sema = self.s;
        let text = s.lit_text(self.file, span);
        let text = &text[..];
        match l.kind {
            LitKind::Int | LitKind::Float => match *self.s.tcx.kind(ty) {
                TyKind::Int(it) => {
                    let v = lit::int_value(&text).unwrap_or(0) as i128;
                    let v = if neg { -v } else { v };
                    self.c_int(ty, int_bits(v, it))
                }
                TyKind::Float(ft) => {
                    let mut f = if l.kind == LitKind::Int && !matches!(l.suffix, Suffix::F32 | Suffix::F64) {
                        lit::int_value(&text).unwrap_or(0) as f64
                    } else if ft == FloatTy::F32 {
                        // rounded once, to f32 (not to f64, then to f32)
                        lit::float_value_f32(&text, l.suffix) as f64
                    } else {
                        lit::float_value(&text, l.suffix)
                    };
                    if neg {
                        f = -f;
                    }
                    float_const(ty, ft, f)
                }
                _ => self.c_unit(),
            },
            LitKind::Bool(b) => self.c_bool(b),
            LitKind::Char => self.c_int(ty, lit::char_value(&text) as u64),
            LitKind::Byte => self.c_int(ty, lit::char_value(&text) as u64),
            LitKind::Str => {
                let mut out = Vec::new();
                lit::str_value(&text, &mut out);
                self.c_str(&out)
            }
            LitKind::ByteStr => {
                // `&[u8; N]`: a `&str`-like constant cast to the array ref
                let mut out = Vec::new();
                lit::str_value(&text, &mut out);
                let d = self.s.str_data(&out);
                let p = self.s.p;
                let s = Operand::Const(Const { ty: p.str_ref, kind: ConstKind::Str(d) });
                let raw = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, s, p.ptr_c), p.ptr_c, span);
                let l = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(raw)), ty), ty, span);
                Operand::Copy(Place::local(l))
            }
            LitKind::CStr => self.c_unit(),
        }
    }

    pub fn const_operand(&mut self, c: crate::sema::ConstId, ty: TyId, span: Sp) -> Operand {
        // G242: a const computed at run time: its fn's result
        if let Some(f) = self.s.const_init(c) {
            let l = self.temp(ty, span);
            self.call_into(Callee::Fn(f), Vec::new(), Place::local(l), false, span);
            return self.use_place(Place::local(l), ty);
        }
        let v = self.s.const_value(c).unwrap_or(CVal::Agg(Vec::new()));
        self.cval_operand(&v, ty, span)
    }

    pub fn cval_operand(&mut self, v: &CVal, ty: TyId, span: Sp) -> Operand {
        if let Some(op) = self.cval_direct(v, ty, span) {
            return op;
        }
        let l = self.temp(ty, span);
        self.cval_into(Place::local(l), v, ty, span);
        self.use_place(Place::local(l), ty)
    }

    /// `v` as an operand without a temporary: a scalar, a string, a
    /// reference or `()`; None for an aggregate (or a mismatch).
    fn cval_direct(&mut self, v: &CVal, ty: TyId, span: Sp) -> Option<Operand> {
        Some(match (v, self.s.tcx.kind(ty).clone()) {
            (CVal::Int(x), TyKind::Int(it)) => self.c_int(ty, int_bits(*x, it)),
            (CVal::Bool(b), _) => self.c_bool(*b),
            (CVal::Char(c), _) => self.c_int(ty, *c as u64),
            (CVal::Float(f), TyKind::Float(ft)) => float_const(ty, ft, *f),
            (CVal::Str(d), _) => Operand::Const(Const { ty, kind: ConstKind::Str(*d) }),
            // G58: a constant's reference, to its static data (a slice's:
            // the array's address, unsized)
            (CVal::Ref(d, n), TyKind::Ref(m, x)) => {
                let at = match (n, self.s.tcx.kind(x)) {
                    (Some(n), &TyKind::Slice(e)) => {
                        let a = self.ty(TyKind::Array(e, *n));
                        self.ty(TyKind::Ref(m, a))
                    }
                    _ => ty,
                };
                let c = Operand::Const(Const { ty: at, kind: ConstKind::DataAddr(*d) });
                if at == ty {
                    return Some(c);
                }
                let l = self.rv_temp(Rvalue::Cast(CastKind::Unsize, c, ty), ty, span);
                Operand::Move(Place::local(l))
            }
            (CVal::Agg(xs), TyKind::Tuple(_)) if xs.is_empty() => self.c_unit(),
            _ => return None,
        })
    }

    pub fn cval_into(&mut self, dest: Place, v: &CVal, ty: TyId, span: Sp) {
        let k = self.s.tcx.kind(ty).clone();
        let rv = match (v, k) {
            (CVal::Agg(xs), TyKind::Tuple(ts)) => {
                let ops = xs.iter().zip(ts.iter()).map(|(x, &t)| self.cval_operand(x, t, span)).collect();
                Rvalue::Aggregate(AggKind::Tuple, ops)
            }
            (CVal::Agg(xs), TyKind::Array(el, _)) => {
                let ops = xs.iter().map(|x| self.cval_operand(x, el, span)).collect();
                Rvalue::Aggregate(AggKind::Array(el), ops)
            }
            (CVal::Agg(xs), TyKind::Adt(a, args)) => {
                let mut ops = Vec::new();
                for (i, x) in xs.iter().enumerate() {
                    let ft = self.s.tcx.field_ty(a, &args, 0, i as u32);
                    ops.push(self.cval_operand(x, ft, span));
                }
                Rvalue::Aggregate(AggKind::Adt(a, 0, args), ops)
            }
            (CVal::Variant(vi, xs), TyKind::Adt(a, args)) => {
                let mut ops = Vec::new();
                for (i, x) in xs.iter().enumerate() {
                    let ft = self.s.tcx.field_ty(a, &args, *vi, i as u32);
                    ops.push(self.cval_operand(x, ft, span));
                }
                Rvalue::Aggregate(AggKind::Adt(a, *vi, args), ops)
            }
            // G150: a value that doesn't fit its type (a const that failed,
            // its error reported: `const LEN: usize = N`) is a placeholder,
            // never cval_operand again (that recursed without end)
            _ => Rvalue::Use(self.cval_direct(v, ty, span).unwrap_or(Operand::Const(Const { ty, kind: ConstKind::Zst }))),
        };
        self.assign(dest, rv, span);
    }

    // ------------------------------------------------------------ expressions

    /// Evaluates `e` into `dest`.
    pub fn expr_into(&mut self, dest: Place, e: ExprId) {
        crate::sys::stack_check();
        let adj = self.t.adj(e);
        if adj != Adjust::default() {
            let op = self.adjusted(e, adj);
            self.assign(dest, Rvalue::Use(op), self.sp(e));
            return;
        }
        self.into_raw(dest, e)
    }

    /// `expr_into` without `e`'s own adjustments: the arms that only pass
    /// `e` on here, the others in into_raw_arms (G182: its frame, the union
    /// of their locals, was paid by every nesting level of an expression;
    /// ~670 B on the board).
    fn into_raw(&mut self, dest: Place, e: ExprId) {
        let span = self.sp(e);
        match self.ast[e].kind {
            ExprKind::Paren(x) => self.expr_into(dest, x),
            ExprKind::Call(f, args) => self.call_expr(dest, e, f, args),
            ExprKind::MethodCall(mc) => self.method_call(dest, e, mc),
            ExprKind::If(..) => self.if_chain(dest, e),
            ExprKind::Match(scrut, arms) => self.match_expr(dest, e, scrut, arms),
            ExprKind::Struct(_, fields, base) => self.struct_lit(dest, e, fields, base),
            ExprKind::Closure(c) => self.closure_expr(dest, e, c),
            ExprKind::Macro(m) => self.macro_expr(dest, e, m),
            ExprKind::Try(x) => self.try_expr(dest, e, x),
            ExprKind::Binary(op, a, b) if !matches!(op, AB::And | AB::Or) => self.binary_into(dest, op, a, b, span, None),
            _ => self.into_raw_arms(dest, e),
        }
    }

    #[inline(never)]
    fn into_raw_arms(&mut self, dest: Place, e: ExprId) {
        let ex = self.ast[e];
        let span = ex.sp;
        let ty = self.ety(e);
        let p = self.s.p;
        match ex.kind {
            ExprKind::Lit(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Unary(AU::Deref, _) => {
                let op = self.operand_raw(e);
                self.assign(dest, Rvalue::Use(op), span);
            }
            ExprKind::Unary(op, x) => {
                if op == AU::Neg && matches!(self.ast[self.peel(x)].kind, ExprKind::Lit(_)) && self.t.adj(x) == Adjust::default() {
                    let o = self.operand_raw(e);
                    self.assign(dest, Rvalue::Use(o), span);
                    return;
                }
                let xt = self.adjusted_ty(x, self.ety(x));
                if op != AU::Deref && self.op_overloaded(xt) {
                    // `Neg::neg(x)`, `Not::not(x)`
                    let ops = self.call_operands(&[x]);
                    self.op_call(dest, 9 + (op == AU::Not) as usize, xt, &[], ops, span);
                    return;
                }
                let o = self.operand(x);
                let rv = self.unop(op, o, ty, span);
                self.assign(dest, rv, span);
            }
            ExprKind::Ref(m, x) => {
                let px = self.peel(x);
                let bk = if m == ast::Mutability::Mut { BorrowKind::Mut } else { BorrowKind::Shared };
                // an extending borrow's operand lives as long as the `let`'s
                // block: the temporary at the root of the operand's place
                // (rustc's `ET = *ET | ET[..] | ET.f | (ET) | rvalue`), so
                // `&mut [(0, 0)][..]` and `&S { .. }.f` extend theirs too
                let outer = self.ext_target;
                self.ext_target = if self.ext.contains(&e) { Some(self.ext_depth) } else { None };
                if let ExprKind::Index(base, idx) = self.ast[px].kind {
                    if matches!(self.ast[self.peel(idx)].kind, ExprKind::Range(..)) && self.t.adj(x) == Adjust::default() {
                        let (op, _) = self.subslice(px, base, idx, bk);
                        self.ext_target = outer;
                        self.assign(dest, Rvalue::Use(op), span);
                        return;
                    }
                }
                let place = self.place_adj(x);
                self.ext_target = outer;
                self.assign(dest, Rvalue::Ref(bk, place), span);
            }
            ExprKind::Binary(AB::And, a, b) | ExprKind::Binary(AB::Or, a, b) => {
                let is_and = matches!(ex.kind, ExprKind::Binary(AB::And, ..));
                // both operands are terminating scopes (rustc): `a`'s
                // temporaries are dropped before `b` runs
                let ca = self.terminating_bool(a, span);
                let rhs = self.new_block();
                let short = self.new_block();
                let join = self.new_block();
                let (on_false, on_true) = if is_and { (short, rhs) } else { (rhs, short) };
                self.term(TermKind::SwitchInt { discr: ca, targets: alloc::vec![(0, on_false)], otherwise: on_true }, span);
                self.cur = short;
                self.assign(dest.clone(), Rvalue::Use(self.c_bool(!is_and)), span);
                self.goto(join, span);
                self.cur = rhs;
                self.push_scope();
                self.expr_into(dest, b);
                self.pop_scope(span);
                self.goto(join, span);
                self.cur = join;
            }
            ExprKind::Block(b, label) => {
                if label.is_some() {
                    // a `break` goes through `brk`: the tail's temporaries
                    // that outlive the block (edition 2021) are live after
                    // it on every path, so a break makes their storage live
                    // (they are uninitialized there: no drop)
                    let brk = self.new_block();
                    let exit = self.new_block();
                    let depth = self.scope_depth();
                    self.loops.push(LoopFrame { expr: e, brk, cont: None, dest: dest.clone(), depth });
                    let moved = self.block_into(dest, b);
                    self.loops.pop();
                    self.goto(exit, span);
                    self.cur = brk;
                    for l in moved {
                        self.stmt(StmtKind_::StorageLive(l), span);
                    }
                    self.goto(exit, span);
                    self.cur = exit;
                } else {
                    self.block_into(dest, b);
                }
            }
            ExprKind::Loop(body, _) => {
                let head = self.new_block();
                let exit = self.new_block();
                self.goto(head, span);
                self.cur = head;
                let depth = self.scope_depth();
                self.loops.push(LoopFrame { expr: e, brk: exit, cont: Some(head), dest, depth });
                self.block_discard(body);
                self.loops.pop();
                self.goto(head, span);
                self.cur = exit;
            }
            ExprKind::While(c, body, _) => {
                let head = self.new_block();
                let exit = self.new_block();
                self.goto(head, span);
                self.cur = head;
                let depth = self.scope_depth();
                self.push_scope();
                let fail = if self.has_let(c) { self.new_block() } else { exit };
                self.cond(c, fail);
                self.loops.push(LoopFrame { expr: e, brk: exit, cont: Some(head), dest: dest.clone(), depth });
                self.block_discard(body);
                self.loops.pop();
                self.leave_on(fail, exit, depth, span);
                self.pop_scope(span);
                self.goto(head, span);
                self.cur = exit;
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            ExprKind::Break(_, val) => {
                let Some(target) = self.t.target(e) else {
                    self.term(TermKind::Unreachable, span);
                    return;
                };
                let Some(fi) = self.loops.iter().rposition(|l| l.expr == target) else { return };
                let (fdest, brk, depth) = (self.loops[fi].dest.clone(), self.loops[fi].brk, self.loops[fi].depth);
                match val {
                    Some(v) => self.expr_into(fdest, v),
                    None => {
                        if !matches!(self.ast[target].kind, ExprKind::While(..) | ExprKind::For(..)) {
                            self.assign(fdest, Rvalue::Use(self.c_unit()), span);
                        }
                    }
                }
                self.dead_above(depth, span);
                self.goto(brk, span);
            }
            ExprKind::Return(val) => {
                match val {
                    Some(v) => self.expr_into(Place::local(RETURN_PLACE), v),
                    None => self.assign(Place::local(RETURN_PLACE), Rvalue::Use(self.c_unit()), span),
                }
                self.dead_above(0, span);
                self.term(TermKind::Return, span);
            }
            // `a..b` as a value: `Range { start: a, end: b }` (3.2.3)
            ExprKind::Range(Some(a), Some(b), _) => self.range_value(dest, a, b, ty, span),
            // `a..`, `..b`, `..`, `..=b` (G63, G63b): RangeFrom { start },
            // RangeTo { end }, RangeFull, RangeToInclusive { end }
            ExprKind::Range(a, b, _) => {
                let TyKind::Adt(r, args) = self.s.tcx.kind(ty).clone() else { return };
                let ops = a.or(b).map(|x| self.operand(x)).into_iter().collect();
                self.assign(dest, Rvalue::Aggregate(AggKind::Adt(r, 0, args), ops), span);
            }
            ExprKind::Tuple(l) => {
                let xs: &'a [ExprId] = { let a: &'a Ast = self.ast; a.list(l) };
                if xs.is_empty() {
                    self.assign(dest, Rvalue::Use(self.c_unit()), span);
                    return;
                }
                let ops = self.operands_in_order(xs);
                self.assign(dest, Rvalue::Aggregate(AggKind::Tuple, ops), span);
            }
            ExprKind::Array(l) => {
                let xs: &'a [ExprId] = { let a: &'a Ast = self.ast; a.list(l) };
                let el = match *self.s.tcx.kind(ty) {
                    TyKind::Array(el, _) => el,
                    _ => p.unit,
                };
                let ops = self.operands_in_order(xs);
                self.assign(dest, Rvalue::Aggregate(AggKind::Array(el), ops), span);
            }
            ExprKind::Repeat(x, _) => {
                let n = match *self.s.tcx.kind(ty) {
                    TyKind::Array(_, n) => n,
                    _ => 0,
                };
                let o = self.operand(x);
                self.assign(dest, Rvalue::Repeat(o, n), span);
            }
            _ => self.into_raw_more(dest, e),
        }
    }

    /// into_raw's arms that don't nest (or rarely): their locals out of the
    /// frames of the recursive ones (G182).
    #[inline(never)]
    fn into_raw_more(&mut self, dest: Place, e: ExprId) {
        let ex = self.ast[e];
        let span = ex.sp;
        let ty = self.ety(e);
        match ex.kind {
            ExprKind::Path(_) => match self.t.res(e) {
                // a tuple ctor as a value (not called): it would need a
                // synthesized ctor fn to take the address of
                // G48: a tuple ctor as a value: its synthesized fn's address
                Res::Ctor(a, v) if matches!(self.s.tcx.kind(ty), TyKind::FnPtr(..)) => {
                    let kind = match self.s.tcx.kind(ty).clone() {
                        TyKind::FnPtr(_, r) if self.s.adtinfo[a.0 as usize].lifetimes == 0 => {
                            let targs = match self.s.tcx.kind(r) {
                                TyKind::Adt(_, xs) => xs.clone(),
                                _ => Vec::new(),
                            };
                            let f = clone::ctor_fn(self.s, a, v);
                            match self.s.callee(f, targs) {
                                Callee::Fn(f) => ConstKind::FnAddr(f),
                                Callee::Generic(f, a) | Callee::Trait(f, a) => ConstKind::GenericFnAddr(f, a),
                                Callee::Ptr(_) | Callee::Virtual(..) => ConstKind::Zst,
                            }
                        }
                        _ => {
                            self.s.unsupported(self.file, span, "a constructor of a type with lifetimes used as a function value");
                            ConstKind::Zst
                        }
                    };
                    self.assign(dest, Rvalue::Use(Operand::Const(Const { ty, kind })), span);
                }
                Res::Ctor(a, v) => {
                    let args = match self.s.tcx.kind(ty) {
                        TyKind::Adt(_, args) => args.clone(),
                        _ => Vec::new(),
                    };
                    self.assign(dest, Rvalue::Aggregate(AggKind::Adt(a, v, args), Vec::new()), span);
                }
                Res::Const(c) if !self.is_static(c) => match self.s.const_init(c) {
                    Some(f) => self.call_into(Callee::Fn(f), Vec::new(), dest, false, span),
                    None => {
                        let v = self.s.const_value(c).unwrap_or(CVal::Agg(Vec::new()));
                        self.cval_into(dest, &v, ty, span);
                    }
                },
                Res::ConstFn(f) => {
                    let c = self.s.callee(f, self.t.margs(e).to_vec());
                    self.call_into(c, Vec::new(), dest, false, span);
                }
                // G153: N's value, `size_of::<[u8; N]>()` (mono sizes it)
                Res::ConstParam(i) => {
                    let at = self.ty(TyKind::Array(self.s.p.u8_, crate::ty::LENP + i));
                    self.assign(dest, Rvalue::NullaryOp(NullOp::SizeOf, at), span);
                }
                _ => {
                    let op = self.operand_raw(e);
                    self.assign(dest, Rvalue::Use(op), span);
                }
            },
            ExprKind::Assign(lhs, rhs) => {
                if let ExprKind::Path(pth) = self.ast[lhs].kind {
                    let segs = self.ast.list(self.ast[pth].segs);
                    if segs.len() == 1 && segs[0].name == crate::syntax::intern::sym::UNDERSCORE && self.t.res(lhs) == Res::None {
                        let _ = self.operand(rhs);
                        self.assign(dest, Rvalue::Use(self.c_unit()), span);
                        return;
                    }
                }
                // the value is read before the place is evaluated (a read
                // through a deref, `*Index::index(&v, j)`, in a temporary,
                // as call arguments: `v[i] = v[j]` reads `v` before
                // IndexMut's `&mut v`)
                let v = self.operand(rhs);
                let v = self.pin_deref(v, rhs);
                let pl = self.place(lhs);
                // the old value is dropped first (elaboration removes the
                // Drop of a place not initialized yet)
                self.drop_place(pl.clone(), span);
                self.assign(pl, Rvalue::Use(v), span);
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            ExprKind::AssignOp(op, lhs, rhs) => {
                let lt = self.adjusted_ty(lhs, self.ety(lhs));
                let w = crate::sema::bin_which(op, true);
                if w.is_some() && self.op_overloaded(lt) {
                    // `AddAssign::add_assign(&mut a, b)`: the place and its
                    // (two-phase) borrow first, as rustc's for non-scalars
                    let pl = self.place(lhs);
                    let mt = self.ty(TyKind::Ref(Mutbl::Mut, lt));
                    let r = self.rv_temp(Rvalue::Ref(BorrowKind::TwoPhaseMut, pl), mt, span);
                    let bt = self.adjusted_ty(rhs, self.ety(rhs));
                    let mut ops = self.call_operands(&[rhs]);
                    ops.insert(0, Operand::Move(Place::local(r)));
                    self.op_call(dest, w.unwrap_or_default(), lt, &[bt], ops, span);
                    return;
                }
                // as Assign's: `v[i] += v[j]`
                let v = self.operand(rhs);
                let v = self.pin_deref(v, rhs);
                let pl = self.place(lhs);
                let lt = self.place_ty(&pl);
                let rv = self.binop(op, Operand::Copy(pl.clone()), v, lt, span);
                self.assign(pl, rv, span);
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            ExprKind::Cast(x, at) => {
                let mut from = self.adjusted_ty(x, self.ety(x));
                let o = match (self.s.tcx.kind(from).clone(), self.s.tcx.kind(ty).clone()) {
                    // `r as *mut T` (r: &mut T, a place): rustc's `&raw mut
                    // *r`, a reborrow, so `r` isn't moved (G16)
                    (TyKind::Ref(Mutbl::Mut, inner), TyKind::RawPtr(m, _)) if crate::sema::typeck::is_place(self.ast, x) => {
                        let pl = proj(&self.place_adj(x), Proj::Deref);
                        from = self.ty(TyKind::Ref(m, inner));
                        let bk = if m == Mutbl::Mut { BorrowKind::Mut } else { BorrowKind::Shared };
                        Operand::Move(Place::local(self.rv_temp(Rvalue::Ref(bk, pl), from, span)))
                    }
                    _ => self.operand(x),
                };
                let rv = self.cast(o, from, ty, span);
                // `x as &'static T`: the lifetimes it names, for borrowck
                // (rustc's AscribeUserType on the cast's value)
                match self.s.ascribe_slots(self.ast, at, ty, self.body.func, self.file) {
                    Some(slots) => {
                        let l = self.rv_temp(rv, ty, span);
                        self.stmt(StmtKind_::Ascribe(l, slots), span);
                        self.assign(dest, Rvalue::Use(Operand::Move(Place::local(l))), span);
                    }
                    None => self.assign(dest, rv, span),
                }
            }
            ExprKind::For(pat, iter, body, _) => match self.ast[iter].kind {
                ExprKind::Range(Some(_), Some(_), _) => self.for_range(dest, e, pat, iter, body),
                _ => self.for_iter(dest, e, pat, iter, body),
            },
            ExprKind::Continue(_) => {
                let Some(target) = self.t.target(e) else { return };
                let Some(fi) = self.loops.iter().rposition(|l| l.expr == target) else { return };
                let (cont, depth) = (self.loops[fi].cont, self.loops[fi].depth);
                self.dead_above(depth, span);
                if let Some(c) = cont {
                    self.goto(c, span);
                }
            }
            _ => {
                let what = cat(&["this expression (", kind_name(&ex.kind), ")"]);
                self.s.unsupported(self.file, span, &what);
            }
        }
    }

    fn unop(&mut self, op: AU, o: Operand, ty: TyId, span: Sp) -> Rvalue {
        match op {
            AU::Not => Rvalue::UnOp(UnOp::Not, o),
            AU::Neg => {
                if let TyKind::Int(it) = *self.s.tcx.kind(ty) {
                    if self.s.opts.overflow_checks {
                        let p = self.s.p;
                        let min = int_bits(crate::sema::consts::int_range(it).0, it);
                        let c = self.rv_temp(Rvalue::BinOp(BinOp::Eq, o.clone(), self.c_int(ty, min)), p.bool_, span);
                        let next = self.new_block();
                        self.term(TermKind::Assert { cond: Operand::Move(Place::local(c)), expected: false, msg: AssertKind::OverflowNeg, target: next }, span);
                        self.cur = next;
                    }
                }
                Rvalue::UnOp(UnOp::Neg, o)
            }
            AU::Deref => Rvalue::Use(o),
        }
    }

    /// A binary operation with its checks; `ty` is the operands' type.
    pub fn binop(&mut self, op: AB, a: Operand, b: Operand, ty: TyId, span: Sp) -> Rvalue {
        let p = self.s.p;
        let k = self.s.tcx.kind(ty).clone();
        let bop = match op {
            AB::Add => BinOp::Add,
            AB::Sub => BinOp::Sub,
            AB::Mul => BinOp::Mul,
            AB::Div => BinOp::Div,
            AB::Rem => BinOp::Rem,
            AB::BitXor => BinOp::BitXor,
            AB::BitAnd => BinOp::BitAnd,
            AB::BitOr => BinOp::BitOr,
            AB::Shl => BinOp::Shl,
            AB::Shr => BinOp::Shr,
            AB::Eq => BinOp::Eq,
            AB::Ne => BinOp::Ne,
            AB::Lt => BinOp::Lt,
            AB::Le => BinOp::Le,
            AB::Gt => BinOp::Gt,
            AB::Ge => BinOp::Ge,
            AB::And => BinOp::BitAnd,
            AB::Or => BinOp::BitOr,
        };
        // comparisons through references and of &str
        if matches!(bop, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
            if let TyKind::Ref(_, inner) = k {
                if *self.s.tcx.kind(inner) == TyKind::Str {
                    if !matches!(bop, BinOp::Eq | BinOp::Ne) {
                        return self.pord_call(op, a, b, ty, ty, span);
                    }
                    let f = self.str_eq_fn();
                    let r = self.call(f, alloc::vec![a, b], span);
                    return if bop == BinOp::Eq {
                        Rvalue::Use(Operand::Move(Place::local(r)))
                    } else {
                        Rvalue::UnOp(UnOp::Not, Operand::Move(Place::local(r)))
                    };
                }
                let da = self.deref_op(a, ty, span);
                let db = self.deref_op(b, ty, span);
                return self.binop(op, da, db, inner, span);
            }
            if !matches!(k, TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char) {
                if let TyKind::Tuple(ref ts) = k {
                    if ts.is_empty() {
                        return Rvalue::Use(self.c_bool(matches!(bop, BinOp::Eq | BinOp::Le | BinOp::Ge)));
                    }
                }
                if !matches!(bop, BinOp::Eq | BinOp::Ne) {
                    return self.pord_call(op, a, b, ty, ty, span);
                }
                return self.peq_call(bop == BinOp::Ne, a, b, ty, ty, span);
            }
            return Rvalue::BinOp(bop, a, b);
        }
        let TyKind::Int(it) = k else { return Rvalue::BinOp(bop, a, b) };
        match bop {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Shl | BinOp::Shr if self.s.opts.overflow_checks => {
                let tt = self.ty(TyKind::Tuple(alloc::vec![ty, p.bool_]));
                let t = self.rv_temp(Rvalue::CheckedBinOp(bop, a, b), tt, span);
                let next = self.new_block();
                self.term(
                    TermKind::Assert { cond: Operand::Move(proj(&Place::local(t), Proj::Field(1))), expected: false, msg: AssertKind::Overflow(bop), target: next },
                    span,
                );
                self.cur = next;
                Rvalue::Use(Operand::Move(proj(&Place::local(t), Proj::Field(0))))
            }
            BinOp::Div | BinOp::Rem => {
                let b = match b {
                    Operand::Const(_) => b,
                    _ => Operand::Copy(Place::local(self.to_temp(b, ty, span))),
                };
                // a constant divisor: its checks are decided now (0 and -1
                // keep theirs; the others can't fail)
                let bc = match &b {
                    Operand::Const(Const { kind: ConstKind::Int(v), .. }) => Some(*v),
                    _ => None,
                };
                let m1 = int_bits(-1, it);
                let a = match a {
                    Operand::Const(_) => a,
                    Operand::Copy(ref pl) if pl.proj.is_empty() => a,
                    // the overflow check reads it too
                    _ if it.signed() && bc.is_none_or(|v| v == m1) => Operand::Copy(Place::local(self.to_temp(a, ty, span))),
                    _ => a,
                };
                if bc.is_none_or(|v| v == 0) {
                    let zero = self.rv_temp(Rvalue::BinOp(BinOp::Eq, b.clone(), self.c_int(ty, 0)), p.bool_, span);
                    let next = self.new_block();
                    let msg = if bop == BinOp::Div { AssertKind::DivByZero } else { AssertKind::RemByZero };
                    self.term(TermKind::Assert { cond: Operand::Move(Place::local(zero)), expected: false, msg, target: next }, span);
                    self.cur = next;
                }
                if it.signed() && bc.is_none_or(|v| v == m1) {
                    let min = int_bits(crate::sema::consts::int_range(it).0, it);
                    let is_m1 = self.rv_temp(Rvalue::BinOp(BinOp::Eq, b.clone(), self.c_int(ty, m1)), p.bool_, span);
                    let is_min = self.rv_temp(Rvalue::BinOp(BinOp::Eq, a.clone(), self.c_int(ty, min)), p.bool_, span);
                    let both = self.rv_temp(
                        Rvalue::BinOp(BinOp::BitAnd, Operand::Move(Place::local(is_m1)), Operand::Move(Place::local(is_min))),
                        p.bool_,
                        span,
                    );
                    let next = self.new_block();
                    self.term(TermKind::Assert { cond: Operand::Move(Place::local(both)), expected: false, msg: AssertKind::Overflow(bop), target: next }, span);
                    self.cur = next;
                }
                Rvalue::BinOp(bop, a, b)
            }
            _ => Rvalue::BinOp(bop, a, b),
        }
    }

    /// `*op` for an operand of reference type `ty`.
    /// The place an operand reads (a constant goes into a temporary).
    /// `a op b` into `dest` (out of into_raw: its frame is the deep
    /// recursion's).
    #[inline(never)]
    /// An `if` and its `else if` chain (G179), into `dest`: one level at a
    /// time in a loop, the joins after, innermost first (a recursion per
    /// `else if` was ~700 B of board stack each).
    fn if_chain(&mut self, dest: Place, mut e: ExprId) {
        let mut pend = Vec::new();
        loop {
            let ExprKind::If(c, then, els) = self.ast[e].kind else { return };
            let span = self.sp(e);
            let else_bb = self.new_block();
            let join = self.new_block();
            // Edition 2021: an `if let`'s scrutinee temporaries live
            // through the whole `if`, else branch included, to the end
            // of the enclosing terminating scope (2024: they are
            // dropped before the else branch)
            let long = self.s.opts.edition == crate::syntax::Edition::E2021 && self.has_let(c);
            let d0 = self.scope_depth();
            let m0 = self.ext_made.len();
            self.push_scope();
            let fail = if !long && self.has_let(c) { self.new_block() } else { else_bb };
            self.cond(c, fail);
            if long {
                // the bindings end with the `then` branch, in a scope of
                // their own (the scrutinee's temporaries stay)
                let start = *self.scope_marks.last().unwrap_or(&0) as usize;
                let mut k = self.scope_locals.len();
                while k > start && self.body.locals[self.scope_locals[k - 1].0 as usize].kind == LocalKind::User {
                    k -= 1;
                }
                let binds: Vec<Local> = self.scope_locals.drain(k..).collect();
                self.push_scope();
                self.scope_locals.extend(binds);
                self.block_into(dest.clone(), then);
                self.pop_scope(span);
            } else {
                self.block_into(dest.clone(), then);
                self.leave_on(fail, else_bb, d0, span);
                self.pop_scope(span);
            }
            let then_end = (self.cur, m0, self.ext_made.len());
            self.cur = else_bb;
            match els {
                // the `else` branch is a terminating scope, as `then`:
                // its tail's temporaries are dropped at its end, not at
                // the end of the enclosing statement
                Some(x) if self.t.adj(x) == Adjust::default() && matches!(self.ast[x].kind, ExprKind::If(..)) => {
                    // `else if`: the next level (expr_into's), this one's
                    // join after it; the `then` block's statements are
                    // moved out of their chunk meanwhile (G201: a chain's
                    // open then-blocks held a chunk each, 1152 B on the
                    // board, until its end)
                    self.seal(then_end.0 .0 as usize);
                    self.push_scope();
                    pend.push((join, then_end, span, long));
                    e = x;
                    continue;
                }
                Some(x) => {
                    self.push_scope();
                    self.expr_into(dest.clone(), x);
                    self.pop_scope(span);
                }
                None => self.assign(dest.clone(), Rvalue::Use(self.c_unit()), span),
            }
            let (mut join, mut then_end, mut span, mut long) = (join, then_end, span, long);
            loop {
                let else_end = (self.cur, then_end.2, self.ext_made.len());
                self.join_branches(&[then_end, else_end], join, span);
                self.cur = join;
                if long {
                    // the `if` itself is no terminating scope: as a match
                    // scrutinee's, the temporaries live on in the enclosing
                    // one (to the end of the statement)
                    self.scope_marks.pop();
                }
                let Some(next) = pend.pop() else { return };
                (join, then_end, span, long) = next;
                self.pop_scope(span);
            }
        }
    }

    /// `a op b` into `dest`; `pre`: `a`'s value, already made (a chain
    /// link's, by chain_operand).
    fn binary_into(&mut self, dest: Place, op: AB, a: ExprId, b: ExprId, span: Sp, pre: Option<Operand>) {
        let mut at = self.adjusted_ty(a, self.ety(a));
        let mut bt = self.adjusted_ty(b, self.ety(b));
        let w = crate::sema::bin_which(op, false);
        if w.is_some() && self.op_overloaded(at) {
            // `Add::add(a, b)`
            let ops = self.call_operands(&[a, b]);
            self.op_call(dest, w.unwrap_or_default(), at, &[bt], ops, span);
            return;
        }
        // a comparison through PartialEq/PartialOrd borrows its
        // operands (`a == W { .. }` doesn't move `a`; nor `a[..] ==
        // b[..]`, unsized places)
        let by_ref = matches!(op, AB::Eq | AB::Ne | AB::Lt | AB::Le | AB::Gt | AB::Ge) && matches!(self.s.tcx.kind(at), TyKind::Adt(..) | TyKind::Tuple(_) | TyKind::Array(..) | TyKind::Param(_) | TyKind::Slice(_) | TyKind::Str | TyKind::Dyn(..));
        let (oa, ob) = if by_ref {
            let pa = self.place_adj(a);
            let pb = self.place_adj(b);
            if *self.s.tcx.kind(at) == TyKind::Str && at == bt {
                // str places compare as &str
                let sr = self.s.p.str_ref;
                (at, bt) = (sr, sr);
                let ra = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, pa), sr, span);
                let rb = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, pb), sr, span);
                (Operand::Move(Place::local(ra)), Operand::Move(Place::local(rb)))
            } else {
                (Operand::Copy(pa), Operand::Copy(pb))
            }
        } else if pre.is_some() || self.chain_link(a) {
            // (operands_in_order's pin of `a`: a temporary already)
            let oa = match pre {
                Some(o) => o,
                None => self.chain_operand(a),
            };
            (oa, self.operand(b))
        } else {
            let mut ops = self.operands_in_order(&[a, b]).into_iter();
            (ops.next().unwrap(), ops.next().unwrap())
        };
        // `a == b` of different types (a user `PartialEq<B> for A`),
        // `&A == &B` as `*a == *b` (core's blanket impls, G28)
        let (oa, ob, at, bt) = self.peel_refs(oa, ob, at, bt, span);
        // (`&[T] == &[T; N]` is the slices' own, typeck's unsize; but a
        // `&[T]` against a non-reference is an impl's: `&s[..] == w`, G76)
        let both_refs = matches!(self.s.tcx.kind(at), TyKind::Ref(..)) && matches!(self.s.tcx.kind(bt), TyKind::Ref(..));
        let rv = if matches!(op, AB::Eq | AB::Ne) && at != bt && !(both_refs && (self.is_slice_ref_ty(at) || self.is_slice_ref_ty(bt))) {
            self.peq_call(op == AB::Ne, oa, ob, at, bt, span)
        } else if matches!(op, AB::Lt | AB::Le | AB::Gt | AB::Ge) && at != bt {
            self.pord_call(op, oa, ob, at, bt, span)
        } else {
            self.binop(op, oa, ob, at, span)
        };
        self.assign(dest, rv, span);
    }

    /// Whether `x` is a link of a left-deep chain of scalar operators
    /// (`x + y` in `x + y + z`): its value a temporary, by binop.
    fn chain_link(&mut self, x: ExprId) -> bool {
        let ExprKind::Binary(op, a, _) = self.ast[x].kind else { return false };
        if matches!(op, AB::And | AB::Or | AB::Eq | AB::Ne | AB::Lt | AB::Le | AB::Gt | AB::Ge) || self.t.adj(x) != Adjust::default() || self.ext_target.is_some() {
            return false;
        }
        let at = self.adjusted_ty(a, self.ety(a));
        !self.op_overloaded(at)
    }

    /// G179: the value of chain link `a`, as operand(a) would make it
    /// (to_temp_e and binary_into, one recursion per term: ~1.3 KiB of board
    /// stack each), in a loop: the links' temporaries outermost first, then
    /// the links from the leftmost up.
    #[inline(never)]
    fn chain_operand(&mut self, a: ExprId) -> Operand {
        let mut spine = Vec::new();
        let mut x = a;
        while self.chain_link(x) {
            let l = self.temp(self.ety(x), self.sp(x));
            spine.push((x, l));
            let ExprKind::Binary(_, xa, _) = self.ast[x].kind else { break };
            x = xa;
        }
        let mut prev: Option<Operand> = None;
        while let Some((e, l)) = spine.pop() {
            let ExprKind::Binary(op, xa, xb) = self.ast[e].kind else { break };
            let span = self.sp(e);
            self.binary_into(Place::local(l), op, xa, xb, span, prev.take());
            self.initialized(l);
            prev = Some(self.use_place(Place::local(l), self.ety(e)));
        }
        prev.unwrap_or_else(|| self.operand(a))
    }

    /// `&A == &B` (A != B) as `*a == *b`: past their equal references.
    #[inline(never)]
    fn peel_refs(&mut self, mut oa: Operand, mut ob: Operand, mut at: TyId, mut bt: TyId, span: Sp) -> (Operand, Operand, TyId, TyId) {
        // (not slices: `&[A] == &[B]` stays the compiler-known slice compare)
        while at != bt && !self.is_slice_ref_ty(at) && !self.is_slice_ref_ty(bt) {
            let (&TyKind::Ref(_, x), &TyKind::Ref(_, y)) = (self.s.tcx.kind(at), self.s.tcx.kind(bt)) else { break };
            oa = Operand::Copy(proj(&self.op_place(oa, at, span), Proj::Deref));
            ob = Operand::Copy(proj(&self.op_place(ob, bt, span), Proj::Deref));
            (at, bt) = (x, y);
        }
        (oa, ob, at, bt)
    }

    fn op_place(&mut self, op: Operand, ty: TyId, span: Sp) -> Place {
        match op {
            Operand::Copy(p) | Operand::Move(p) => p,
            Operand::Const(_) => Place::local(self.to_temp(op, ty, span)),
        }
    }

    fn deref_op(&mut self, op: Operand, ty: TyId, span: Sp) -> Operand {
        let place = match op {
            Operand::Copy(p) | Operand::Move(p) => p,
            Operand::Const(_) => Place::local(self.to_temp(op, ty, span)),
        };
        let inner = match *self.s.tcx.kind(ty) {
            TyKind::Ref(_, i) => i,
            _ => ty,
        };
        self.use_place(proj(&place, Proj::Deref), inner)
    }

    /// The address of fn `f` at `targs` (a reify's, a cast's): an instance's
    /// once mono decides it.
    fn fn_addr(&mut self, f: FnId, targs: Vec<TyId>, span: Sp) -> ConstKind {
        let c = self.s.callee(f, targs);
        // (a trait's declaration may land on a compiler-known operator)
        if self.s.is_track_caller(f) || matches!(c, Callee::Fn(x) if self.s.is_track_caller(x)) {
            self.s.unsupported(self.file, span, "the address of a `#[track_caller]` fn");
        }
        match c {
            Callee::Fn(f) => ConstKind::FnAddr(f),
            Callee::Generic(f, a) | Callee::Trait(f, a) => ConstKind::GenericFnAddr(f, a),
            Callee::Ptr(_) | Callee::Virtual(..) => ConstKind::Zst,
        }
    }

    fn cast(&mut self, o: Operand, from: TyId, to: TyId, span: Sp) -> Rvalue {
        let fk = self.s.tcx.kind(from).clone();
        let tk = self.s.tcx.kind(to).clone();
        let kind = match (&fk, &tk) {
            (TyKind::Int(_) | TyKind::Bool | TyKind::Char, TyKind::Int(_) | TyKind::Char) => CastKind::IntToInt,
            (TyKind::Int(_), TyKind::Float(_)) => CastKind::IntToFloat,
            (TyKind::Float(_), TyKind::Int(_)) => CastKind::FloatToInt,
            (TyKind::Float(_), TyKind::Float(_)) => CastKind::FloatToFloat,
            // a fn item to a fn pointer, and (G232) to an integer or a raw
            // pointer: its address as a reify's (an instance's, so
            // `id::<u8> as usize` too), then on as a fn pointer
            (TyKind::FnDef(f, targs), TyKind::FnPtr(..) | TyKind::Int(_) | TyKind::RawPtr(..)) => {
                let (f, targs) = (*f, targs.clone());
                let fp = self.fn_ptr_ty(f, &targs);
                let kind = self.fn_addr(f, targs, span);
                let a = self.rv_temp(Rvalue::Use(Operand::Const(Const { ty: fp, kind })), fp, span);
                return self.cast(Operand::Move(Place::local(a)), fp, to, span);
            }
            // a fn pointer is a usize to codegen (layout::int_of); to a raw
            // pointer it is PtrToPtr (below)
            (TyKind::FnPtr(..), TyKind::Int(_)) => CastKind::IntToInt,
            // a thin pointer is a usize to codegen
            (TyKind::Int(_), TyKind::RawPtr(..)) | (TyKind::RawPtr(..), TyKind::Int(_)) => CastKind::IntToInt,
            (TyKind::Adt(..), TyKind::Int(_)) => {
                // `as` consumes a non-Copy enum: move it out first (rustc's
                // MIR does the same), so a second cast is E0382
                let pl = match o {
                    Operand::Copy(p) => p,
                    Operand::Move(_) | Operand::Const(_) => Place::local(self.to_temp(o, from, span)),
                };
                let isz = self.s.p.isize_;
                let d = self.rv_temp(Rvalue::Discriminant(pl), isz, span);
                return Rvalue::Cast(CastKind::IntToInt, Operand::Move(Place::local(d)), to);
            }
            _ if from == to => return Rvalue::Use(o),
            _ => CastKind::PtrToPtr,
        };
        if from == to {
            return Rvalue::Use(o);
        }
        Rvalue::Cast(kind, o, to)
    }

    #[inline(never)]
    fn call_expr(&mut self, dest: Place, e: ExprId, f: ExprId, args: ast::List<ExprId>) {
        let span = self.sp(e);
        let args: &'a [ExprId] = { let a: &'a Ast = self.ast; a.list(args) };
        match self.t.res(e) {
            Res::Fn(fid) if matches!(self.s.fninfo[fid.0 as usize].src, crate::sema::FnSrc::Intrinsic(_)) => {
                let crate::sema::FnSrc::Intrinsic(k) = self.s.fninfo[fid.0 as usize].src else { unreachable!() };
                let targs = match self.s.tcx.kind(self.ety(f)) {
                    TyKind::FnDef(_, a) => a.clone(),
                    _ => Vec::new(),
                };
                self.intrinsic(dest, k, args, &targs, span);
            }
            // `drop(x)`: x moved into a temporary that is dropped now
            Res::Fn(fid) if Some(fid) == self.s.mem_drop && args.len() == 1 => {
                let ty = self.adjusted_ty(args[0], self.ety(args[0]));
                let o = self.operand(args[0]);
                let t = self.temp(ty, span);
                self.assign(Place::local(t), Rvalue::Use(o), span);
                self.drop_place(Place::local(t), span);
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            Res::Fn(fid) => {
                let ops = self.call_operands(args);
                let div = self.s.tcx.func(fid).diverges;
                let targs = match self.s.tcx.kind(self.ety(f)) {
                    TyKind::FnDef(_, a) => a.clone(),
                    _ => Vec::new(),
                };
                self.ascribe_call(f, None, fid, &targs, span);
                let c = self.s.callee(fid, targs);
                // `A::<'a>::new(..)` returning that A: the lifetimes the
                // path names, on the result (rustc's user type of the path)
                if let Some(slots) = self.path_self_slots(f, self.ety(e)) {
                    let rt = self.ety(e);
                    let l = self.temp(rt, span);
                    self.call_into(c, ops, Place::local(l), div, span);
                    self.stmt(StmtKind_::Ascribe(l, slots), span);
                    self.assign(dest, Rvalue::Use(Operand::Move(Place::local(l))), span);
                    return;
                }
                self.call_into(c, ops, dest, div, span);
            }
            Res::Ctor(a, v) => {
                let ops = self.operands_in_order(args);
                let targs = match self.s.tcx.kind(self.ety(e)) {
                    TyKind::Adt(_, x) => x.clone(),
                    _ => Vec::new(),
                };
                self.assign(dest, Rvalue::Aggregate(AggKind::Adt(a, v, targs), ops), span);
            }
            Res::FnTrait(k) => self.call_fn_trait(dest, e, f, args, k),
            Res::Exit => {
                let ops = self.operands_in_order(args);
                let fid = self.s.rt_fn(crate::sema::rt::RtFn::Exit);
                self.call_into(Callee::Fn(fid), ops, dest, true, span);
            }
            _ => {
                // the pointer in a local of its own, read before the
                // arguments, as rustc's (`(w.write)(&mut w.inner, ..)`)
                let fo = match self.operand(f) {
                    Operand::Copy(p) | Operand::Move(p) if !p.proj.is_empty() => {
                        let ft = self.adjusted_ty(f, self.ety(f));
                        Operand::Move(Place::local(self.to_temp(Operand::Copy(p), ft, span)))
                    }
                    o => o,
                };
                let ops = self.operands_in_order(args);
                let div = self.ety(e) == self.s.p.never;
                self.call_into(Callee::Ptr(fo), ops, dest, div, span);
            }
        }
    }

    /// The lifetimes and type arguments a call names (`f::<'a, &'b T>(..)`,
    /// `x.m::<&'a T>()`: `ga`, or the last segment of path `f`), for
    /// borrowck: an AscribeCall just before its call.
    fn ascribe_call(&mut self, f: ExprId, ga: Option<ast::GenericArgsId>, callee: FnId, targs: &[TyId], span: Sp) {
        let ga = match ga {
            Some(g) => Some(g),
            None => match self.ast[self.peel(f)].kind {
                ExprKind::Path(p) => self.ast.list(self.ast[p].segs).last().and_then(|s| s.args),
                _ => None,
            },
        };
        if ga.is_none() {
            return;
        }
        if let Some((lts, targs)) = self.s.ascribe_call(self.ast, ga, callee, targs, self.body.func, self.file) {
            self.stmt(StmtKind_::AscribeCall { lts, targs }, span);
        }
    }

    /// For a call through path `f` = `A::<'a>::item` whose result `rt` is
    /// an `A`: the region slots the first segment names.
    fn path_self_slots(&mut self, f: ExprId, rt: TyId) -> Option<Vec<u32>> {
        let ExprKind::Path(p) = self.ast[self.peel(f)].kind else { return None };
        let segs = self.ast.list(self.ast[p].segs);
        if segs.len() != 2 || segs[0].args.is_none() {
            return None;
        }
        let TyKind::Adt(a, _) = *self.s.tcx.kind(rt) else { return None };
        if self.s.tcx.adt(a).name != segs[0].name {
            return None;
        }
        self.s.ascribe_path_slots(self.ast, p, 0, rt, self.body.func, self.file)
    }

    /// `Foo::<'static> { .. }` (or `Foo::<'a>(..)`) matched against a
    /// local: the lifetimes the pattern's path names, on that local.
    pub fn ascribe_pat(&mut self, pat: ast::PatId, place: &Place, span: Sp) {
        let mut q = pat;
        while let PatKind::Paren(x) = self.ast[q].kind {
            q = x;
        }
        let (PatKind::Struct(p, ..) | PatKind::TupleStruct(p, _) | PatKind::Path(p)) = self.ast[q].kind else { return };
        if !place.proj.is_empty() {
            return;
        }
        let ty = self.body.locals[place.local.0 as usize].ty;
        let n = self.ast.list(self.ast[p].segs).len();
        // the type's own segment: the last of a struct path, the one
        // before a variant (`Foo::<'a>::Bar`), or a variant's own args
        for seg in [n.wrapping_sub(1), n.wrapping_sub(2)] {
            if let Some(slots) = self.s.ascribe_path_slots(self.ast, p, seg, ty, self.body.func, self.file) {
                self.stmt(StmtKind_::Ascribe(place.local, slots), span);
                return;
            }
        }
    }

    /// Whether `t` is `&[T]` (or `&mut`): `==` against an array unsizes.
    fn is_slice_ref_ty(&self, t: TyId) -> bool {
        matches!(*self.s.tcx.kind(t), TyKind::Ref(_, i) if matches!(self.s.tcx.kind(i), TyKind::Slice(_)))
    }

    /// `a == b` (`a != b`: `ne`) as `PartialEq::eq(&a, &b)`, `a: at`,
    /// `b: bt`; the operands are borrowed, not moved. A compiler-known
    /// `ne` is `!eq`.
    pub(super) fn peq_call(&mut self, ne: bool, a: Operand, b: Operand, at: TyId, bt: TyId, span: Sp) -> Rvalue {
        let x = self.op_place(a, at, span);
        let y = self.op_place(b, bt, span);
        let Some(tr) = self.s.peq_trait else {
            let r = self.eq_call(x, y, at, false, span);
            return Rvalue::Use(Operand::Move(Place::local(r)));
        };
        let generic = crate::sema::mono::has_param(&self.s.tcx, at) || crate::sema::mono::has_param(&self.s.tcx, bt);
        let user = !generic && matches!(self.s.select(at, tr, &[bt], &[], 0), Some(crate::sema::traits::Sel::Impl(..)));
        let item = if ne && (generic || user) { 1 } else { 0 };
        let decl = self.s.traits[tr as usize].items[item].decl;
        let c = self.s.callee(decl, alloc::vec![at, bt]);
        let (ra, rb) = (self.ty(TyKind::Ref(Mutbl::Not, at)), self.ty(TyKind::Ref(Mutbl::Not, bt)));
        let pa = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, x), ra, span);
        let pb = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, y), rb, span);
        let r = self.temp(self.s.p.bool_, span);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(pa)), Operand::Move(Place::local(pb))], Place::local(r), false, span);
        if ne && item == 0 {
            Rvalue::UnOp(UnOp::Not, Operand::Move(Place::local(r)))
        } else {
            Rvalue::Use(Operand::Move(Place::local(r)))
        }
    }

    /// `a < b` (and `<=`, `>`, `>=`) through `PartialOrd::lt` (`le`, ..)
    /// with `a: at`, `b: bt`, borrowed: a user impl's, or the default
    /// body over the compiler-known `rs.pcmp.N`.
    fn pord_call(&mut self, op: AB, a: Operand, b: Operand, at: TyId, bt: TyId, span: Sp) -> Rvalue {
        let x = self.op_place(a, at, span);
        let y = self.op_place(b, bt, span);
        let Some(tr) = self.s.pord_trait else { return Rvalue::Use(self.c_bool(false)) };
        let item = match op {
            AB::Lt => 1,
            AB::Le => 2,
            AB::Gt => 3,
            _ => 4,
        };
        let decl = self.s.traits[tr as usize].items[item].decl;
        let c = self.s.callee(decl, alloc::vec![at, bt]);
        let (ra, rb) = (self.ty(TyKind::Ref(Mutbl::Not, at)), self.ty(TyKind::Ref(Mutbl::Not, bt)));
        let pa = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, x), ra, span);
        let pb = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, y), rb, span);
        let r = self.temp(self.s.p.bool_, span);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(pa)), Operand::Move(Place::local(pb))], Place::local(r), false, span);
        Rvalue::Use(Operand::Move(Place::local(r)))
    }

    #[inline(never)]
    fn method_call(&mut self, dest: Place, e: ExprId, mc: ast::MethodCallId) {
        let mc = self.ast[mc];
        let span = self.sp(e);
        let args: &'a [ExprId] = { let a: &'a Ast = self.ast; a.list(mc.args) };
        let p = self.s.p;
        match self.t.res(e) {
            Res::Method(f) if self.s.is_copy_clone(f, self.t.margs(e)) => {
                // `x.clone()` of a Copy type: a copy
                let r = self.operand(mc.recv);
                let rt = self.adjusted_ty(mc.recv, self.ety(mc.recv));
                let o = self.deref_op(r, rt, span);
                self.assign(dest, Rvalue::Use(o), span);
            }
            Res::Method(f) => {
                let mut es = alloc::vec![mc.recv];
                es.extend_from_slice(args);
                let ops = self.call_operands(&es);
                let div = self.s.tcx.func(f).diverges;
                let targs = self.t.margs(e).to_vec();
                self.ascribe_call(e, mc.args_generic, f, &targs, span);
                let c = self.s.callee(f, targs);
                // rustc's caller location of a method call is its name
                let cs = if matches!(c, Callee::Fn(x) | Callee::Generic(x, _) | Callee::Trait(x, _) if self.s.is_track_caller(x)) { Sp { lo: mc.name_sp.lo, hi: span.hi } } else { span };
                self.call_into(c, ops, dest, div, cs);
            }
            Res::Builtin(b @ (Builtin::WriteStr | Builtin::Pad)) => {
                let r = self.operand(mc.recv);
                let s = self.operand(args[0]);
                self.formatter_write(r, s, b == Builtin::Pad, dest, span);
            }
            Res::Builtin(b) => {
                let rt = self.adjusted_ty(mc.recv, self.ety(mc.recv));
                let r = self.operand(mc.recv);
                let is_str = matches!(self.s.tcx.kind(rt), TyKind::Ref(_, i) if *self.s.tcx.kind(*i) == TyKind::Str);
                let sl = if is_str {
                    let l = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, r, p.bytes_ref), p.bytes_ref, span);
                    Operand::Move(Place::local(l))
                } else {
                    r
                };
                if b == Builtin::AsBytes {
                    self.assign(dest, Rvalue::Use(sl), span);
                    return;
                }
                let sty = if is_str { p.bytes_ref } else { rt };
                let sl = Place::local(self.to_temp(sl, sty, span));
                let lp = proj(&sl, Proj::Deref);
                match b {
                    Builtin::Len => self.assign(dest, Rvalue::Len(lp), span),
                    _ => {
                        let l = self.rv_temp(Rvalue::Len(lp), p.usize_, span);
                        self.assign(dest, Rvalue::BinOp(BinOp::Eq, Operand::Move(Place::local(l)), self.c_usize(0)), span);
                    }
                }
            }
            _ => {}
        }
    }

    #[inline(never)]
    fn struct_lit(&mut self, dest: Place, e: ExprId, fields: ast::List<ast::FieldInit>, base: Option<ExprId>) {
        let span = self.sp(e);
        let Res::Ctor(a, v) = self.t.res(e) else { return };
        let ty = self.ety(e);
        let targs = match self.s.tcx.kind(ty) {
            TyKind::Adt(_, x) => x.clone(),
            _ => Vec::new(),
        };
        let nf = self.s.tcx.adt(a).variants[v as usize].fields.len();
        let mut ops: Vec<Option<Operand>> = alloc::vec![None; nf];
        // the field initializers in source order, then placed
        let fis: &'a [ast::FieldInit] = { let a: &'a Ast = self.ast; a.list(fields) };
        let mut es: Vec<ExprId> = fis.iter().map(|f| f.expr).collect();
        es.extend(base);
        let mut vals = self.operands_in_order(&es[..fis.len()].to_vec()).into_iter();
        if base.is_some() && !self.inert(base.unwrap()) {
            // (the base is read after the fields; pin any it could change)
            let pinned: Vec<Operand> = vals.collect::<Vec<_>>().into_iter().zip(es.iter()).map(|(o, &x)| self.pin_operand(o, x)).collect();
            vals = pinned.into_iter();
        }
        for f in fis.iter() {
            let fdefs = &self.s.tcx.adt(a).variants[v as usize].fields;
            let idx = match f.name {
                ast::Member::Named(n) => fdefs.iter().position(|x| x.name == Some(n)),
                ast::Member::Index(n) => Some(n as usize),
            };
            let o = vals.next();
            if let (Some(i), Some(o)) = (idx, o) {
                ops[i] = Some(o);
            }
        }
        if let Some(b) = base {
            let bp = self.place_adj(b);
            for (i, o) in ops.iter_mut().enumerate() {
                if o.is_none() {
                    let ft = self.s.tcx.field_ty(a, &targs, v, i as u32);
                    *o = Some(self.use_place(proj(&bp, Proj::Field(i as u32)), ft));
                }
            }
        }
        // G176: a union, as a whole in a temporary (an empty aggregate:
        // initialized for borrowck, no bytes written), then its one field
        if self.s.tcx.adt(a).kind == crate::ty::AdtKind::Union {
            let t = Place::local(self.rv_temp(Rvalue::Aggregate(AggKind::Adt(a, v, targs), Vec::new()), ty, span));
            if let Some((i, o)) = ops.into_iter().enumerate().find_map(|(i, o)| o.map(|o| (i, o))) {
                self.assign(proj(&t, Proj::Field(i as u32)), Rvalue::Use(o), span);
            }
            self.assign(dest, Rvalue::Use(Operand::Move(t)), span);
            return;
        }
        let ops = ops.into_iter().map(|o| o.unwrap_or(Operand::Const(Const { ty: self.s.p.unit, kind: ConstKind::Zst }))).collect();
        self.assign(dest, Rvalue::Aggregate(AggKind::Adt(a, v, targs), ops), span);
    }

    #[inline(never)]
    fn try_expr(&mut self, dest: Place, e: ExprId, x: ExprId) {
        let span = self.sp(e);
        let xt = self.ety(x);
        let xp = self.place_adj(x);
        let TyKind::Adt(a, args) = self.s.tcx.kind(xt).clone() else { return };
        let is_opt = Some(a) == self.s.tcx.lang.option;
        let isz = self.s.p.isize_;
        let d = self.rv_temp(Rvalue::Discriminant(xp.clone()), isz, span);
        let ok = self.new_block();
        let bail = self.new_block();
        // Option: None = 0, Some = 1; Result: Ok = 0, Err = 1
        let (ok_v, bail_v) = if is_opt { (1u32, 0u32) } else { (0u32, 1u32) };
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets: alloc::vec![(ok_v as u64, ok)], otherwise: bail }, span);
        self.cur = bail;
        let ret_ty = self.local_ty(RETURN_PLACE);
        let TyKind::Adt(ra, rargs) = self.s.tcx.kind(ret_ty).clone() else { return };
        let rv = if is_opt {
            Rvalue::Aggregate(AggKind::Adt(ra, 0, rargs), Vec::new())
        } else {
            let et = args[1];
            let ep = proj(&proj(&xp, Proj::Downcast(bail_v)), Proj::Field(0));
            let mut eo = self.use_place(ep, et);
            // another error type: `From::from(e)`
            if let (Some(tr), true) = (self.s.from_trait, rargs[1] != et) {
                let decl = self.s.traits[tr as usize].items[0].decl;
                let c = self.s.callee(decl, alloc::vec![rargs[1], et]);
                let l = self.temp(rargs[1], span);
                self.call_into(c, alloc::vec![eo], Place::local(l), false, span);
                eo = Operand::Move(Place::local(l));
            }
            Rvalue::Aggregate(AggKind::Adt(ra, 1, rargs), alloc::vec![eo])
        };
        self.assign(Place::local(RETURN_PLACE), rv, span);
        self.dead_above(0, span);
        self.term(TermKind::Return, span);
        self.cur = ok;
        let vp = proj(&proj(&xp, Proj::Downcast(ok_v)), Proj::Field(0));
        let vo = self.use_place(vp, args[0]);
        self.assign(dest, Rvalue::Use(vo), span);
    }

    // ------------------------------------------------------------ blocks and statements

    /// Returns the tail's temporaries that outlive the block (2021).
    pub fn block_into(&mut self, dest: Place, b: BlockId) -> Vec<Local> {
        let blk = self.ast[b];
        let end = Sp { lo: blk.sp.hi.saturating_sub(1), hi: blk.sp.hi };
        self.push_scope();
        for &s in { let a: &'a Ast = self.ast; a.list(blk.stmts) }.iter() {
            self.stmt_lower(s);
        }
        let tail0 = self.scope_locals.len();
        match blk.tail {
            Some(x) => self.expr_into(dest, x),
            None => self.assign(dest, Rvalue::Use(self.c_unit()), end),
        }
        // Edition 2021: the tail's temporaries live on after the block's
        // locals, to the end of the enclosing statement (2024: they are
        // dropped first, with the block's scope).
        let moved: Vec<Local> = if self.s.opts.edition == crate::syntax::Edition::E2021 && self.scope_depth() >= 2 {
            self.scope_locals.drain(tail0..).collect()
        } else {
            Vec::new()
        };
        self.pop_scope(end);
        self.scope_locals.extend(moved.iter().copied());
        moved
    }

    /// A block whose value is `()` and unused (loop bodies).
    fn block_discard(&mut self, b: BlockId) {
        let span = self.ast[b].sp;
        self.push_scope();
        let unit = self.s.p.unit;
        let t = self.temp(unit, span);
        self.block_into(Place::local(t), b);
        self.pop_scope(span);
    }

    fn stmt_lower(&mut self, s: ast::StmtId) {
        let st = self.ast[s];
        let span = st.sp;
        match st.kind {
            StmtKind::Let(pat, ann, init, els) => self.let_stmt(pat, ann, init, els, span),
            StmtKind::Expr(x) | StmtKind::Semi(x) => {
                self.push_scope();
                let ty = self.ety(x);
                let never = ty == self.s.p.never;
                let t = self.temp(if never { self.s.p.unit } else { ty }, span);
                self.expr_into(Place::local(t), x);
                self.initialized(t);
                self.pop_scope(span);
            }
            StmtKind::Item(_) | StmtKind::Empty | StmtKind::Err => {}
        }
    }

    fn let_stmt(&mut self, pat: ast::PatId, ann: Option<ast::TyId>, init: Option<ExprId>, els: Option<BlockId>, span: Sp) {
        let pk = self.ast[pat].kind;
        // The initializer's temporaries are dropped at the end of the
        // statement, but for those its extending borrows hold (they live
        // in the block's scope, as the bindings do).
        let (ext0, depth0) = (self.ext.len(), self.ext_depth);
        if let Some(i) = init {
            self.ext_depth = self.scope_depth().saturating_sub(1);
            self.mark_extending(i);
        }
        self.let_inner(pat, pk, ann, init, els, span);
        self.ext.truncate(ext0);
        self.ext_depth = depth0;
    }

    fn let_inner(&mut self, pat: ast::PatId, pk: PatKind, ann: Option<ast::TyId>, init: Option<ExprId>, els: Option<BlockId>, span: Sp) {
        // the simple case: `let x = e;` / `let mut x: T;`
        if let PatKind::Ident { by_ref: false, sub: None, .. } = pk {
            if let crate::sema::typeck::PRes::Binding(v) = self.t.pat_res[pat.index()] {
                if els.is_none() {
                    let l = self.var(v, span);
                    if let Some(i) = init {
                        self.push_scope();
                        self.expr_into(Place::local(l), i);
                        self.pop_scope(span);
                        // `let r: &'static T = ..`: the lifetimes it names, for borrowck
                        if let Some(t) = ann {
                            let lt = self.body.locals[l.0 as usize].ty;
                            if let Some(slots) = self.s.ascribe_slots(self.ast, t, lt, self.body.func, self.file) {
                                self.stmt(StmtKind_::Ascribe(l, slots), span);
                            }
                        }
                    }
                    return;
                }
            }
        }
        let Some(init) = init else {
            // `let (a, b);`: the bindings get storage, nothing else
            self.declare_bindings(pat, span);
            return;
        };
        // the bindings in the block's scope; the initializer's value (and
        // what the pattern leaves of it) is a temporary of the statement
        let outer = self.bind_scope;
        let bd = Some(self.scope_depth().saturating_sub(1));
        self.push_scope();
        let ty = self.adjusted_ty(init, self.ety(init));
        let place = if crate::sema::typeck::is_place(self.ast, init) {
            let p = self.place_adj(init);
            // `let _ = PLACE;` binds nothing but mentions the place (rustc's
            // PlaceMention): a use, which keeps its borrows alive
            let mut q = pat;
            while let PatKind::Paren(x) = self.ast[q].kind {
                q = x;
            }
            if matches!(self.ast[q].kind, PatKind::Wild) {
                self.stmt(StmtKind_::FakeRead(p.clone()), span);
            }
            p
        } else {
            // a pattern with `ref` bindings extends the initializer's value
            // to the block (rustc's extending patterns)
            let l = if self.has_ref_binding(pat) { self.temp_in(ty, bd.unwrap_or(0), span) } else { self.temp(ty, span) };
            self.expr_into(Place::local(l), init);
            self.initialized(l);
            Place::local(l)
        };
        self.ascribe_pat(pat, &place, span);
        // `let PAT: T = ..;` with no local taking T: the lifetimes T names,
        // on the place (the place's type a subtype of T)
        if let Some(t) = ann {
            let pt = self.t.pat_ty[pat.index()];
            if self.place_ty(&place) == pt {
                if let Some(slots) = self.s.ascribe_slots(self.ast, t, pt, self.body.func, self.file) {
                    self.stmt(StmtKind_::AscribePlace(place.clone(), slots), span);
                }
            }
        }
        match els {
            None => {
                self.bind_scope = bd;
                self.irrefutable(pat, place, span);
                self.bind_scope = outer;
                self.pop_scope(span);
            }
            Some(eb) => {
                let else_bb = self.new_block();
                let binds = self.refutable_binds(pat, place, else_bb, span);
                let cont = self.cur;
                self.cur = else_bb;
                let unit = self.s.p.unit;
                self.push_scope();
                let t = self.temp(unit, span);
                self.block_into(Place::local(t), eb);
                self.pop_scope(span);
                self.term(TermKind::Unreachable, span);
                self.cur = cont;
                // the bindings are in scope after the `else` block
                self.bind_scope = bd;
                self.scope_binds(&binds);
                self.bind_scope = outer;
                self.pop_scope(span);
            }
        }
    }

    /// Whether `pat` binds something by `ref`.
    fn has_ref_binding(&self, pat: ast::PatId) -> bool {
        let mut stack = alloc::vec![pat];
        while let Some(p) = stack.pop() {
            match self.ast[p].kind {
                PatKind::Ident { by_ref: true, .. } => return true,
                PatKind::Ident { sub: Some(x), .. } | PatKind::Paren(x) | PatKind::Ref(_, x) => stack.push(x),
                PatKind::Tuple(l) | PatKind::TupleStruct(_, l) | PatKind::Or(l) | PatKind::Slice(l) => stack.extend_from_slice(self.ast.list(l)),
                PatKind::Struct(_, fs, _) => {
                    for f in self.ast.list(fs) {
                        stack.push(f.pat);
                    }
                }
                _ => {}
            }
        }
        false
    }

    fn declare_bindings(&mut self, pat: ast::PatId, span: Sp) {
        let mut stack = alloc::vec![pat];
        while let Some(p) = stack.pop() {
            if let crate::sema::typeck::PRes::Binding(v) = self.t.pat_res[p.index()] {
                self.var(v, span);
            }
            match self.ast[p].kind {
                PatKind::Tuple(l) | PatKind::TupleStruct(_, l) | PatKind::Or(l) => stack.extend_from_slice(self.ast.list(l)),
                PatKind::Paren(x) | PatKind::Ref(_, x) => stack.push(x),
                PatKind::Ident { sub: Some(x), .. } => stack.push(x),
                _ => {}
            }
        }
    }

    /// An `if`/`while` condition: falls through when true, jumps to
    /// `else_bb` when false. `let` bindings stay in the current scope.
    /// Bool `c` in a terminating scope (a condition, a lazy boolean's
    /// operand): its temporaries that need a drop are dropped at its end
    /// (the others just stay in the scope).
    fn terminating_bool(&mut self, c: ExprId, span: Sp) -> Operand {
        self.push_scope();
        let start = *self.scope_marks.last().unwrap_or(&0) as usize;
        let o = self.operand(c);
        let drops = self.scope_locals[start..].iter().any(|&l| self.s.tcx.needs_drop(self.body.locals[l.0 as usize].ty) != Some(false));
        if drops {
            let b = self.s.p.bool_;
            let l = self.new_local(b, LocalKind::Temp, true, None, span);
            self.assign(Place::local(l), Rvalue::Use(o), span);
            self.pop_scope(span);
            Operand::Move(Place::local(l))
        } else {
            self.scope_marks.pop();
            o
        }
    }

    pub fn cond(&mut self, c: ExprId, else_bb: Bb) {
        let span = self.sp(c);
        match self.ast[c].kind {
            ExprKind::Let(pat, scrut) => {
                let ty = self.ety(scrut);
                let place = if crate::sema::typeck::is_place(self.ast, scrut) {
                    self.place_adj(scrut)
                } else {
                    let l = self.temp(ty, span);
                    self.expr_into(Place::local(l), scrut);
                    self.initialized(l);
                    Place::local(l)
                };
                self.refutable(pat, place, else_bb, span);
            }
            ExprKind::Binary(AB::And, a, b) if self.has_let(c) => {
                self.cond(a, else_bb);
                self.cond(b, else_bb);
            }
            ExprKind::Paren(x) if self.has_let(x) => self.cond(x, else_bb),
            _ => {
                let o = self.terminating_bool(c, span);
                let then = self.new_block();
                self.term(TermKind::SwitchInt { discr: o, targets: alloc::vec![(0, else_bb)], otherwise: then }, span);
                self.cur = then;
            }
        }
    }

    /// Ends each branch `(end block, ext_made range)` with a goto `join`;
    /// first, StorageLive for the extended temporaries the other branches
    /// made, so each is live on every path to its scope's end.
    pub fn ext_made_len(&self) -> usize {
        self.ext_made.len()
    }

    pub fn join_branches(&mut self, ends: &[(Bb, usize, usize)], join: Bb, span: Sp) {
        let (lo, hi) = (ends.first().map_or(0, |e| e.1), ends.last().map_or(0, |e| e.2));
        for &(bb, a, b) in ends {
            self.cur = bb;
            for i in (lo..a).chain(b..hi) {
                let l = self.ext_made[i];
                self.stmt(StmtKind_::StorageLive(l), span);
            }
            self.goto(join, span);
        }
    }

    /// A let condition's failure edges (to `fail`, when it isn't `to`
    /// itself) leave the condition's scope, pushed at `depth`, dropping its
    /// temporaries on the way to `to`. Its bindings are not live there.
    /// (A let chain's earlier bindings, live when a later `let` fails, are
    /// not dropped: a leak; M5 has no let-chain programs.)
    fn leave_on(&mut self, fail: Bb, to: Bb, depth: usize, span: Sp) {
        if fail == to {
            return;
        }
        let back = self.cur;
        self.cur = fail;
        if let Some(&start) = self.scope_marks.get(depth) {
            for i in (start as usize..self.scope_locals.len()).rev() {
                let l = self.scope_locals[i];
                if self.body.locals[l.0 as usize].kind == LocalKind::User {
                    continue;
                }
                self.drop_place(Place::local(l), span);
                self.stmt(StmtKind_::StorageDead(l), span);
            }
        }
        self.goto(to, span);
        self.cur = back;
    }

    fn has_let(&self, c: ExprId) -> bool {
        match self.ast[c].kind {
            ExprKind::Let(..) => true,
            ExprKind::Binary(AB::And, a, b) => self.has_let(a) || self.has_let(b),
            ExprKind::Paren(x) => self.has_let(x),
            _ => false,
        }
    }

    #[inline(never)]
    fn for_range(&mut self, dest: Place, e: ExprId, pat: ast::PatId, iter: ExprId, body: BlockId) {
        let span = self.sp(e);
        let ExprKind::Range(Some(lo), Some(hi), limits) = self.ast[iter].kind else { return };
        let ty = self.adjusted_ty(lo, self.ety(lo));
        let p = self.s.p;
        self.push_scope();
        let lo_op = self.operand(lo);
        let i = self.temp(ty, span);
        self.assign(Place::local(i), Rvalue::Use(lo_op), span);
        let hi_op = self.operand(hi);
        let end = self.temp(ty, span);
        self.assign(Place::local(end), Rvalue::Use(hi_op), span);
        let head = self.new_block();
        let exit = self.new_block();
        let step = self.new_block();
        let closed = limits == RangeLimits::Closed;
        let is_char = *self.s.tcx.kind(ty) == TyKind::Char;
        if closed {
            // empty if start > end
            let c = self.rv_temp(Rvalue::BinOp(BinOp::Le, Operand::Copy(Place::local(i)), Operand::Copy(Place::local(end))), p.bool_, span);
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, exit)], otherwise: head }, span);
        } else {
            self.goto(head, span);
        }
        self.cur = head;
        if !closed {
            let c = self.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(i)), Operand::Copy(Place::local(end))), p.bool_, span);
            let go = self.new_block();
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, exit)], otherwise: go }, span);
            self.cur = go;
        }
        let depth = self.scope_depth();
        self.push_scope();
        let cur_i = self.temp(ty, span);
        self.assign(Place::local(cur_i), Rvalue::Use(Operand::Copy(Place::local(i))), span);
        if !closed {
            // i < end, so i + 1 can't overflow
            let rv = self.step(i, ty, is_char, span);
            self.assign(Place::local(i), rv, span);
        }
        self.irrefutable(pat, Place::local(cur_i), span);
        self.loops.push(LoopFrame { expr: e, brk: exit, cont: Some(step), dest: dest.clone(), depth });
        self.block_discard(body);
        self.loops.pop();
        self.pop_scope(span);
        self.goto(step, span);
        self.cur = step;
        if closed {
            let c = self.rv_temp(Rvalue::BinOp(BinOp::Eq, Operand::Copy(Place::local(i)), Operand::Copy(Place::local(end))), p.bool_, span);
            let inc = self.new_block();
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, inc)], otherwise: exit }, span);
            self.cur = inc;
            let rv = self.step(i, ty, is_char, span);
            self.assign(Place::local(i), rv, span);
        }
        self.goto(head, span);
        self.cur = exit;
        self.pop_scope(span);
        self.assign(dest, Rvalue::Use(self.c_unit()), span);
    }

    /// `a..b` as a value (3.2.3): `Range { start: a, end: b }`.
    #[inline(never)]
    fn range_value(&mut self, dest: Place, a: ExprId, b: ExprId, ty: TyId, span: Sp) {
        let TyKind::Adt(r, args) = self.s.tcx.kind(ty).clone() else { return };
        let mut ops = self.operands_in_order(&[a, b]);
        // `a..=b`: `RangeInclusive::new(a, b)`
        if Some(r.0) != self.s.iter_lang[4] {
            let new = self.s.sy.intern(b"new");
            if let Some(crate::sema::Def::Fn(f)) = self.s.methods.iter().find(|m| m.adt == r && m.name == new).map(|m| m.def) {
                let callee = self.s.callee(f, args);
                self.call_into(callee, ops, dest, false, span);
            }
            return;
        }
        let s0 = self.s.sy.intern(b"start");
        if self.s.tcx.adt(r).variants[0].fields.first().is_some_and(|f| f.name != Some(s0)) {
            ops.swap(0, 1);
        }
        self.assign(dest, Rvalue::Aggregate(AggKind::Adt(r, 0, args), ops), span);
    }

    /// `for pat in iter { body }` (contract 3.2.2): rustc's `match
    /// IntoIterator::into_iter(iter) { mut it => loop { match
    /// Iterator::next(&mut it) { Some(pat) => body, None => break } } }`.
    #[inline(never)]
    fn for_iter(&mut self, dest: Place, e: ExprId, pat: ast::PatId, iter: ExprId, body: BlockId) {
        let span = self.sp(e);
        let [_, Some(next), _, Some(into), _] = self.s.iter_lang else { return };
        let k = e.index() as u32;
        let (a1, a2) = (self.t.margs_at(k).to_vec(), self.t.margs_at(k | crate::sema::typeck::NEXT_KEY).to_vec());
        let (into, next) = (FnId(into), FnId(next));
        self.push_scope();
        let op = self.operand(iter);
        let it_ty = self.s.sig_of(into, &a1).1;
        let it = self.temp(it_ty, span);
        let c = self.s.callee(into, a1);
        self.call_into(c, alloc::vec![op], Place::local(it), false, span);
        let head = self.new_block();
        let exit = self.new_block();
        self.goto(head, span);
        self.cur = head;
        let depth = self.scope_depth();
        self.push_scope();
        let rt = self.ty(TyKind::Ref(Mutbl::Mut, it_ty));
        let r = self.rv_temp(Rvalue::Ref(BorrowKind::Mut, Place::local(it)), rt, span);
        let ot = self.s.sig_of(next, &a2).1;
        let nx = self.temp(ot, span);
        let c = self.s.callee(next, a2);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(r))], Place::local(nx), false, span);
        let d = self.rv_temp(Rvalue::Discriminant(Place::local(nx)), self.s.p.isize_, span);
        let (go, fail) = (self.new_block(), self.new_block());
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets: alloc::vec![(0, fail)], otherwise: go }, span);
        self.cur = go;
        self.irrefutable(pat, proj(&proj(&Place::local(nx), Proj::Downcast(1)), Proj::Field(0)), span);
        self.loops.push(LoopFrame { expr: e, brk: exit, cont: Some(head), dest: dest.clone(), depth });
        self.block_discard(body);
        self.loops.pop();
        self.leave_on(fail, exit, depth, span);
        self.pop_scope(span);
        self.goto(head, span);
        self.cur = exit;
        self.pop_scope(span);
        self.assign(dest, Rvalue::Use(self.c_unit()), span);
    }

    /// `i + 1` without a check (the loop guarantees no overflow).
    fn step(&mut self, i: Local, ty: TyId, is_char: bool, span: Sp) -> Rvalue {
        if is_char {
            // char: through u32, skipping the surrogates
            let p = self.s.p;
            let u = self.rv_temp(Rvalue::Cast(CastKind::IntToInt, Operand::Copy(Place::local(i)), p.u32_), p.u32_, span);
            let n = self.rv_temp(Rvalue::BinOp(BinOp::Add, Operand::Copy(Place::local(u)), self.c_int(p.u32_, 1)), p.u32_, span);
            let is_sur = self.rv_temp(Rvalue::BinOp(BinOp::Eq, Operand::Copy(Place::local(n)), self.c_int(p.u32_, 0xd800)), p.bool_, span);
            let fix = self.new_block();
            let done = self.new_block();
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(is_sur)), targets: alloc::vec![(0, done)], otherwise: fix }, span);
            self.cur = fix;
            self.assign(Place::local(n), Rvalue::Use(self.c_int(p.u32_, 0xe000)), span);
            self.goto(done, span);
            self.cur = done;
            return Rvalue::Cast(CastKind::IntToInt, Operand::Copy(Place::local(n)), ty);
        }
        Rvalue::BinOp(BinOp::Add, Operand::Copy(Place::local(i)), self.c_int(ty, 1))
    }

    /// The `rs.str_eq` helper's FnId.
    pub fn str_eq_fn(&mut self) -> FnId {
        fmt::str_eq_fn(self.s)
    }
}

pub fn float_const(ty: TyId, ft: FloatTy, f: f64) -> Operand {
    let bits = match ft {
        FloatTy::F32 => (f as f32).to_bits() as u64,
        FloatTy::F64 => f.to_bits(),
    };
    Operand::Const(Const { ty, kind: ConstKind::Float(bits) })
}

/// Calls `f` on each successor of `t`, in order.
pub fn for_succs(t: &TermKind, mut f: impl FnMut(Bb)) {
    match t {
        TermKind::Goto(b) => f(*b),
        TermKind::FalseEdge { real, imaginary } => {
            f(*real);
            f(*imaginary);
        }
        TermKind::SwitchInt { targets, otherwise, .. } => {
            for &(_, b) in targets.iter() {
                f(b);
            }
            f(*otherwise);
        }
        TermKind::Return | TermKind::Unreachable => {}
        TermKind::Call { target, .. } => {
            if let Some(b) = target {
                f(*b);
            }
        }
        TermKind::Assert { target, .. } | TermKind::Drop { target, .. } => f(*target),
    }
}

pub fn succs(t: &TermKind) -> Vec<Bb> {
    match t {
        TermKind::Goto(b) => alloc::vec![*b],
        TermKind::FalseEdge { real, imaginary } => alloc::vec![*real, *imaginary],
        TermKind::SwitchInt { targets, otherwise, .. } => {
            let mut v: Vec<Bb> = targets.iter().map(|&(_, b)| b).collect();
            v.push(*otherwise);
            v
        }
        TermKind::Return | TermKind::Unreachable => Vec::new(),
        TermKind::Call { target, .. } => target.iter().copied().collect(),
        TermKind::Assert { target, .. } | TermKind::Drop { target, .. } => alloc::vec![*target],
    }
}

fn remap(t: &mut TermKind, map: &[u32]) {
    let m = |b: &mut Bb| b.0 = map[b.0 as usize];
    match t {
        TermKind::Goto(b) => m(b),
        TermKind::FalseEdge { real, imaginary } => {
            m(real);
            m(imaginary);
        }
        TermKind::SwitchInt { targets, otherwise, .. } => {
            for (_, b) in targets.iter_mut() {
                m(b);
            }
            m(otherwise);
        }
        TermKind::Return | TermKind::Unreachable => {}
        TermKind::Call { target, .. } => {
            if let Some(b) = target {
                m(b);
            }
        }
        TermKind::Assert { target, .. } | TermKind::Drop { target, .. } => m(target),
    }
}

fn kind_name(k: &ExprKind) -> &'static str {
    match k {
        ExprKind::Closure(_) => "a closure",
        ExprKind::Range(..) => "a range",
        ExprKind::Let(..) => "`let`",
        _ => "unsupported",
    }
}

pub use crate::ir::StmtKind as StmtKind_;
