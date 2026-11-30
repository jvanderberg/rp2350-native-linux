//! Drops (M5 step 3, docs/rsc-m5-sema.md): drop glue, and the `Drop`
//! terminators the builder emits.
//!
//! Drop glue `rs.drop.N` is a synthesized `fn(&mut T)` per concrete type
//! that needs a drop: it calls the type's `impl Drop` (an instance, for a
//! generic ADT), then each field (variant field, element) that needs a
//! drop, by direct calls to their glue, in declaration order. A type's
//! glue is registered in `Tcx::drop_glue` with every part's, before any
//! body that drops one reaches the sink, so the Drops that borrowck's
//! elaboration makes on parts always find theirs.

use alloc::vec::Vec;

use super::fmt::new_synth;
use super::*;
use crate::sema::FnSrc;

/// The drop glue of concrete `ty`, registered (with its parts') if new;
/// None if `ty` needs no drop.
pub fn drop_glue(s: &mut Sema, ty: TyId) -> Option<FnId> {
    if s.tcx.needs_drop(ty) != Some(true) {
        return None;
    }
    // a generic body's type (`Vec<T>`): each instance's glue is its own,
    // registered when the instance is built
    if crate::sema::mono::has_param(&s.tcx, ty) {
        return None;
    }
    if let Some(f) = s.tcx.drop_glue_of(ty) {
        return Some(f);
    }
    // `Box<dyn Tr>`: codegen's (rs_box_dyn_drop, 3.4.7), no glue
    if box_dyn(s, ty) {
        return Some(FnId(u32::MAX));
    }
    let p = s.p;
    let rt = s.tcx.intern(TyKind::Ref(Mutbl::Mut, ty));
    let name = cat(&["rs.drop.", &crate::sema::num(ty.0 as u64)]);
    let f = new_synth(s, &name, alloc::vec![rt], p.unit, FnSrc::DropGlue(ty));
    let i = s.tcx.drop_glue.partition_point(|x| x.0 < ty);
    s.tcx.drop_glue.insert(i, (ty, f));
    for part in parts(s, ty) {
        drop_glue(s, part);
    }
    Some(f)
}

/// Whether `ty` is a `Box<dyn ..>`.
fn box_dyn(s: &Sema, ty: TyId) -> bool {
    matches!(s.tcx.kind(ty), TyKind::Adt(a, xs) if Some(*a) == s.tcx.lang.boxed && xs.first().is_some_and(|&x| matches!(s.tcx.kind(x), TyKind::Dyn(..))))
}

/// The types of `ty`'s parts: fields, variant fields, elements.
fn parts(s: &mut Sema, ty: TyId) -> Vec<TyId> {
    match s.tcx.kind(ty).clone() {
        TyKind::Tuple(ts) => ts,
        TyKind::Closure(c, args) => s.tcx.upvar_tys(c, &args),
        TyKind::Array(e, n) if n > 0 => alloc::vec![e],
        TyKind::Adt(a, args) => {
            let mut out = Vec::new();
            let nv = s.tcx.adt(a).variants.len();
            for v in 0..nv {
                let nf = s.tcx.adt(a).variants[v].fields.len();
                for i in 0..nf {
                    out.push(s.tcx.field_ty(a, &args, v as u32, i as u32));
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

/// The body of `rs.drop.N` for `ty`.
pub fn build_drop_glue(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId) -> Body {
    let p = s.p;
    let sp = Sp::default();
    let mut b = B::new(s, ast, t, f, FileId(0), sp, p.unit);
    let rt = b.ty(TyKind::Ref(Mutbl::Mut, ty));
    let arg = b.new_local(rt, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 1;
    b.push_scope();
    let val = proj(&Place::local(arg), Proj::Deref);
    match b.s.tcx.kind(ty).clone() {
        TyKind::Adt(a, args) => {
            // the `impl Drop` first
            if let Some(df) = b.s.tcx.adt(a).drop_fn {
                let r = b.rv_temp(Rvalue::Ref(BorrowKind::Mut, val.clone()), rt, sp);
                let c = b.s.callee(df, args.clone());
                let unit = b.temp(p.unit, sp);
                b.call_into(c, alloc::vec![Operand::Move(Place::local(r))], Place::local(unit), false, sp);
            }
            let ad = b.s.tcx.adt(a);
            if ad.kind == AdtKind::Struct {
                let nf = ad.variants[0].fields.len();
                for i in 0..nf {
                    let ft = b.s.tcx.field_ty(a, &args, 0, i as u32);
                    b.drop_part(proj(&val, Proj::Field(i as u32)), ft, sp);
                }
            } else {
                let nv = ad.variants.len();
                let end = b.new_block();
                let mut targets = Vec::new();
                let mut work = Vec::new();
                for v in 0..nv {
                    let nf = b.s.tcx.adt(a).variants[v].fields.len();
                    let fts: Vec<TyId> = (0..nf).map(|i| b.s.tcx.field_ty(a, &args, v as u32, i as u32)).collect();
                    if fts.iter().all(|&t| b.s.tcx.needs_drop(t) != Some(true)) {
                        continue;
                    }
                    let bb = b.new_block();
                    let discr = b.s.tcx.adt(a).variants[v].discr;
                    targets.push(((discr as i32) as u32 as u64, bb));
                    work.push((bb, v, fts));
                }
                let isz = p.isize_;
                let d = b.rv_temp(Rvalue::Discriminant(val.clone()), isz, sp);
                b.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets, otherwise: end }, sp);
                for (bb, v, fts) in work {
                    b.cur = bb;
                    let vp = proj(&val, Proj::Downcast(v as u32));
                    for (i, ft) in fts.into_iter().enumerate() {
                        b.drop_part(proj(&vp, Proj::Field(i as u32)), ft, sp);
                    }
                    b.goto(end, sp);
                }
                b.cur = end;
            }
        }
        // a closure's environment: its upvars, as a tuple's fields
        TyKind::Tuple(_) | TyKind::Closure(..) => {
            for (i, ft) in parts(b.s, ty).into_iter().enumerate() {
                b.drop_part(proj(&val, Proj::Field(i as u32)), ft, sp);
            }
        }
        TyKind::Array(e, n) => {
            // for i in 0..n { drop(&mut (*self)[i]) }
            let usz = p.usize_;
            let i = b.temp(usz, sp);
            b.assign(Place::local(i), Rvalue::Use(b.c_usize(0)), sp);
            let head = b.new_block();
            let body_bb = b.new_block();
            let exit = b.new_block();
            b.goto(head, sp);
            b.cur = head;
            let lt = b.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(i)), b.c_usize(n as u64)), p.bool_, sp);
            b.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(lt)), targets: alloc::vec![(0, exit)], otherwise: body_bb }, sp);
            b.cur = body_bb;
            b.drop_part(proj(&val, Proj::Index(i)), e, sp);
            let one = b.c_usize(1);
            b.assign(Place::local(i), Rvalue::BinOp(BinOp::Add, Operand::Copy(Place::local(i)), one), sp);
            b.goto(head, sp);
            b.cur = exit;
        }
        _ => {}
    }
    b.assign(Place::local(RETURN_PLACE), Rvalue::Use(b.c_unit()), sp);
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

impl B<'_> {
    /// In glue: `glue(&mut place)` if `ty` needs a drop.
    fn drop_part(&mut self, place: Place, ty: TyId, sp: Sp) {
        let Some(g) = drop_glue(self.s, ty) else { return };
        if box_dyn(self.s, ty) {
            let next = self.new_block();
            self.term(TermKind::Drop { place, target: next }, sp);
            self.cur = next;
            return;
        }
        let rt = self.ty(TyKind::Ref(Mutbl::Mut, ty));
        let r = self.rv_temp(Rvalue::Ref(BorrowKind::Mut, place), rt, sp);
        let unit = self.s.p.unit;
        let d = self.temp(unit, sp);
        self.call_into(Callee::Fn(g), alloc::vec![Operand::Move(Place::local(r))], Place::local(d), false, sp);
    }

    /// `Drop(place)` if its type needs (or, in a generic body, may need)
    /// a drop: borrowck's elaboration then removes or guards it.
    pub fn drop_place(&mut self, place: Place, span: Sp) {
        let ty = self.place_ty(&place);
        // a `T: Copy` (in a generic body) has no drop
        let cp = self.s.tcx.func(self.body.func).copy_params;
        if self.s.tcx.is_copy_in(ty, cp) {
            return;
        }
        match self.s.tcx.needs_drop(ty) {
            Some(false) => return,
            Some(true) => {
                drop_glue(self.s, ty);
            }
            None => {}
        }
        let next = self.new_block();
        self.term(TermKind::Drop { place, target: next }, span);
        self.cur = next;
    }
}

/// Rewrites each `Drop { place, target }` of an elaborated concrete body
/// to `_t = &mut place; glue(move _t) -> target` (a miss in
/// `Tcx::drop_glue`: a goto). One way to lower drops before the code
/// generator: not used by the compiler (the code generator lowers Drop).
pub fn drops_to_calls(tcx: &mut crate::ty::Tcx, body: &mut Body) {
    for bi in 0..body.blocks.len() {
        let TermKind::Drop { place, target } = &body.blocks[bi].term.kind else { continue };
        let (place, target) = (place.clone(), *target);
        let t = crate::sema::mono::place_ty(tcx, body, &place);
        let Some(g) = tcx.drop_glue_of(t) else {
            body.blocks[bi].term.kind = TermKind::Goto(target);
            continue;
        };
        let span = body.blocks[bi].term.span;
        let rt = tcx.intern(TyKind::Ref(Mutbl::Mut, t));
        let unit = tcx.unit();
        let r = Local(body.locals.len() as u32);
        body.locals.push(LocalDecl { ty: rt, kind: LocalKind::Temp, mutable: true, name: None, span });
        let d = Local(body.locals.len() as u32);
        body.locals.push(LocalDecl { ty: unit, kind: LocalKind::Temp, mutable: true, name: None, span });
        body.blocks[bi].stmts.push(Stmt { kind: StmtKind_::Assign(Place::local(r), Rvalue::Ref(BorrowKind::Mut, place)), span });
        body.blocks[bi].term.kind = TermKind::Call { func: Callee::Fn(g), args: alloc::vec![Operand::Move(Place::local(r))], dest: Place::local(d), target: Some(target) };
    }
}
