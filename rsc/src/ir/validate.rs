//! The IR validator (plan 3.2): structural and type checks of one body,
//! run after building in debug builds. It checks that
//! - locals 0..=arg_count match the function's signature;
//! - no type holds an inference variable;
//! - every block and local index is in range, and the projections of each
//!   place fit its type;
//! - assignments, calls, switches and asserts are well typed where the
//!   type is cheap to know;
//! - every local is StorageLive on every path to each use (a must
//!   analysis), apart from the return place and the arguments.

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::sema::cat;
use crate::ty::{AdtKind, Mutbl, Tcx, TyKind};

struct V<'a> {
    tcx: &'a Tcx,
    b: &'a Body,
    err: Option<String>,
    at: (usize, usize),
}

fn has_var(tcx: &Tcx, t: TyId) -> bool {
    if t.0 & (1 << 31) != 0 {
        return true;
    }
    if t.0 as usize >= tcx.tys.len() {
        return true;
    }
    match tcx.kind(t) {
        TyKind::Tuple(xs) | TyKind::Adt(_, xs) | TyKind::FnDef(_, xs) => xs.iter().any(|&x| has_var(tcx, x)),
        TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => has_var(tcx, *x),
        TyKind::FnPtr(xs, r) => xs.iter().any(|&x| has_var(tcx, x)) || has_var(tcx, *r),
        _ => false,
    }
}

/// Whether `t` is `g` with `Param(n)` replaced by `args[n]` (no interning).
fn substs_to(tcx: &Tcx, t: TyId, g: TyId, args: &[TyId]) -> bool {
    if let TyKind::Param(n) = tcx.kind(g) {
        return args.get(*n as usize) == Some(&t);
    }
    if t == g {
        return true;
    }
    let all = |a: &[TyId], b: &[TyId]| a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| substs_to(tcx, x, y, args));
    match (tcx.kind(t), tcx.kind(g)) {
        (TyKind::Tuple(a), TyKind::Tuple(b)) => all(a, b),
        (TyKind::Ref(m, x), TyKind::Ref(n, y)) | (TyKind::RawPtr(m, x), TyKind::RawPtr(n, y)) => m == n && substs_to(tcx, *x, *y, args),
        // a const parameter's length (plan 3.9): its carrier's, or a generic
        // caller's own parameter
        (TyKind::Array(x, n), TyKind::Array(y, k)) => {
            let len = match k.checked_sub(crate::ty::LENP).and_then(|i| args.get(i as usize)).map(|&c| tcx.kind(c)) {
                Some(&TyKind::Array(_, m)) => m,
                Some(&TyKind::Param(j)) => crate::ty::LENP + j,
                _ => *k,
            };
            *n == len && substs_to(tcx, *x, *y, args)
        }
        (TyKind::Slice(x), TyKind::Slice(y)) => substs_to(tcx, *x, *y, args),
        (TyKind::Adt(a, x), TyKind::Adt(b, y)) => a == b && all(x, y),
        (TyKind::FnDef(a, x), TyKind::FnDef(b, y)) => a == b && all(x, y),
        (TyKind::FnPtr(x, r), TyKind::FnPtr(y, q)) => all(x, y) && substs_to(tcx, *r, *q, args),
        _ => false,
    }
}

pub fn validate(tcx: &Tcx, b: &Body) -> Result<(), String> {
    let mut v = V { tcx, b, err: None, at: (0, 0) };
    v.check();
    match v.err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

impl<'a> V<'a> {
    fn fail(&mut self, msg: &str) {
        if self.err.is_none() {
            let (bb, st) = self.at;
            self.err = Some(cat(&["bb", &crate::sema::num(bb as u64), "[", &crate::sema::num(st as u64), "]: ", msg]));
        }
    }

    fn check(&mut self) {
        let b = self.b;
        let tcx = self.tcx;
        let f = tcx.func(b.func);
        if b.locals.is_empty() || b.locals[0].ty != f.ret {
            self.fail("the return place's type is not the function's");
            return;
        }
        if b.arg_count as usize != f.params.len() || b.locals.len() <= b.arg_count as usize {
            self.fail("arg_count is not the function's parameter count");
            return;
        }
        for i in 0..b.arg_count as usize {
            if b.locals[i + 1].ty != f.params[i] {
                self.fail("an argument's type is not the parameter's");
            }
        }
        // box_frees: one entry per T, each a direct call of a one-parameter fn.
        for (k, (t, c)) in b.box_frees.iter().enumerate() {
            let g = match c {
                Callee::Fn(g) | Callee::Generic(g, _) => tcx.fns.get(g.0 as usize),
                _ => None,
            };
            if g.is_none_or(|g| g.params.len() != 1) || b.box_frees[..k].iter().any(|(u, _)| u == t) {
                self.fail("a box_frees entry is not one direct call of a fn(*mut T) per T");
            }
        }
        for d in b.locals.iter() {
            if has_var(tcx, d.ty) {
                self.fail("a local's type holds an inference variable");
                return;
            }
        }
        if b.blocks.is_empty() {
            self.fail("no blocks");
            return;
        }
        for (i, blk) in b.blocks.iter().enumerate() {
            for (j, st) in blk.stmts.iter().enumerate() {
                self.at = (i, j);
                self.stmt(&st.kind);
            }
            self.at = (i, blk.stmts.len());
            self.term(&blk.term.kind);
            // An AscribeCall applies to its block's call: one at most.
            let n = blk.stmts.iter().filter(|s| matches!(s.kind, StmtKind::AscribeCall { .. })).count();
            if n > 1 || n == 1 && !matches!(blk.term.kind, TermKind::Call { .. }) {
                self.fail("AscribeCall not in a block ending in its call, or two of them");
            }
        }
        if self.err.is_none() {
            self.storage();
        }
    }

    fn bb(&mut self, x: Bb) {
        if x.0 as usize >= self.b.blocks.len() {
            self.fail("a jump to a block that does not exist");
        }
    }

    /// A move out of a Box's contents (through its `Proj::Deref`) needs that
    /// Box's `box_frees` entry (sema provides one per T). Not checked in an
    /// instance: mono clears its entries (the generic body had them).
    fn box_moved(&mut self, p: &Place) {
        let Some(bx) = self.tcx.lang.boxed else { return };
        if self.tcx.fns.get(self.b.func.0 as usize).is_some_and(|f| f.instance_of.is_some()) {
            return;
        }
        for k in 0..p.proj.len() {
            if p.proj[k] != Proj::Deref {
                continue;
            }
            let q = Place { local: p.local, proj: p.proj[..k].to_vec() };
            if let Some(t) = self.place_ty(&q) {
                if let TyKind::Adt(a, args) = self.tcx.kind(t) {
                    if *a == bx && !self.b.box_frees.iter().any(|(u, _)| Some(u) == args.first()) {
                        self.fail("a move out of a Box's contents with no box_frees entry");
                    }
                }
            }
        }
    }

    /// The type of a place, checking each projection.
    fn place_ty(&mut self, p: &Place) -> Option<TyId> {
        let b = self.b;
        let tcx = self.tcx;
        if p.local.0 as usize >= b.locals.len() {
            self.fail("a local that does not exist");
            return None;
        }
        let mut t = b.locals[p.local.0 as usize].ty;
        let mut var: Option<u32> = None;
        for x in p.proj.iter() {
            let k = tcx.kind(t).clone();
            match (*x, k) {
                (Proj::Deref, TyKind::Ref(_, i)) | (Proj::Deref, TyKind::RawPtr(_, i)) => t = i,
                // a Box's contents (Lang::boxed)
                (Proj::Deref, TyKind::Adt(a, args)) if Some(a) == tcx.lang.boxed && args.len() == 1 => t = args[0],
                (Proj::Field(n), TyKind::Tuple(ts)) if var.is_none() => match ts.get(n as usize) {
                    Some(&x) => t = x,
                    None => {
                        self.fail("a tuple field out of range");
                        return None;
                    }
                },
                (Proj::Field(n), TyKind::Adt(a, args)) => {
                    let ad = tcx.adt(a);
                    if ad.kind == AdtKind::Enum && var.is_none() {
                        self.fail("a field of an enum without a downcast");
                        return None;
                    }
                    let vd = &ad.variants[var.unwrap_or(0) as usize];
                    match vd.fields.get(n as usize) {
                        Some(fd) => {
                            t = match tcx.kind(fd.ty) {
                                TyKind::Param(k) => args[*k as usize],
                                // a field type with a Param inside (`*mut T`):
                                // its substitution may not be interned; trust it
                                _ if !args.is_empty() && crate::sema::mono::has_param(tcx, fd.ty) => return None,
                                _ => fd.ty,
                            };
                            if matches!(tcx.kind(fd.ty), TyKind::Adt(..) | TyKind::Tuple(_)) && !args.is_empty() {
                                // nested generic field types: trust them
                            }
                        }
                        None => {
                            self.fail("a struct field out of range");
                            return None;
                        }
                    }
                }
                // a closure's environment field (an upvar): its type
                // substituted (one with a Param inside, at arguments:
                // trusted, as an ADT field's)
                (Proj::Field(n), TyKind::Closure(c, args)) if var.is_none() => match tcx.closures.get(c.0 as usize).and_then(|cd| cd.upvars.get(n as usize)) {
                    Some(u) => {
                        t = match tcx.kind(u.ty) {
                            TyKind::Param(k) => args[*k as usize],
                            _ if !args.is_empty() && crate::sema::mono::has_param(tcx, u.ty) => return None,
                            _ => u.ty,
                        }
                    }
                    None => {
                        self.fail("a closure field out of range");
                        return None;
                    }
                },
                (Proj::Index(l), TyKind::Array(e, _)) | (Proj::Index(l), TyKind::Slice(e)) => {
                    if l.0 as usize >= b.locals.len() || !matches!(tcx.kind(b.locals[l.0 as usize].ty), TyKind::Int(crate::ty::IntTy::Usize)) {
                        self.fail("an index local that is not a usize");
                        return None;
                    }
                    t = e;
                }
                (Proj::Subslice { from, to, from_end }, TyKind::Array(e, n)) => {
                    if from_end || from > to || to > n as u32 {
                        self.fail("an array Subslice out of range (or from_end)");
                        return None;
                    }
                    t = self.find(TyKind::Array(e, (to - from) as _))?;
                }
                (Proj::Subslice { from_end, .. }, TyKind::Slice(_)) => {
                    if !from_end {
                        self.fail("a slice Subslice without from_end");
                        return None;
                    }
                }
                (Proj::ConstIndex { offset, min_length, from_end }, TyKind::Array(e, _)) | (Proj::ConstIndex { offset, min_length, from_end }, TyKind::Slice(e)) => {
                    let len = match tcx.kind(t) {
                        TyKind::Array(_, n) => Some(*n as u64),
                        _ => None,
                    };
                    if len.is_some_and(|n| n != min_length as u64) {
                        self.fail("a ConstIndex into an array whose min_length is not its length");
                        return None;
                    }
                    let ok = if from_end { offset >= 1 && offset <= min_length } else { offset < min_length };
                    if !ok {
                        self.fail("a ConstIndex past its min_length");
                        return None;
                    }
                    t = e;
                }
                (Proj::Downcast(v), TyKind::Adt(a, _)) if tcx.adt(a).kind == AdtKind::Enum && var.is_none() => {
                    if v as usize >= tcx.adt(a).variants.len() {
                        self.fail("a downcast to a variant that does not exist");
                        return None;
                    }
                    var = Some(v);
                    continue;
                }
                _ => {
                    self.fail("a projection that does not fit the place's type");
                    return None;
                }
            }
            var = None;
        }
        if var.is_some() {
            self.fail("a place ending in a downcast");
            return None;
        }
        Some(t)
    }

    fn op_ty(&mut self, o: &Operand) -> Option<TyId> {
        if let Operand::Move(p) = o {
            self.box_moved(p);
        }
        match o {
            Operand::Copy(p) | Operand::Move(p) => self.place_ty(p),
            Operand::Const(c) => {
                if has_var(self.tcx, c.ty) {
                    self.fail("a constant's type holds an inference variable");
                    return None;
                }
                Some(c.ty)
            }
        }
    }

    fn same(&mut self, a: Option<TyId>, b: Option<TyId>, what: &str) {
        if let (Some(a), Some(b)) = (a, b) {
            if a != b {
                self.fail(&cat(&["type mismatch: ", what]));
            }
        }
    }

    fn stmt(&mut self, k: &StmtKind) {
        match k {
            StmtKind::Assign(p, rv) => {
                let pt = self.place_ty(p);
                let rt = self.rvalue_ty(rv);
                self.same(pt, rt, "assignment");
            }
            StmtKind::StorageLive(l) | StmtKind::StorageDead(l) => {
                if l.0 as usize >= self.b.locals.len() {
                    self.fail("storage of a local that does not exist");
                } else if l.0 <= self.b.arg_count {
                    self.fail("storage statement for the return place or an argument");
                }
            }
            StmtKind::SetDiscriminant(p, _) | StmtKind::FakeRead(p) | StmtKind::AscribePlace(p, _) => {
                self.place_ty(p);
            }
            StmtKind::Ascribe(l, _) => {
                if l.0 as usize >= self.b.locals.len() {
                    self.fail("Ascribe of a local out of range");
                }
            }
            // Checked per block (`ascribe_calls`).
            StmtKind::AscribeCall { .. } | StmtKind::Nop => {}
        }
    }

    fn rvalue_ty(&mut self, rv: &Rvalue) -> Option<TyId> {
        let tcx = self.tcx;
        match rv {
            Rvalue::Use(o) => self.op_ty(o),
            Rvalue::Ref(k, p) => {
                let t = self.place_ty(p)?;
                let m = if matches!(k, BorrowKind::Shared | BorrowKind::Fake) { Mutbl::Not } else { Mutbl::Mut };
                self.find(TyKind::Ref(m, t))
            }
            Rvalue::Repeat(o, n) => {
                let t = self.op_ty(o)?;
                self.find(TyKind::Array(t, *n))
            }
            Rvalue::BinOp(op, a, b) => {
                let ta = self.op_ty(a);
                let tb = self.op_ty(b);
                if !matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Offset) {
                    self.same(ta, tb, "binary operands");
                }
                match op {
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => self.find(TyKind::Bool),
                    _ => ta,
                }
            }
            Rvalue::CheckedBinOp(op, a, b) => {
                let ta = self.op_ty(a);
                let tb = self.op_ty(b);
                if !matches!(op, BinOp::Shl | BinOp::Shr) {
                    self.same(ta, tb, "checked operands");
                }
                if !matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Shl | BinOp::Shr) {
                    self.fail("CheckedBinOp of an operator that has no check");
                }
                let ta = ta?;
                let bool_ = self.find(TyKind::Bool)?;
                self.find(TyKind::Tuple(alloc::vec![ta, bool_]))
            }
            Rvalue::UnOp(_, o) => self.op_ty(o),
            Rvalue::Cast(_, o, t) => {
                self.op_ty(o);
                Some(*t)
            }
            Rvalue::Aggregate(k, ops) => {
                let tys: Vec<Option<TyId>> = ops.iter().map(|o| self.op_ty(o)).collect();
                match k {
                    AggKind::Tuple => {
                        let ts: Option<Vec<TyId>> = tys.into_iter().collect();
                        self.find(TyKind::Tuple(ts?))
                    }
                    AggKind::Array(el) => {
                        for t in tys.iter() {
                            self.same(*t, Some(*el), "array element");
                        }
                        self.find(TyKind::Array(*el, ops.len() as u32))
                    }
                    AggKind::Adt(a, v, args) => {
                        let ad = tcx.adt(*a);
                        match ad.variants.get(*v as usize) {
                            // (G176: a union's is empty, its field assigned after)
                            Some(vd) if vd.fields.len() == ops.len() || ad.kind == AdtKind::Union && ops.is_empty() => {}
                            _ => self.fail("an aggregate with the wrong number of fields"),
                        }
                        self.find(TyKind::Adt(*a, args.clone()))
                    }
                    AggKind::FatPtr(t) => {
                        if ops.len() != 2 {
                            self.fail("a fat pointer from other than [data, len]");
                        }
                        Some(*t)
                    }
                    AggKind::Closure(c, args) => {
                        match tcx.closures.get(c.0 as usize) {
                            Some(d) if d.upvars.len() == ops.len() => {}
                            _ => self.fail("a closure aggregate with the wrong number of upvars"),
                        }
                        self.find(TyKind::Closure(*c, args.clone()))
                    }
                }
            }
            Rvalue::NullaryOp(NullOp::IsCopy | NullOp::NeedsDrop | NullOp::IsSized, _) => self.find(TyKind::Bool),
            Rvalue::NullaryOp(..) => self.find(TyKind::Int(crate::ty::IntTy::Usize)),
            Rvalue::Discriminant(p) => {
                let t = self.place_ty(p)?;
                if !matches!(tcx.kind(t), TyKind::Adt(..)) {
                    self.fail("discriminant of a non-ADT");
                }
                self.find(TyKind::Int(crate::ty::IntTy::Isize))
            }
            Rvalue::Len(p) => {
                let t = self.place_ty(p)?;
                // (G237's size_of_val: of str, a G234 struct or a generic T)
                if !matches!(tcx.kind(t), TyKind::Array(..) | TyKind::Slice(_) | TyKind::Str | TyKind::Adt(..) | TyKind::Param(_)) {
                    self.fail("Len of a place that is not an array or slice");
                }
                self.find(TyKind::Int(crate::ty::IntTy::Usize))
            }
            Rvalue::Subslice(k, p, a, b) => {
                let t = self.place_ty(p)?;
                self.op_ty(a);
                self.op_ty(b);
                let m = if matches!(k, BorrowKind::Shared | BorrowKind::Fake) { Mutbl::Not } else { Mutbl::Mut };
                let inner = match tcx.kind(t).clone() {
                    TyKind::Array(e, _) | TyKind::Slice(e) => self.find(TyKind::Slice(e))?,
                    TyKind::Str => t,
                    _ => {
                        self.fail("Subslice of a place that is not an array, slice or str");
                        return None;
                    }
                };
                self.find(TyKind::Ref(m, inner))
            }
        }
    }

    /// The id of an existing type (the validator interns nothing).
    fn find(&mut self, k: TyKind) -> Option<TyId> {
        let r = self.tcx.tys.iter().position(|t| *t == k).map(|i| TyId(i as u32));
        if r.is_none() {
            self.fail("an rvalue of a type that is not interned");
        }
        r
    }

    fn term(&mut self, k: &TermKind) {
        let tcx = self.tcx;
        match k {
            TermKind::Goto(t) => self.bb(*t),
            TermKind::FalseEdge { real, imaginary } => {
                self.bb(*real);
                self.bb(*imaginary);
            }
            TermKind::SwitchInt { discr, targets, otherwise } => {
                if let Some(t) = self.op_ty(discr) {
                    if !matches!(tcx.kind(t), TyKind::Int(_) | TyKind::Bool | TyKind::Char) {
                        self.fail("switchInt on a value that is not an integer");
                    }
                }
                for (_, t) in targets.iter() {
                    self.bb(*t);
                }
                self.bb(*otherwise);
            }
            TermKind::Return | TermKind::Unreachable => {}
            TermKind::Call { func, args, dest, target } => {
                let dt = self.place_ty(dest);
                let ats: Vec<Option<TyId>> = args.iter().map(|a| self.op_ty(a)).collect();
                match func {
                    Callee::Fn(f) => {
                        let fd = tcx.func(*f);
                        if fd.params.len() != args.len() {
                            self.fail("a call with the wrong number of arguments");
                            return;
                        }
                        for (i, t) in ats.iter().enumerate() {
                            self.same(*t, Some(fd.params[i]), "call argument");
                        }
                        self.same(dt, Some(fd.ret), "call destination");
                        if target.is_none() && !fd.diverges {
                            self.fail("a call without a return block to a function that returns");
                        }
                    }
                    Callee::Ptr(o) => {
                        if let Some(t) = self.op_ty(o) {
                            if !matches!(tcx.kind(t), TyKind::FnPtr(..)) {
                                self.fail("a call through a value that is not a fn pointer");
                            }
                        }
                    }
                    // typed by its operands and destination (contract 3.4.6)
                    Callee::Virtual(..) => {}
                    Callee::Generic(f, targs) | Callee::Trait(f, targs) => {
                        let fd = tcx.func(*f);
                        if fd.generics as usize != targs.len() || fd.instance_of.is_some() {
                            self.fail("a generic call with the wrong number of type arguments");
                            return;
                        }
                        if fd.params.len() != args.len() {
                            self.fail("a call with the wrong number of arguments");
                            return;
                        }
                        for (i, t) in ats.iter().enumerate() {
                            if let Some(t) = t {
                                if !substs_to(tcx, *t, fd.params[i], targs) {
                                    self.fail("type mismatch: generic call argument");
                                }
                            }
                        }
                        if let Some(d) = dt {
                            if !substs_to(tcx, d, fd.ret, targs) {
                                self.fail("type mismatch: generic call destination");
                            }
                        }
                    }
                }
                if let Some(t) = target {
                    self.bb(*t);
                }
            }
            TermKind::Assert { cond, target, msg, .. } => {
                if let Some(t) = self.op_ty(cond) {
                    if !matches!(tcx.kind(t), TyKind::Bool) {
                        self.fail("assert on a value that is not a bool");
                    }
                }
                if let AssertKind::Bounds { len, index } = msg {
                    self.op_ty(len);
                    self.op_ty(index);
                }
                self.bb(*target);
            }
            TermKind::Drop { place, target } => {
                self.place_ty(place);
                self.bb(*target);
            }
        }
    }

    // ------------------------------------------------------------ storage

    /// Every use of a local is dominated by its StorageLive.
    fn storage(&mut self) {
        let b = self.b;
        let n = b.locals.len();
        let words = n.div_ceil(64);
        let nb = b.blocks.len();
        let full = alloc::vec![!0u64; words];
        let mut entry: Vec<Vec<u64>> = alloc::vec![full; nb];
        let mut start = alloc::vec![0u64; words];
        for i in 0..=b.arg_count as usize {
            start[i / 64] |= 1 << (i % 64);
        }
        // a local with no storage markers at all (an unborrowed temporary)
        // is live throughout
        let mut marked = alloc::vec![false; n];
        for blk in b.blocks.iter() {
            for st in blk.stmts.iter() {
                if let StmtKind::StorageLive(l) | StmtKind::StorageDead(l) = st.kind {
                    marked[l.0 as usize] = true;
                }
            }
        }
        for (i, m) in marked.iter().enumerate() {
            if !m {
                start[i / 64] |= 1 << (i % 64);
            }
        }
        entry[0] = start.clone();
        let mut work: Vec<usize> = alloc::vec![0];
        let mut visited = alloc::vec![false; nb];
        while let Some(i) = work.pop() {
            let mut s = entry[i].clone();
            for st in b.blocks[i].stmts.iter() {
                match st.kind {
                    StmtKind::StorageLive(l) => s[l.0 as usize / 64] |= 1 << (l.0 % 64),
                    StmtKind::StorageDead(l) => s[l.0 as usize / 64] &= !(1 << (l.0 % 64)),
                    _ => {}
                }
            }
            for t in crate::ir::build::succs(&b.blocks[i].term.kind) {
                let t = t.0 as usize;
                let mut changed = !visited[t];
                for w in 0..words {
                    let nv = entry[t][w] & s[w];
                    if nv != entry[t][w] {
                        entry[t][w] = nv;
                        changed = true;
                    }
                }
                if changed {
                    visited[t] = true;
                    work.push(t);
                }
            }
        }
        for (i, blk) in b.blocks.iter().enumerate() {
            let mut s = entry[i].clone();
            let live = |s: &[u64], l: Local| s[l.0 as usize / 64] & (1 << (l.0 % 64)) != 0;
            for (j, st) in blk.stmts.iter().enumerate() {
                self.at = (i, j);
                let mut used = Vec::new();
                match &st.kind {
                    StmtKind::Assign(p, rv) => {
                        place_locals(p, &mut used);
                        rvalue_locals(rv, &mut used);
                    }
                    StmtKind::StorageLive(l) => s[l.0 as usize / 64] |= 1 << (l.0 % 64),
                    StmtKind::StorageDead(l) => s[l.0 as usize / 64] &= !(1 << (l.0 % 64)),
                    StmtKind::SetDiscriminant(p, _) | StmtKind::FakeRead(p) | StmtKind::AscribePlace(p, _) => place_locals(p, &mut used),
                    StmtKind::Ascribe(..) | StmtKind::AscribeCall { .. } | StmtKind::Nop => {}
                }
                for l in used {
                    if !live(&s, l) {
                        self.fail(&cat(&["use of _", &crate::sema::num(l.0 as u64), " outside its storage"]));
                        return;
                    }
                }
            }
            self.at = (i, blk.stmts.len());
            let mut used = Vec::new();
            match &blk.term.kind {
                TermKind::SwitchInt { discr, .. } => op_locals(discr, &mut used),
                TermKind::Call { func, args, dest, .. } => {
                    if let Callee::Ptr(o) = func {
                        op_locals(o, &mut used);
                    }
                    for a in args {
                        op_locals(a, &mut used);
                    }
                    place_locals(dest, &mut used);
                }
                TermKind::Assert { cond, msg, .. } => {
                    op_locals(cond, &mut used);
                    if let AssertKind::Bounds { len, index } = msg {
                        op_locals(len, &mut used);
                        op_locals(index, &mut used);
                    }
                }
                TermKind::Drop { place, .. } => place_locals(place, &mut used),
                _ => {}
            }
            for l in used {
                if !live(&s, l) {
                    self.fail(&cat(&["use of _", &crate::sema::num(l.0 as u64), " outside its storage"]));
                    return;
                }
            }
        }
    }
}

fn place_locals(p: &Place, out: &mut Vec<Local>) {
    out.push(p.local);
    for x in p.proj.iter() {
        if let Proj::Index(l) = x {
            out.push(*l);
        }
    }
}

fn op_locals(o: &Operand, out: &mut Vec<Local>) {
    if let Operand::Copy(p) | Operand::Move(p) = o {
        place_locals(p, out);
    }
}

fn rvalue_locals(rv: &Rvalue, out: &mut Vec<Local>) {
    match rv {
        Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => op_locals(o, out),
        Rvalue::Ref(_, p) | Rvalue::Discriminant(p) | Rvalue::Len(p) => place_locals(p, out),
        Rvalue::NullaryOp(..) => {}
        Rvalue::BinOp(_, a, b) | Rvalue::CheckedBinOp(_, a, b) => {
            op_locals(a, out);
            op_locals(b, out);
        }
        Rvalue::Aggregate(_, ops) => {
            for o in ops {
                op_locals(o, out);
            }
        }
        Rvalue::Subslice(_, p, a, b) => {
            place_locals(p, out);
            op_locals(a, out);
            op_locals(b, out);
        }
    }
}
