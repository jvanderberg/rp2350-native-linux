//! Format macros, panics and assertions as calls into the runtime
//! (rsrt.h), and the functions semantic analysis synthesizes: `Debug::fmt`
//! for each type that is printed with `{:?}` (rs.dbg.N), `rs.str_eq`, and
//! the entry point `rs_user_main`.

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::sema::fmt::{Count, Spec, F_PREC, F_WIDTH};
use crate::sema::rt::{RtData, RtFn};
use crate::sema::typeck::{FPiece, FmtPlan};
use crate::sema::{CtorKind, FnInfo, FnSrc};
use crate::syntax::ast::MacArgs;
use crate::ty::{DataDef, FnDef, FnKind};

/// Where a value is formatted to.
#[derive(Clone)]
enum Tgt {
    /// A sink and a spec (`*mut u8`, `*const u8`).
    Sink(Operand, Operand),
    /// A formatter (`*mut rs_formatter` as `*mut u8`), inside Debug.
    Fmtr(Operand),
}

/// The synthesized fn of `src`, if it was made (one search for every
/// kind: no cache per kind).
pub(super) fn cached(s: &Sema, src: FnSrc) -> Option<FnId> {
    s.synth.iter().copied().find(|f| s.fninfo[f.0 as usize].src == src)
}

pub(super) fn new_synth(s: &mut Sema, name: &str, params: Vec<TyId>, ret: TyId, src: FnSrc) -> FnId {
    let symbol = s.unique_symbol(name);
    let sym = s.sy.intern(name.as_bytes());
    let regions = crate::sema::rt::fresh_regions(&s.tcx, &params, ret);
    s.tcx.fns.push(FnDef { name: sym, symbol, kind: FnKind::Local, params, ret, diverges: false, regions, span: Sp::default(), file: FileId(0), generics: 0, copy_params: 0, instance_of: None });
    s.fninfo.push(FnInfo { src, body: None, file: FileId(0), scope: s.prelude, params: Vec::new(), self_ty: None, lts: None, parent_generics: 0, bounds: Vec::new() });
    let f = FnId(s.tcx.fns.len() as u32 - 1);
    s.synth.push(f);
    f
}

/// The generated `Debug::fmt` of `ty`: `fn(*const u8, *mut u8) -> i32`.
pub fn debug_fn(s: &mut Sema, ty: TyId) -> FnId {
    if let Some(f) = cached(s, FnSrc::Debug(ty)) {
        return f;
    }
    let p = s.p;
    let name = cat(&["rs.dbg.", &crate::sema::num(ty.0 as u64)]);
    let f = new_synth(s, &name, alloc::vec![p.ptr_c, p.ptr_m], p.i32_, FnSrc::Debug(ty));
    f
}

/// The `rs_fmt_fn` of `ty`'s `impl fmt::Display`: `fn(*const u8, *mut u8) -> i32`.
pub fn display_fn(s: &mut Sema, ty: TyId) -> FnId {
    if let Some(f) = cached(s, FnSrc::Display(ty)) {
        return f;
    }
    let p = s.p;
    let name = cat(&["rs.disp.", &crate::sema::num(ty.0 as u64)]);
    let f = new_synth(s, &name, alloc::vec![p.ptr_c, p.ptr_m], p.i32_, FnSrc::Display(ty));
    f
}

/// `<ty as Display>::fmt` (or Debug's) for a compiler-known impl.
pub fn fmt_impl_fn(s: &mut Sema, ty: TyId, debug: bool) -> FnId {
    if let Some(f) = cached(s, FnSrc::FmtImpl(ty, debug)) {
        return f;
    }
    let fa = formatter_adt(s);
    let ft = s.ty(TyKind::Adt(fa, Vec::new()));
    let params = alloc::vec![s.ty(TyKind::Ref(Mutbl::Not, ty)), s.ty(TyKind::Ref(Mutbl::Mut, ft))];
    let name = cat(&[if debug { "rs.dbgfmt." } else { "rs.dispfmt." }, &crate::sema::num(ty.0 as u64)]);
    let ret = s.fmt_result;
    let f = new_synth(s, &name, params, ret, FnSrc::FmtImpl(ty, debug));
    f
}

/// The body of `fmt_impl_fn`: formats `*self` into the formatter (its
/// spec applies), `Ok(())`.
fn build_fmt_impl(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId, debug: bool) -> Body {
    let p = s.p;
    let sp = Sp::default();
    let ret = s.fmt_result;
    let fa = formatter_adt(s);
    let ft = s.ty(TyKind::Adt(fa, Vec::new()));
    let mut b = B::new(s, ast, t, f, FileId(0), sp, ret);
    let rt = b.ty(TyKind::Ref(Mutbl::Not, ty));
    let selfp = b.new_local(rt, LocalKind::Arg, false, None, sp);
    let gt = b.ty(TyKind::Ref(Mutbl::Mut, ft));
    let fp = b.new_local(gt, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 2;
    b.push_scope();
    let fpt = b.ty(TyKind::RawPtr(Mutbl::Mut, ft));
    let gp = b.rv_temp(Rvalue::Ref(BorrowKind::Mut, proj(&Place::local(fp), Proj::Deref)), gt, sp);
    let graw = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Move(Place::local(gp)), fpt), fpt, sp);
    let g = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Move(Place::local(graw)), p.ptr_m), p.ptr_m, sp);
    let val = proj(&Place::local(selfp), Proj::Deref);
    b.fmt_value(Tgt::Fmtr(Operand::Copy(Place::local(g))), val, ty, debug, None, sp);
    let ok = b.fmt_ok();
    b.assign(Place::local(RETURN_PLACE), ok, sp);
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

/// The user's `fmt` of `impl fmt::Display` (or `Debug`) for `ty`, if any
/// (an instance, for a generic impl).
fn user_fmt(s: &mut Sema, ty: TyId, debug: bool) -> Option<FnId> {
    let (m, args) = s.user_fmt(ty, debug)?;
    match s.callee(m, args) {
        Callee::Fn(f) => Some(f),
        _ => None,
    }
}

pub fn str_eq_fn(s: &mut Sema) -> FnId {
    if let Some(f) = s.str_eq {
        return f;
    }
    let p = s.p;
    let f = new_synth(s, "rs.str_eq", alloc::vec![p.str_ref, p.str_ref], p.bool_, FnSrc::StrEq);
    s.str_eq = Some(f);
    f
}

fn formatter_adt(s: &mut Sema) -> crate::ty::AdtId {
    s.formatter.expect("made with std")
}

fn spec_adt(s: &mut Sema) -> crate::ty::AdtId {
    if let Some(a) = s.spec_adt {
        return a;
    }
    let p = s.p;
    let a = s.synthetic_struct(
        b"rs_spec",
        &[(b"fill", p.u32_), (b"width", p.u32_), (b"precision", p.u32_), (b"flags", p.u8_), (b"align", p.u8_), (b"ty", p.u8_), (b"reserved", p.u8_)],
    );
    s.spec_adt = Some(a);
    a
}

/// Builds the entry point and every synthesized body still to do.
pub fn finish_synthesized_fns(s: &mut Sema, sink: &mut dyn crate::sema::BodySink) {
    if let Some(main) = s.tcx.lang.main {
        let p = s.p;
        let symbol = String::from("rs_user_main");
        let sym = s.sy.intern(b"rs_user_main");
        s.tcx.fns.push(FnDef { name: sym, symbol, kind: FnKind::Local, params: Vec::new(), ret: p.i32_, diverges: false, regions: None, span: Sp::default(), file: FileId(0), generics: 0, copy_params: 0, instance_of: None });
        s.fninfo.push(FnInfo { src: FnSrc::Entry, body: None, file: FileId(0), scope: s.prelude, params: Vec::new(), self_ty: None, lts: None, parent_generics: 0, bounds: Vec::new() });
        let f = FnId(s.tcx.fns.len() as u32 - 1);
        s.tcx.lang.entry = Some(f);
        if check_main(s, main) {
            let body = build_entry(s, f, main);
            s.push_body(body);
            s.flush(sink);
        }
    }
    let ast = Ast::new();
    let t = Tables::default();
    // the instances these need may need more synthesized fns, and so on
    // (and std-lite bodies they need, checked here)
    loop {
        build_synthesized(s, sink, &ast, &t);
        if s.errors > 0 || (s.inst_queue.is_empty() && s.queue_done == s.queue.len()) {
            break;
        }
        let (n, built, q) = (s.synth.len(), s.instances_built, s.queue_done);
        s.check_queued(sink);
        s.flush_all(sink);
        if s.synth.len() == n && s.instances_built == built && s.queue_done == q {
            break;
        }
    }
    // G257: with std embedded (-Z std=source), std's statics' run-time
    // initializers run from `.init_array` too, as from libstd.a's: the
    // statics the crate came to use, now that it has
    #[cfg(not(feature = "board"))]
    if s.tcx.lang.entry.is_some() && !s.std_src.is_empty() && s.errors == 0 {
        build_static_inits(s, sink);
        build_synthesized(s, sink, &ast, &t);
    }
}

/// The synthesized fns not built yet.
fn build_synthesized(s: &mut Sema, sink: &mut dyn crate::sema::BodySink, ast: &Ast, t: &Tables) {
    while s.synth_done < s.synth.len() {
        let f = s.synth[s.synth_done];
        s.synth_done += 1;
        let src = s.fninfo[f.0 as usize].src;
        let body = match src {
            FnSrc::Debug(ty) => match user_fmt(s, ty, true) {
                Some(uf) => build_thunk(s, ast, t, f, ty, uf),
                None => build_debug(s, ast, t, f, ty),
            },
            FnSrc::Display(ty) => match user_fmt(s, ty, false) {
                Some(uf) => build_thunk(s, ast, t, f, ty, uf),
                // a compiler-known Display (a generic body's `{}` of a T)
                None => build_display(s, ast, t, f, ty),
            },
            FnSrc::FmtImpl(ty, debug) => build_fmt_impl(s, ast, t, f, ty, debug),
            FnSrc::DropGlue(ty) => super::drop::build_drop_glue(s, ast, t, f, ty),
            FnSrc::StrEq => build_str_eq(s, ast, t, f),
            FnSrc::Eq(ty) => super::eq::build_eq(s, ast, t, f, ty),
            FnSrc::Cmp(ty, partial) => super::ord::build_cmp(s, ast, t, f, ty, partial),
            FnSrc::Clone(ty) => super::clone::build_clone(s, ast, t, f, ty),
            FnSrc::Default(ty) => super::clone::build_default(s, ast, t, f, ty),
            FnSrc::From(..) | FnSrc::Op(..) | FnSrc::Ctor(..) | FnSrc::StrFn(_) => super::clone::build_prim(s, ast, t, f, src),
            FnSrc::ClosureOnce(ty) => super::closure::build_shim(s, ast, t, f, ty, true),
            FnSrc::ClosureFn(ty) => super::closure::build_shim(s, ast, t, f, ty, false),
            FnSrc::AssocConst(c) => super::clone::build_const_fn(s, ast, t, f, c),
            FnSrc::ArrayIter(ty) => super::closure::build_array_iter(s, ast, t, f, ty),
            FnSrc::Hash(ty, h) => super::clone::build_hash(s, ast, t, f, ty, h),
            _ => continue,
        };
        s.push_body(body);
        s.flush(sink);
    }
}

fn check_main(s: &mut Sema, main: FnId) -> bool {
    let fd = s.tcx.func(main);
    let (span, file, np, ret) = (fd.span, fd.file, fd.params.len(), fd.ret);
    if fd.generics > 0 {
        s.error(file, span, Some("E0131"), String::from("`main` function is not allowed to have generic parameters"));
        return false;
    }
    if np != 0 {
        s.error(file, span, Some("E0580"), String::from("`main` function has wrong type: it takes no arguments"));
        return false;
    }
    let p = s.p;
    if ret == p.unit || ret == p.never {
        return true;
    }
    if let TyKind::Adt(a, args) = s.tcx.kind(ret) {
        if Some(*a) == s.tcx.lang.result && args[0] == p.unit {
            return true;
        }
    }
    let m = cat(&["`main` has invalid return type `", &s.ty_str(ret), "`"]);
    s.error(file, span, Some("E0277"), m);
    false
}

fn build_entry(s: &mut Sema, f: FnId, main: FnId) -> Body {
    let ast = Ast::new();
    let t = Tables::default();
    let p = s.p;
    let mret = s.tcx.func(main).ret;
    let span = s.tcx.func(main).span;
    let mut b = B::new(s, &ast, &t, f, FileId(0), span, p.i32_);
    b.push_scope();
    // G242: the statics with run-time initializers, in declaration order
    // (G257: not std's: `.init_array` runs those, `build_static_inits`)
    for i in 0..b.s.consts.len() {
        let ci = &b.s.consts[i];
        #[cfg(not(feature = "board"))]
        if b.s.is_std_file(ci.file) {
            continue;
        }
        if let (true, Some(init), Some(d), Some(_)) = (ci.is_static, ci.init, ci.data, ci.body) {
            let rt = b.ty(TyKind::RawPtr(Mutbl::Mut, ci.ty));
            let l = b.to_temp(b.c_data(d, rt), rt, span);
            b.call_into(Callee::Fn(init), Vec::new(), proj(&Place::local(l), Proj::Deref), false, span);
        }
    }
    let r = b.temp(mret, span);
    let div = b.s.tcx.func(main).diverges;
    b.call_into(Callee::Fn(main), Vec::new(), Place::local(r), div, span);
    if let TyKind::Adt(a, args) = b.s.tcx.kind(mret).clone() {
        let _ = a;
        let isz = p.isize_;
        let d = b.rv_temp(Rvalue::Discriminant(Place::local(r)), isz, span);
        let ok = b.new_block();
        let err = b.new_block();
        b.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets: alloc::vec![(0, ok)], otherwise: err }, span);
        b.cur = err;
        let e = proj(&proj(&Place::local(r), Proj::Downcast(1)), Proj::Field(0));
        let et = args[1];
        let rf = b.ty(TyKind::Ref(Mutbl::Not, et));
        let er = b.rv_temp(Rvalue::Ref(BorrowKind::Shared, e), rf, span);
        let ep = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(er)), p.ptr_c), p.ptr_c, span);
        let df = debug_fn(b.s, et);
        let ff = b.s.fmt_fn_ty();
        let me = b.s.rt_fn(RtFn::MainErr);
        b.call(me, alloc::vec![Operand::Copy(Place::local(ep)), Operand::Const(Const { ty: ff, kind: ConstKind::FnAddr(df) })], span);
        b.cur = ok;
    }
    b.assign(Place::local(RETURN_PLACE), Rvalue::Use(b.c_int(p.i32_, 0)), span);
    b.pop_scope(span);
    b.term(TermKind::Return, span);
    b.finish()
}

/// G257: std's statics with run-time initializers, for `-Z build-std`
/// (and with std embedded, those a crate uses): each one's `rs.sinit.N`
/// (N its data id) runs it, from libstd.a's `.init_array` in the static's
/// member (`Tcx::static_inits`), so that a program runs (and links) only
/// the ones it refers to.
#[cfg(not(feature = "board"))]
pub fn build_static_inits(s: &mut Sema, sink: &mut dyn crate::sema::BodySink) {
    let (ast, t) = (Ast::new(), Tables::default());
    for i in 0..s.consts.len() {
        let ci = &s.consts[i];
        let (Some(init), Some(d), sp, file, ty) = (ci.init, ci.data, ci.sp, ci.file, ci.ty) else { continue };
        if !s.is_std_file(file) {
            continue;
        }
        let p = s.p;
        let symbol = cat(&["rs.sinit.", &crate::sema::num(d.0 as u64)]);
        let name = s.sy.intern(symbol.as_bytes());
        s.tcx.fns.push(FnDef { name, symbol, kind: FnKind::Local, params: Vec::new(), ret: p.unit, diverges: false, regions: None, span: sp, file, generics: 0, copy_params: 0, instance_of: None });
        s.fninfo.push(FnInfo { src: FnSrc::Entry, body: None, file, scope: s.prelude, params: Vec::new(), self_ty: None, lts: None, parent_generics: 0, bounds: Vec::new() });
        let f = FnId(s.tcx.fns.len() as u32 - 1);
        s.tcx.static_inits.push((d, f));
        let mut b = B::new(s, &ast, &t, f, file, sp, p.unit);
        b.push_scope();
        let rt = b.ty(TyKind::RawPtr(Mutbl::Mut, ty));
        let l = b.to_temp(b.c_data(d, rt), rt, sp);
        b.call_into(Callee::Fn(init), Vec::new(), proj(&Place::local(l), Proj::Deref), false, sp);
        b.pop_scope(sp);
        b.term(TermKind::Return, sp);
        let body = b.finish();
        s.push_body(body);
        s.flush(sink);
    }
}

fn build_str_eq(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId) -> Body {
    let p = s.p;
    let sp = Sp::default();
    let mut b = B::new(s, ast, t, f, FileId(0), sp, p.bool_);
    let a = b.new_local(p.str_ref, LocalKind::Arg, false, None, sp);
    let c = b.new_local(p.str_ref, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 2;
    b.push_scope();
    let ab = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(a)), p.bytes_ref), p.bytes_ref, sp);
    let cb = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(c)), p.bytes_ref), p.bytes_ref, sp);
    let la = b.rv_temp(Rvalue::Len(proj(&Place::local(ab), Proj::Deref)), p.usize_, sp);
    let lc = b.rv_temp(Rvalue::Len(proj(&Place::local(cb), Proj::Deref)), p.usize_, sp);
    let ne = b.rv_temp(Rvalue::BinOp(BinOp::Ne, Operand::Copy(Place::local(la)), Operand::Copy(Place::local(lc))), p.bool_, sp);
    let no = b.new_block();
    let yes = b.new_block();
    let start = b.new_block();
    b.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(ne)), targets: alloc::vec![(0, start)], otherwise: no }, sp);
    b.cur = start;
    let i = b.temp(p.usize_, sp);
    b.assign(Place::local(i), Rvalue::Use(b.c_usize(0)), sp);
    let head = b.new_block();
    b.goto(head, sp);
    b.cur = head;
    let more = b.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(i)), Operand::Copy(Place::local(la))), p.bool_, sp);
    let body = b.new_block();
    b.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(more)), targets: alloc::vec![(0, yes)], otherwise: body }, sp);
    b.cur = body;
    let x = proj(&proj(&Place::local(ab), Proj::Deref), Proj::Index(i));
    let y = proj(&proj(&Place::local(cb), Proj::Deref), Proj::Index(i));
    let d = b.rv_temp(Rvalue::BinOp(BinOp::Ne, Operand::Copy(x), Operand::Copy(y)), p.bool_, sp);
    let step = b.new_block();
    b.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets: alloc::vec![(0, step)], otherwise: no }, sp);
    b.cur = step;
    b.assign(Place::local(i), Rvalue::BinOp(BinOp::Add, Operand::Copy(Place::local(i)), b.c_usize(1)), sp);
    b.goto(head, sp);
    let done = b.new_block();
    b.cur = no;
    b.assign(Place::local(RETURN_PLACE), Rvalue::Use(b.c_bool(false)), sp);
    b.goto(done, sp);
    b.cur = yes;
    b.assign(Place::local(RETURN_PLACE), Rvalue::Use(b.c_bool(true)), sp);
    b.goto(done, sp);
    b.cur = done;
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

/// An `rs_fmt_fn` calling the user's `fmt(&T, &mut Formatter) -> fmt::Result`:
/// 0 for `Ok`, 1 for `Err` (the Result's discriminant).
fn build_thunk(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId, user: FnId) -> Body {
    let p = s.p;
    let sp = Sp::default();
    let mut b = B::new(s, ast, t, f, FileId(0), sp, p.i32_);
    let selfp = b.new_local(p.ptr_c, LocalKind::Arg, false, None, sp);
    let fp = b.new_local(p.ptr_m, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 2;
    b.push_scope();
    let tp = b.ty(TyKind::RawPtr(Mutbl::Not, ty));
    let sl = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(selfp)), tp), tp, sp);
    let rt = b.ty(TyKind::Ref(Mutbl::Not, ty));
    let r = b.rv_temp(Rvalue::Ref(BorrowKind::Shared, proj(&Place::local(sl), Proj::Deref)), rt, sp);
    b.fmt_call(Callee::Fn(user), r, Operand::Copy(Place::local(fp)), Some(Place::local(RETURN_PLACE)), sp);
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

/// The `rs_fmt_fn` of a type whose Display is compiler-known (a
/// primitive, `str`): formats `*self` as `{}` would.
fn build_display(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId) -> Body {
    let p = s.p;
    let sp = Sp::default();
    let mut b = B::new(s, ast, t, f, FileId(0), sp, p.i32_);
    let selfp = b.new_local(p.ptr_c, LocalKind::Arg, false, None, sp);
    let fp = b.new_local(p.ptr_m, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 2;
    b.push_scope();
    let tp = b.ty(TyKind::RawPtr(Mutbl::Not, ty));
    let sl = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(selfp)), tp), tp, sp);
    let val = proj(&Place::local(sl), Proj::Deref);
    let g = Operand::Copy(Place::local(fp));
    b.fmt_value(Tgt::Fmtr(g), val, ty, false, Some(Place::local(RETURN_PLACE)), sp);
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

fn build_debug(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId) -> Body {
    let p = s.p;
    let sp = Sp::default();
    let mut b = B::new(s, ast, t, f, FileId(0), sp, p.i32_);
    let selfp = b.new_local(p.ptr_c, LocalKind::Arg, false, None, sp);
    let fp = b.new_local(p.ptr_m, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 2;
    b.push_scope();
    let tp = b.ty(TyKind::RawPtr(Mutbl::Not, ty));
    let sl = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(selfp)), tp), tp, sp);
    let val = proj(&Place::local(sl), Proj::Deref);
    let g = Operand::Copy(Place::local(fp));
    let ret = Place::local(RETURN_PLACE);
    b.debug_body(val, ty, g, ret);
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

impl<'a> B<'a> {
    /// The `fmt::Formatter` place behind `e` (a `&mut Formatter`, through
    /// any further references).
    /// `write!`'s destination (a Formatter or a String) with its refs
    /// peeled, and that type.
    fn writer_place(&mut self, e: ExprId, span: Sp) -> (Place, TyId) {
        let mut t = self.adjusted_ty(e, self.ety(e));
        // a place (`f`) is used where it is, not moved (as the reborrow of
        // `f.write_fmt(..)`'s autoref)
        let mut pl = if crate::sema::typeck::is_place(self.ast, e) {
            self.place_adj(e)
        } else {
            let op = self.operand(e);
            Place::local(self.to_temp(op, t, span))
        };
        while let TyKind::Ref(_, x) = *self.s.tcx.kind(t) {
            pl.proj.push(Proj::Deref);
            t = x;
        }
        (pl, t)
    }

    /// `c(&self at r, &mut *g)` of a `fmt` (g a thin Formatter pointer):
    /// its fmt::Result's discriminant as an i32, into `ret`.
    fn fmt_call(&mut self, c: Callee, r: Local, g: Operand, ret: Option<Place>, span: Sp) {
        let p = self.s.p;
        let fa = formatter_adt(self.s);
        let ft = self.ty(TyKind::Adt(fa, Vec::new()));
        let fpt = self.ty(TyKind::RawPtr(Mutbl::Mut, ft));
        let gl = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, g, fpt), fpt, span);
        let grt = self.ty(TyKind::Ref(Mutbl::Mut, ft));
        let gr = self.rv_temp(Rvalue::Ref(BorrowKind::Mut, proj(&Place::local(gl), Proj::Deref)), grt, span);
        let res = self.temp(self.s.fmt_result, span);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(r)), Operand::Move(Place::local(gr))], Place::local(res), false, span);
        let d = self.rv_temp(Rvalue::Discriminant(Place::local(res)), p.isize_, span);
        if let Some(ret) = ret {
            self.assign(ret, Rvalue::Cast(CastKind::IntToInt, Operand::Move(Place::local(d)), p.i32_), span);
        }
    }

    /// `Ok(())` of `fmt::Result`.
    pub fn fmt_ok(&mut self) -> Rvalue {
        let p = self.s.p;
        let res = self.s.tcx.lang.result.expect("prelude");
        let ea = self.s.fmt_error.expect("std");
        let et = self.ty(TyKind::Adt(ea, Vec::new()));
        Rvalue::Aggregate(AggKind::Adt(res, 0, alloc::vec![p.unit, et]), alloc::vec![self.c_unit()])
    }

    /// `f.write_str(s)` and `f.pad(s)`: `recv` is the `&Formatter`.
    pub fn formatter_write(&mut self, recv: Operand, s: Operand, pad: bool, dest: Place, span: Sp) {
        let fa = formatter_adt(self.s);
        let ft = self.ty(TyKind::Adt(fa, Vec::new()));
        let rt = self.ty(TyKind::Ref(Mutbl::Not, ft));
        let r = self.to_temp(recv, rt, span);
        let g = proj(&Place::local(r), Proj::Deref);
        if pad {
            // core's Formatter::pad: Display whatever the spec's type
            // (inside a Debug impl it is `?`, G147)
            let gp = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(r)), self.s.p.ptr_m), self.s.p.ptr_m, span);
            self.rt(RtFn::FmtPad, alloc::vec![Operand::Move(Place::local(gp)), s], span);
        } else {
            let w = Operand::Copy(proj(&g, Proj::Field(0)));
            self.rt(RtFn::Write, alloc::vec![w, s], span);
        }
        let rv = self.fmt_ok();
        self.assign(dest, rv, span);
    }

    fn rt(&mut self, f: RtFn, args: Vec<Operand>, span: Sp) -> Local {
        let id = self.s.rt_fn(f);
        self.call(id, args, span)
    }

    /// An `rs_string_sink` (`[usize; 2]`) over String `s` of type `st`
    /// (rs_string_sink_init): the sink pointer, one for every piece
    /// (write_fmt reuses it).
    fn string_sink(&mut self, s: Place, st: TyId, span: Sp) -> Operand {
        let kt = self.ty(TyKind::Array(self.s.p.usize_, 2));
        let k = self.temp(kt, span);
        let kp = self.ptr_of(Place::local(k), kt, Mutbl::Mut, span);
        let sp = self.ptr_of(s, st, Mutbl::Mut, span);
        self.rt(RtFn::StringSinkInit, alloc::vec![kp, sp], span);
        match self.ptr_of(Place::local(k), kt, Mutbl::Mut, span) {
            Operand::Move(p) => Operand::Copy(p),
            o => o,
        }
    }

    /// `&place` in a new temp, and its type `&ty`.
    #[inline(never)]
    fn shared_ref(&mut self, place: Place, ty: TyId, span: Sp) -> (Local, TyId) {
        let rt = self.ty(TyKind::Ref(Mutbl::Not, ty));
        (self.rv_temp(Rvalue::Ref(BorrowKind::Shared, place), rt, span), rt)
    }

    fn ptr_of(&mut self, place: Place, ty: TyId, m: Mutbl, span: Sp) -> Operand {
        let p = self.s.p;
        let rt = self.ty(TyKind::Ref(m, ty));
        let bk = if m == Mutbl::Mut { BorrowKind::Mut } else { BorrowKind::Shared };
        let r = self.rv_temp(Rvalue::Ref(bk, place), rt, span);
        let to = if m == Mutbl::Mut { p.ptr_m } else { p.ptr_c };
        let c = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Move(Place::local(r)), to), to, span);
        Operand::Move(Place::local(c))
    }

    /// `&rs_spec_debug`.
    fn spec_debug(&mut self) -> Operand {
        let d = self.s.rt_data(RtData::SpecDebug);
        self.c_data(d, self.s.p.ptr_c)
    }

    /// A str `v` formatted to `tgt`: as Debug (quoted) or Display
    /// (padded). A formatter's spec is its caller's, so through one the
    /// trait asked for decides, not the spec's type (G147).
    fn fmt_str(&mut self, tgt: &Tgt, v: Operand, debug: bool, span: Sp) -> Local {
        let (f, args) = match tgt {
            Tgt::Fmtr(g) => (if debug { RtFn::FmtStrDbg } else { RtFn::FmtPad }, alloc::vec![g.clone(), v]),
            Tgt::Sink(w, s) => (RtFn::FmtStr, alloc::vec![w.clone(), s.clone(), v]),
        };
        self.rt(f, args, span)
    }

    /// `out` and `spec` of a formatter pointer.
    fn fmtr_parts(&mut self, g: Operand, span: Sp) -> (Operand, Operand) {
        let a = formatter_adt(self.s);
        let at = self.ty(TyKind::Adt(a, Vec::new()));
        let pt = self.ty(TyKind::RawPtr(Mutbl::Mut, at));
        let gl = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, g, pt), pt, span);
        let d = proj(&Place::local(gl), Proj::Deref);
        (Operand::Copy(proj(&d, Proj::Field(0))), Operand::Copy(proj(&d, Proj::Field(1))))
    }

    /// Formats the value at `place` (type `ty`) with Display or Debug.
    /// The fmt function's result goes to `ret` if given.
    fn fmt_value(&mut self, tgt: Tgt, place: Place, ty: TyId, debug: bool, ret: Option<Place>, span: Sp) {
        let p = self.s.p;
        let k = self.s.tcx.kind(ty).clone();
        let scalar = |b: &mut B, tgt: &Tgt| -> (Operand, Operand) {
            match tgt {
                Tgt::Sink(w, s) => (w.clone(), s.clone()),
                Tgt::Fmtr(g) => b.fmtr_parts(g.clone(), span),
            }
        };
        if let Some((pl, t)) = self.lang_fmt_place(&place, ty, span) {
            return self.fmt_value(tgt, pl, t, debug, ret, span);
        }
        let r = match k {
            // (a `&mut str` goes by `*place`, the Str arm's `&*`: the
            // runtime takes a `&str`)
            TyKind::Ref(Mutbl::Not, inner) if *self.s.tcx.kind(inner) == TyKind::Str => self.fmt_str(&tgt, Operand::Copy(place), debug, span),
            TyKind::Str => {
                let sr = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, place), p.str_ref, span);
                self.fmt_str(&tgt, Operand::Move(Place::local(sr)), debug, span)
            }
            // a bare `[T]` (`<[T] as Debug>::fmt`'s `*self`) as its fat
            // `&[T]`: a thin pointer to it would lose the length, and its
            // Debug fn would call itself
            TyKind::Slice(_) => {
                let (sr, rt) = self.shared_ref(place, ty, span);
                return self.fmt_value(tgt, Place::local(sr), rt, debug, ret, span);
            }
            // G135: core's text
            TyKind::Adt(a, _) if !debug && Some(a) == self.s.fmt_error => {
                let (w, s) = scalar(self, &tgt);
                let c = self.c_str(b"an error occurred when formatting an argument");
                self.rt(RtFn::FmtStr, alloc::vec![w, s, c], span)
            }
            // `&T` (T a parameter, maybe `?Sized`) is formatted as itself:
            // a thin pointer to the reference, the marker at `&T`, since a
            // pointer to `*x` would lose an unsized T's metadata (bug 20)
            TyKind::Ref(_, inner) if !matches!(self.s.tcx.kind(inner), TyKind::Slice(_) | TyKind::Param(_)) => {
                return self.fmt_value(tgt, proj(&place, Proj::Deref), inner, debug, ret, span);
            }
            TyKind::Int(it) => {
                let (w, s) = scalar(self, &tgt);
                let v = Operand::Copy(place);
                let (f, arg) = match it {
                    IntTy::I8 => (RtFn::FmtI8, Some(p.i32_)),
                    IntTy::I16 => (RtFn::FmtI16, Some(p.i32_)),
                    IntTy::I32 => (RtFn::FmtI32, None),
                    IntTy::Isize => (RtFn::FmtI32, Some(p.i32_)),
                    IntTy::U8 | IntTy::U16 | IntTy::Usize => (RtFn::FmtU32, Some(p.u32_)),
                    IntTy::U32 => (RtFn::FmtU32, None),
                    IntTy::I64 => (RtFn::FmtI64, None),
                    IntTy::U64 => (RtFn::FmtU64, None),
                };
                let v = match arg {
                    Some(to) => Operand::Move(Place::local(self.rv_temp(Rvalue::Cast(CastKind::IntToInt, v, to), to, span))),
                    None => v,
                };
                self.rt(f, alloc::vec![w, s, v], span)
            }
            TyKind::Bool | TyKind::Char => {
                let (w, mut s) = scalar(self, &tgt);
                let v = self.rv_temp(Rvalue::Cast(CastKind::IntToInt, Operand::Copy(place), p.u32_), p.u32_, span);
                let mut f = if k == TyKind::Bool { RtFn::FmtBool } else { RtFn::FmtChar };
                // a formatter's spec is its caller's: a char's Debug or
                // Display is the one asked for, not the spec's type (G147)
                if k == TyKind::Char && matches!(tgt, Tgt::Fmtr(_)) {
                    if debug {
                        s = self.spec_debug();
                    } else {
                        f = RtFn::FmtCharPad;
                    }
                }
                self.rt(f, alloc::vec![w, s, Operand::Move(Place::local(v))], span)
            }
            TyKind::Float(ft) => {
                let (w, s) = scalar(self, &tgt);
                let f = if ft == FloatTy::F32 { RtFn::FmtF32 } else { RtFn::FmtF64 };
                self.rt(f, alloc::vec![w, s, Operand::Copy(place)], span)
            }
            TyKind::Never => return,
            _ => {
                let g = match tgt {
                    Tgt::Fmtr(g) => g,
                    Tgt::Sink(w, s) => {
                        let a = formatter_adt(self.s);
                        let at = self.ty(TyKind::Adt(a, Vec::new()));
                        let fl = self.rv_temp(Rvalue::Aggregate(AggKind::Adt(a, 0, Vec::new()), alloc::vec![w, s]), at, span);
                        self.ptr_of(Place::local(fl), at, Mutbl::Mut, span)
                    }
                };
                // a dyn's: its vtable's fmt at a fat `&dyn` (G136; a thin
                // `rs_fmt_fn` self would lose the vtable)
                if let TyKind::Dyn(..) = k {
                    let tr = if debug { self.s.debug_trait } else { self.s.display_trait };
                    let decl = self.s.traits[tr as usize].items[0].decl;
                    let sr = self.shared_ref(place, ty, span).0;
                    let c = self.s.callee(decl, alloc::vec![ty]);
                    return self.fmt_call(c, sr, g, ret, span);
                }
                // an unsized struct (G234): its fmt at the fat `&T` (a thin
                // `rs_fmt_fn` self would lose the length); a derived Debug's
                // body inline at the place
                if matches!(k, TyKind::Adt(..)) && self.s.tcx.unsized_tail(ty).is_some() {
                    if let Some(uf) = user_fmt(self.s, ty, debug) {
                        let sr = self.shared_ref(place, ty, span).0;
                        return self.fmt_call(Callee::Fn(uf), sr, g, ret, span);
                    }
                    if debug {
                        let r = match ret {
                            Some(r) => r,
                            None => Place::local(self.temp(p.i32_, span)),
                        };
                        return self.debug_body(place, ty, g, r);
                    }
                }
                let selfp = self.ptr_of(place, ty, Mutbl::Not, span);
                match self.fmt_callee(ty, debug) {
                    Callee::Fn(df) => self.call(df, alloc::vec![selfp, g], span),
                    c => {
                        let r = self.temp(p.i32_, span);
                        self.call_into(c, alloc::vec![selfp, g], Place::local(r), false, span);
                        r
                    }
                }
            }
        };
        if let Some(ret) = ret {
            self.assign(ret, Rvalue::Use(Operand::Move(Place::local(r))), span);
        }
    }

    /// The `rs_fmt_fn` of `ty`'s Display (or Debug): its thunk, or in a
    /// generic body (`ty` mentions a `Param`) the marker at `[ty]`,
    /// resolved at instantiation.
    fn fmt_callee(&mut self, ty: TyId, debug: bool) -> Callee {
        if crate::sema::mono::has_param(&self.s.tcx, ty) {
            let m = self.s.fmt_marker(debug);
            return Callee::Generic(m, alloc::vec![ty]);
        }
        Callee::Fn(if debug { debug_fn(self.s, ty) } else { display_fn(self.s, ty) })
    }

    /// String, Vec<T> and Box<T> format as their str, `&[T]` and T
    /// (compiler-known, rsc/std/README.md): that place and type.
    fn lang_fmt_place(&mut self, place: &Place, ty: TyId, span: Sp) -> Option<(Place, TyId)> {
        let TyKind::Adt(a, _) = *self.s.tcx.kind(ty) else { return None };
        if Some(a) != self.s.lang_string && Some(a) != self.s.lang_vec && Some(a) != self.s.lang_box {
            return None;
        }
        let (pl, t) = self.deref_place(place.clone(), ty, span);
        if Some(a) == self.s.lang_vec {
            let (r, rt) = self.shared_ref(pl, t, span);
            return Some((Place::local(r), rt));
        }
        Some((pl, t))
    }

    /// The body of Debug::fmt for the value at `val` of type `ty`.
    fn debug_body(&mut self, val: Place, ty: TyId, g: Operand, ret: Place) {
        let sp = Sp::default();
        if let Some((pl, t)) = self.lang_fmt_place(&val, ty, sp) {
            return self.fmt_value(Tgt::Fmtr(g), pl, t, true, Some(ret), sp);
        }
        let p = self.s.p;
        let k = self.s.tcx.kind(ty).clone();
        let dbg_ty = self.ty(TyKind::Array(p.u32_, 8));
        match k {
            TyKind::Tuple(ts) if ts.is_empty() => {
                let s = self.c_str(b"()");
                let r = self.rt(RtFn::FmtPad, alloc::vec![g, s], sp);
                self.assign(ret, Rvalue::Use(Operand::Move(Place::local(r))), sp);
            }
            TyKind::Tuple(ts) => {
                let d = self.temp(dbg_ty, sp);
                let dp = self.ptr_of(Place::local(d), dbg_ty, Mutbl::Mut, sp);
                let dl = self.to_temp(dp, p.ptr_m, sp);
                let name = self.c_str(b"");
                self.rt(RtFn::DbgTupleBegin, alloc::vec![Operand::Copy(Place::local(dl)), g, name], sp);
                for (i, &ft) in ts.iter().enumerate() {
                    let e = self.rt(RtFn::DbgEntry, alloc::vec![Operand::Copy(Place::local(dl))], sp);
                    self.fmt_value(Tgt::Fmtr(Operand::Copy(Place::local(e))), proj(&val, Proj::Field(i as u32)), ft, true, None, sp);
                }
                let r = self.rt(RtFn::DbgEnd, alloc::vec![Operand::Copy(Place::local(dl))], sp);
                self.assign(ret, Rvalue::Use(Operand::Move(Place::local(r))), sp);
            }
            TyKind::Array(el, _) => self.debug_list(val, el, false, g, ret),
            TyKind::Ref(_, inner) if matches!(self.s.tcx.kind(inner), TyKind::Slice(_)) => {
                let TyKind::Slice(el) = *self.s.tcx.kind(inner) else { return };
                self.debug_list(proj(&val, Proj::Deref), el, true, g, ret)
            }
            TyKind::Adt(a, args) => {
                let ad = self.s.tcx.adt(a);
                if ad.kind == AdtKind::Struct {
                    self.debug_variant(val, a, &args, 0, g, ret);
                    return;
                }
                let nv = ad.variants.len();
                let isz = p.isize_;
                let d = self.rv_temp(Rvalue::Discriminant(val.clone()), isz, sp);
                let join = self.new_block();
                let mut targets = Vec::new();
                let mut bbs = Vec::new();
                for v in 0..nv {
                    let bb = self.new_block();
                    let discr = self.s.tcx.adt(a).variants[v].discr;
                    targets.push(((discr as i32) as u32 as u64, bb));
                    bbs.push(bb);
                }
                let otherwise = self.new_block();
                self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets, otherwise }, sp);
                self.cur = otherwise;
                self.term(TermKind::Unreachable, sp);
                for v in 0..nv {
                    self.cur = bbs[v];
                    self.debug_variant(proj(&val, Proj::Downcast(v as u32)), a, &args, v as u32, g.clone(), ret.clone());
                    self.goto(join, sp);
                }
                self.cur = join;
            }
            _ => self.fmt_value(Tgt::Fmtr(g), val, ty, true, Some(ret), sp),
        }
    }

    fn debug_variant(&mut self, val: Place, a: crate::ty::AdtId, args: &[TyId], v: u32, g: Operand, ret: Place) {
        let sp = Sp::default();
        let p = self.s.p;
        let dbg_ty = self.ty(TyKind::Array(p.u32_, 8));
        let vd = self.s.tcx.adt(a).variants[v as usize].clone();
        let name = self.s.name(vd.name).as_bytes().to_vec();
        let ctor = self.s.adtinfo[a.0 as usize].ctors[v as usize];
        if ctor == CtorKind::Unit {
            let (w, _) = self.fmtr_parts(g, sp);
            let s = self.c_str(&name);
            let r = self.rt(RtFn::Write, alloc::vec![w, s], sp);
            self.assign(ret, Rvalue::Use(Operand::Move(Place::local(r))), sp);
            return;
        }
        let d = self.temp(dbg_ty, sp);
        let dp = self.ptr_of(Place::local(d), dbg_ty, Mutbl::Mut, sp);
        let dl = self.to_temp(dp, p.ptr_m, sp);
        let ns = self.c_str(&name);
        let begin = if ctor == CtorKind::Named { RtFn::DbgStructBegin } else { RtFn::DbgTupleBegin };
        self.rt(begin, alloc::vec![Operand::Copy(Place::local(dl)), g, ns], sp);
        for (i, fd) in vd.fields.iter().enumerate() {
            let e = match fd.name {
                Some(n) if ctor == CtorKind::Named => {
                    let fs = self.s.name(n).as_bytes().to_vec();
                    let fsl = self.c_str(&fs);
                    self.rt(RtFn::DbgField, alloc::vec![Operand::Copy(Place::local(dl)), fsl], sp)
                }
                _ => self.rt(RtFn::DbgEntry, alloc::vec![Operand::Copy(Place::local(dl))], sp),
            };
            let ft = self.s.tcx.field_ty(a, args, v, i as u32);
            self.fmt_value(Tgt::Fmtr(Operand::Copy(Place::local(e))), proj(&val, Proj::Field(i as u32)), ft, true, None, sp);
        }
        let r = self.rt(RtFn::DbgEnd, alloc::vec![Operand::Copy(Place::local(dl))], sp);
        self.assign(ret, Rvalue::Use(Operand::Move(Place::local(r))), sp);
    }

    /// `[a, b, c]` for an array or slice place.
    fn debug_list(&mut self, val: Place, el: TyId, _slice: bool, g: Operand, ret: Place) {
        let sp = Sp::default();
        let p = self.s.p;
        let dbg_ty = self.ty(TyKind::Array(p.u32_, 8));
        let d = self.temp(dbg_ty, sp);
        let dp = self.ptr_of(Place::local(d), dbg_ty, Mutbl::Mut, sp);
        let dl = self.to_temp(dp, p.ptr_m, sp);
        self.rt(RtFn::DbgListBegin, alloc::vec![Operand::Copy(Place::local(dl)), g], sp);
        let len = self.len_of(&val, sp);
        let i = self.temp(p.usize_, sp);
        self.assign(Place::local(i), Rvalue::Use(self.c_usize(0)), sp);
        let head = self.new_block();
        let exit = self.new_block();
        self.goto(head, sp);
        self.cur = head;
        let more = self.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(i)), len), p.bool_, sp);
        let body = self.new_block();
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(more)), targets: alloc::vec![(0, exit)], otherwise: body }, sp);
        self.cur = body;
        let e = self.rt(RtFn::DbgEntry, alloc::vec![Operand::Copy(Place::local(dl))], sp);
        self.fmt_value(Tgt::Fmtr(Operand::Copy(Place::local(e))), proj(&val, Proj::Index(i)), el, true, None, sp);
        self.assign(Place::local(i), Rvalue::BinOp(BinOp::Add, Operand::Copy(Place::local(i)), self.c_usize(1)), sp);
        self.goto(head, sp);
        self.cur = exit;
        let r = self.rt(RtFn::DbgEnd, alloc::vec![Operand::Copy(Place::local(dl))], sp);
        self.assign(ret, Rvalue::Use(Operand::Move(Place::local(r))), sp);
    }

    // ------------------------------------------------------------ macros

    pub fn macro_expr(&mut self, dest: Place, e: ExprId, m: crate::syntax::ast::MacroId) {
        let mc = self.ast[m];
        let span = mc.sp;
        let p = self.s.p;
        if let MacArgs::Exprs(_) | MacArgs::Repeat(..) = mc.args {
            return self.vec_macro(dest, e, mc.args, span);
        }
        let segs = self.ast.list(self.ast[mc.path].segs);
        let name = segs.last().map(|s| s.name);
        let name: Vec<u8> = name.map(|n| self.s.sy.get(n).to_vec()).unwrap_or_default();
        let plan = self.t.fmt(m.index() as u32).cloned();
        let pre: Vec<ExprId> = match mc.args {
            MacArgs::Format { pre, .. } => self.ast.list(pre).to_vec(),
            _ => Vec::new(),
        };
        if let MacArgs::Matches(x, pat, guard) = mc.args {
            let place = if crate::sema::typeck::is_place(self.ast, x) {
                self.place_adj(x)
            } else {
                let xt = self.ety(x);
                let l = self.temp(xt, span);
                self.expr_into(Place::local(l), x);
                Place::local(l)
            };
            let no = self.new_block();
            let join = self.new_block();
            self.push_scope();
            self.refutable(pat, place, no, span);
            if let Some(g) = guard {
                self.cond(g, no);
            }
            self.pop_scope(span);
            self.assign(dest.clone(), Rvalue::Use(self.c_bool(true)), span);
            self.goto(join, span);
            self.cur = no;
            self.assign(dest, Rvalue::Use(self.c_bool(false)), span);
            self.goto(join, span);
            self.cur = join;
            return;
        }
        match &name[..] {
            b"println" | b"print" | b"eprintln" | b"eprint" => {
                let err = name.starts_with(b"e");
                let nl = name.ends_with(b"ln");
                let d = self.s.rt_data(if err { RtData::Stderr } else { RtData::Stdout });
                let w = self.c_data(d, p.ptr_m);
                let plan = plan.unwrap_or_default();
                self.write_fmt(w, &plan, nl, None, true, span);
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            b"write" | b"writeln" => {
                // `write!(f, ...)`: the formatter's sink, each piece with
                // its own spec (as `f.write_fmt(format_args!(...))`); the
                // result is `Ok(())` (sink errors are not reported, as for
                // println!)
                let Some(&dst) = pre.first() else { return };
                let plan = plan.unwrap_or_default();
                let (g, t) = self.writer_place(dst, span);
                if self.ety(e) != self.s.fmt_result {
                    return self.write_io(dest, g, t, &plan, name.ends_with(b"ln"), span);
                }
                let w = if matches!(*self.s.tcx.kind(t), TyKind::Adt(a, _) if Some(a) == self.s.lang_string) {
                    // into a String (docs/rsc-m5-format.md 3): its sink
                    self.string_sink(g, t, span)
                } else {
                    Operand::Copy(proj(&g, Proj::Field(0)))
                };
                self.write_fmt(w, &plan, name.ends_with(b"ln"), None, false, span);
                let rv = self.fmt_ok();
                self.assign(dest, rv, span);
            }
            b"format" => {
                // `format!(..)` (docs/rsc-m5-format.md 2): `String::new()`,
                // an `rs_string_sink` (`[usize; 2]`) over it, the pieces
                // written to the sink, then the String moved out
                let st = self.ety(e);
                let Some(new) = self.s.methods.iter().find(|x| Some(x.adt) == self.s.lang_string && self.s.sy.get(x.name) == b"new").and_then(|x| match x.def {
                    crate::sema::Def::Fn(f) => Some(f),
                    _ => None,
                }) else {
                    return;
                };
                // (G251: in a scope of its own: rustc's format! is a block,
                // so its arguments' temporaries drop when it ends)
                self.push_scope();
                let s = self.temp(st, span);
                let c = self.s.callee(new, Vec::new());
                self.call_into(c, Vec::new(), Place::local(s), false, span);
                let k = self.string_sink(Place::local(s), st, span);
                self.write_fmt(k, &plan.unwrap_or_default(), false, None, false, span);
                self.assign(dest, Rvalue::Use(Operand::Move(Place::local(s))), span);
                self.pop_scope(span);
            }
            b"panic" | b"unreachable" | b"todo" | b"unimplemented" => {
                let (base, sep): (&[u8], &[u8]) = match &name[..] {
                    b"panic" => (b"explicit panic", b""),
                    b"unreachable" => (b"internal error: entered unreachable code", b": "),
                    b"todo" => (b"not yet implemented", b": "),
                    _ => (b"not implemented", b": "),
                };
                self.panic_with(plan.as_ref(), base, sep, span);
            }
            b"assert" | b"debug_assert" => {
                let Some(&c) = pre.first() else { return };
                let ok = self.new_block();
                let fail = self.new_block();
                // an `if` condition: its temporaries drop before the panic
                let co = self.terminating_bool(c, span);
                self.term(TermKind::SwitchInt { discr: co, targets: alloc::vec![(0, fail)], otherwise: ok }, span);
                self.cur = fail;
                let mut msg = b"assertion failed: ".to_vec();
                msg.extend_from_slice(&stringify(self.s.lit_text(self.file, self.sp(c))));
                match plan.as_ref() {
                    Some(pl) => self.panic_fmt(pl, b"", span),
                    None => self.panic_str(&msg, span),
                }
                self.cur = ok;
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            b"assert_eq" | b"assert_ne" | b"debug_assert_eq" | b"debug_assert_ne" => {
                if pre.len() != 2 {
                    return;
                }
                let ne = name.ends_with(b"_ne");
                let (ty, tb) = (self.adjusted_ty(pre[0], self.ety(pre[0])), self.adjusted_ty(pre[1], self.ety(pre[1])));
                let la = self.arg_place(pre[0], span);
                let lb = self.arg_place(pre[1], span);
                let (oa, ob) = (Operand::Copy(la.clone()), Operand::Copy(lb.clone()));
                // another type on the right: a user `PartialEq<B> for A`
                let rv = if tb != ty { self.peq_call(false, oa, ob, ty, tb, span) } else { self.binop(crate::syntax::ast::BinOp::Eq, oa, ob, ty, span) };
                let c = self.rv_temp(rv, p.bool_, span);
                let ok = self.new_block();
                let fail = self.new_block();
                let (t0, t1) = if ne { (ok, fail) } else { (fail, ok) };
                self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, t0)], otherwise: t1 }, span);
                self.cur = fail;
                let lp = self.ptr_of(la, ty, Mutbl::Not, span);
                let rp = self.ptr_of(lb, tb, Mutbl::Not, span);
                let ff = self.s.fmt_fn_ty();
                let dbg = |b: &mut Self, t: TyId| {
                    let kind = match b.fmt_callee(t, true) {
                        Callee::Generic(m, a) => ConstKind::GenericFnAddr(m, a),
                        Callee::Fn(df) => ConstKind::FnAddr(df),
                        _ => ConstKind::Zst,
                    };
                    Operand::Const(Const { ty: ff, kind })
                };
                let dfo = dbg(self, ty);
                let dfb = dbg(self, tb);
                match plan.as_ref() {
                    None => {
                        let loc = self.loc(span);
                        let op = self.c_int(p.u32_, ne as u64);
                        self.rt(RtFn::PanicAssert, alloc::vec![op, lp, dfo, rp, dfb, loc], span);
                    }
                    Some(pl) => {
                        let loc = self.loc(span);
                        let w = self.rt(RtFn::PanicBegin, alloc::vec![loc], span);
                        let wo = Operand::Copy(Place::local(w));
                        let head: &[u8] = if ne { b"assertion `left != right` failed: " } else { b"assertion `left == right` failed: " };
                        let hs = self.c_str(head);
                        self.rt(RtFn::Write, alloc::vec![wo.clone(), hs], span);
                        self.write_fmt(wo, pl, false, None, false, span);
                        self.rt(RtFn::PanicAssertEnd, alloc::vec![lp, dfo, rp, dfb], span);
                    }
                }
                self.cur = ok;
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            _ => {
                let _ = e;
            }
        }
    }

    /// `write!(w, ..)` into an io::Write W at `g` (contract 3.5.3): `a =
    /// FmtAdapter::new(&mut *w)`, the pieces into the sink `(sink_write::<
    /// FmtAdapter<W>>, &mut a)` (each its write_str), then `a.finish(r)`.
    /// The first piece that fails ends it with `Err(fmt::Error)`, as
    /// rustc's write_fmt.
    fn write_io(&mut self, dest: Place, g: Place, t: TyId, plan: &FmtPlan, nl: bool, span: Sp) {
        let p = self.s.p;
        let (Some(new), Some(fin), Some(a), Some(sw)) = (self.s.adapter_fn(b"new"), self.s.adapter_fn(b"finish"), self.s.io_lang[1], self.s.io_lang[2]) else { return };
        let at = self.ty(TyKind::Adt(AdtId(a), alloc::vec![t]));
        let wt = self.ty(TyKind::Ref(Mutbl::Mut, t));
        let wr = self.rv_temp(Rvalue::Ref(BorrowKind::Mut, g), wt, span);
        let ad = self.temp(at, span);
        let c = self.s.callee(new, alloc::vec![t]);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(wr))], Place::local(ad), false, span);
        let kind = match self.s.callee(FnId(sw), alloc::vec![at]) {
            Callee::Fn(f) => ConstKind::FnAddr(f),
            Callee::Generic(f, x) | Callee::Trait(f, x) => ConstKind::GenericFnAddr(f, x),
            Callee::Ptr(_) | Callee::Virtual(..) => ConstKind::Zst,
        };
        let ft = self.fn_ptr_ty(FnId(sw), &[at]);
        let f = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Const(Const { ty: ft, kind }), p.ptr_c), p.ptr_c, span);
        let ap = self.ty(TyKind::RawPtr(Mutbl::Mut, at));
        let r = self.ptr_of(Place::local(ad), at, Mutbl::Mut, span);
        let r = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, r, ap), ap, span);
        let kt = self.ty(TyKind::Tuple(alloc::vec![p.ptr_c, ap]));
        let k = self.rv_temp(Rvalue::Aggregate(AggKind::Tuple, alloc::vec![Operand::Move(Place::local(f)), Operand::Move(Place::local(r))]), kt, span);
        let w = match self.ptr_of(Place::local(k), kt, Mutbl::Mut, span) {
            Operand::Move(q) => Operand::Copy(q),
            o => o,
        };
        let (fail, join) = (self.new_block(), self.new_block());
        self.write_fmt(w, plan, nl, Some(fail), false, span);
        let r = self.temp(self.s.fmt_result, span);
        let ok = self.fmt_ok();
        self.assign(Place::local(r), ok, span);
        self.goto(join, span);
        // Err(fmt::Error): finish returns the io error, or panics
        self.cur = fail;
        let Rvalue::Aggregate(AggKind::Adt(res, _, ta), _) = self.fmt_ok() else { return };
        let ea = self.s.fmt_error.expect("std");
        let e = Rvalue::Aggregate(AggKind::Adt(ea, 0, Vec::new()), Vec::new());
        let e = self.rv_temp(e, ta[1], span);
        self.assign(Place::local(r), Rvalue::Aggregate(AggKind::Adt(res, 1, ta), alloc::vec![Operand::Move(Place::local(e))]), span);
        self.goto(join, span);
        self.cur = join;
        let c = self.s.callee(fin, alloc::vec![t]);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(ad)), Operand::Move(Place::local(r))], dest, false, span);
    }

    /// The panic location of `span`; in a `#[track_caller]` fn, its
    /// caller's.
    pub fn loc(&mut self, span: Sp) -> Operand {
        if let Some(l) = self.caller_loc {
            return Operand::Copy(Place::local(l));
        }
        let d = self.s.loc_data(self.file, span.lo);
        self.c_data(d, self.s.p.ptr_c)
    }

    /// The panic of a failed check `msg` (an Assert's), at `loc`.
    pub fn panic_check(&mut self, msg: AssertKind, span: Sp) {
        let loc = self.loc(span);
        let kind = |k: u32| Operand::Const(Const { ty: self.s.p.u32_, kind: ConstKind::Int(k as u64) });
        match msg {
            AssertKind::Bounds { len, index } => {
                self.rt(RtFn::PanicBounds, alloc::vec![index, len, loc], span);
            }
            m => {
                // rsrt.h's RS_OV_* kinds
                let k = match m {
                    AssertKind::Overflow(op) => match op {
                        BinOp::Add => 0,
                        BinOp::Sub => 1,
                        BinOp::Mul => 2,
                        BinOp::Shl => 4,
                        BinOp::Shr => 5,
                        BinOp::Div => 6,
                        _ => 7,
                    },
                    AssertKind::OverflowNeg => 3,
                    AssertKind::DivByZero => 8,
                    _ => 9,
                };
                let k = kind(k);
                self.rt(RtFn::PanicOverflow, alloc::vec![k, loc], span);
            }
        }
    }

    fn panic_str(&mut self, msg: &[u8], span: Sp) {
        let s = self.c_str(msg);
        let loc = self.loc(span);
        self.rt(RtFn::PanicStr, alloc::vec![s, loc], span);
    }

    /// A panic with a formatted message after `prefix`.
    fn panic_fmt(&mut self, plan: &FmtPlan, prefix: &[u8], span: Sp) {
        let loc = self.loc(span);
        let w = self.rt(RtFn::PanicBegin, alloc::vec![loc], span);
        let wo = Operand::Copy(Place::local(w));
        if !prefix.is_empty() {
            let s = self.c_str(prefix);
            self.rt(RtFn::Write, alloc::vec![wo.clone(), s], span);
        }
        self.write_fmt(wo, plan, false, None, false, span);
        self.rt(RtFn::PanicEnd, Vec::new(), span);
    }

    fn panic_with(&mut self, plan: Option<&FmtPlan>, base: &[u8], sep: &[u8], span: Sp) {
        match plan {
            None => self.panic_str(base, span),
            Some(pl) => {
                // a literal message needs no formatting
                if pl.pieces.iter().all(|x| matches!(x, FPiece::Lit(_))) {
                    let mut msg = Vec::new();
                    if !sep.is_empty() {
                        msg.extend_from_slice(base);
                        msg.extend_from_slice(sep);
                    }
                    for x in pl.pieces.iter() {
                        if let FPiece::Lit(b) = x {
                            msg.extend_from_slice(b);
                        }
                    }
                    self.panic_str(&msg, span);
                } else {
                    let mut prefix = Vec::new();
                    if !sep.is_empty() {
                        prefix.extend_from_slice(base);
                        prefix.extend_from_slice(sep);
                    }
                    self.panic_fmt(pl, &prefix, span);
                }
            }
        }
    }

    /// A place holding the value of format argument `x`.
    fn arg_place(&mut self, x: ExprId, span: Sp) -> Place {
        if crate::sema::typeck::is_place(self.ast, x) && self.t.adj(x) == Adjust::default() {
            return self.place(x);
        }
        let ty = self.adjusted_ty(x, self.ety(x));
        let l = self.temp(ty, span);
        self.expr_into(Place::local(l), x);
        // (G251: dropped before the temporaries made computing it, as
        // rustc's: a `Ref` guard before its RefCell temporary)
        self.initialized(l);
        Place::local(l)
    }

    /// The pieces of `plan` to sink `w`; `nl` appends a newline.
    /// The pieces of `plan` into sink `w`; with `stop`, to that block at
    /// the first piece that fails (an io write!'s fmt::Error).
    /// `lock`: print!'s (G244): rs_out_lock once the arguments are
    /// evaluated (as rustc's stdout lock), rs_out_unlock after the pieces.
    fn write_fmt(&mut self, w: Operand, plan: &FmtPlan, nl: bool, stop: Option<Bb>, lock: bool, span: Sp) {
        let mut places: Vec<Place> = Vec::new();
        let mut tys: Vec<TyId> = Vec::new();
        // rustc's format_args borrows each argument as it is evaluated, so
        // a later argument's code (`q.pop()`) can't take an earlier one
        // mutably (E0502): before an argument with code, the non-scalar
        // ones before it are borrowed here, and the borrows held to the end
        // (a FakeRead). Not a scalar: its borrow would make it address-taken.
        let (mut held, mut nb) = (Vec::new(), 0);
        for a in plan.args.iter() {
            match *a {
                crate::sema::typeck::FmtSrc::Expr(x) => {
                    if !crate::sema::typeck::is_place(self.ast, x) {
                        for k in nb..places.len() {
                            if matches!(self.s.tcx.kind(tys[k]), TyKind::Adt(..) | TyKind::Tuple(_) | TyKind::Array(..)) {
                                held.push(self.shared_ref(places[k].clone(), tys[k], span).0);
                            }
                        }
                        nb = places.len();
                    }
                    tys.push(self.adjusted_ty(x, self.ety(x)));
                    places.push(self.arg_place(x, span));
                }
                crate::sema::typeck::FmtSrc::Var(v) => {
                    tys.push(self.t.vars[v as usize].ty);
                    places.push(self.var_place(v, span));
                }
                crate::sema::typeck::FmtSrc::Const(c) if self.is_static(c) => {
                    tys.push(self.s.consts[c.0 as usize].ty);
                    places.push(self.static_place(c, span));
                }
                crate::sema::typeck::FmtSrc::Const(c) => {
                    let ty = self.s.consts[c.0 as usize].ty;
                    let l = self.temp(ty, span);
                    let op = self.const_operand(c, ty, span);
                    self.assign(Place::local(l), Rvalue::Use(op), span);
                    tys.push(ty);
                    places.push(Place::local(l));
                }
            }
        }
        let mut pieces = plan.pieces.clone();
        if nl {
            match pieces.last_mut() {
                Some(FPiece::Lit(b)) => b.push(b'\n'),
                _ => pieces.push(FPiece::Lit(alloc::vec![b'\n'])),
            }
        }
        let st = stop.map(|_| self.temp(self.s.p.i32_, span));
        if lock {
            self.rt(RtFn::OutLock, Vec::new(), span);
        }
        for pc in pieces.iter() {
            match pc {
                FPiece::Lit(b) => {
                    let s = self.c_str(b);
                    let r = self.rt(RtFn::Write, alloc::vec![w.clone(), s], span);
                    if let Some(t) = st {
                        self.assign(Place::local(t), Rvalue::Use(Operand::Move(Place::local(r))), span);
                    }
                }
                FPiece::Arg { arg, spec, width, prec } => {
                    let wp = width.map(|i| places[i as usize].clone());
                    let pp = prec.map(|i| places[i as usize].clone());
                    let so = self.spec_operand(spec, wp, pp, span);
                    let i = *arg as usize;
                    self.fmt_value(Tgt::Sink(w.clone(), so), places[i].clone(), tys[i], spec.ty == b'?', st.map(Place::local), span);
                }
            }
            if let (Some(t), Some(bb)) = (st, stop) {
                let next = self.new_block();
                self.term(TermKind::SwitchInt { discr: Operand::Copy(Place::local(t)), targets: alloc::vec![(0, next)], otherwise: bb }, span);
                self.cur = next;
            }
        }
        if lock {
            self.rt(RtFn::OutUnlock, Vec::new(), span);
        }
        // G194: rustc's format_args borrows every argument until the call,
        // so a loan an argument holds (`x` of `let x = &mut v`) is live while
        // a later argument reads its place: borrowck's use of each, no code
        for pl in places {
            self.stmt(StmtKind_::FakeRead(pl), span);
        }
        for l in held {
            self.stmt(StmtKind_::FakeRead(Place::local(l)), span);
        }
    }

    fn spec_operand(&mut self, spec: &Spec, width: Option<Place>, prec: Option<Place>, span: Sp) -> Operand {
        let p = self.s.p;
        if width.is_some() || prec.is_some() {
            let a = spec_adt(self.s);
            let at = self.ty(TyKind::Adt(a, Vec::new()));
            let cnt = |b: &mut B, c: Count, pl: Option<Place>| -> Operand {
                match (c, pl) {
                    (_, Some(pl)) => {
                        let l = b.rv_temp(Rvalue::Cast(CastKind::IntToInt, Operand::Copy(pl), p.u32_), p.u32_, span);
                        Operand::Move(Place::local(l))
                    }
                    (Count::Is(n), None) => b.c_int(p.u32_, n as u64),
                    _ => b.c_int(p.u32_, 0),
                }
            };
            let wo = cnt(self, spec.width, width);
            let po = cnt(self, spec.prec, prec);
            let ops = alloc::vec![
                self.c_int(p.u32_, spec.fill as u64),
                wo,
                po,
                self.c_int(p.u8_, spec.flags as u64),
                self.c_int(p.u8_, spec.align as u64),
                self.c_int(p.u8_, spec.ty as u64),
                self.c_int(p.u8_, 0),
            ];
            let l = self.rv_temp(Rvalue::Aggregate(AggKind::Adt(a, 0, Vec::new()), ops), at, span);
            return self.ptr_of(Place::local(l), at, Mutbl::Not, span);
        }
        if spec.is_plain() {
            let d = self.s.rt_data(if spec.ty == b'?' { RtData::SpecDebug } else { RtData::SpecDisplay });
            return self.c_data(d, p.ptr_c);
        }
        let num = |c: Count| match c {
            Count::Is(n) => n,
            _ => 0,
        };
        let def = DataDef::Spec {
            fill: spec.fill,
            width: num(spec.width),
            precision: num(spec.prec),
            flags: spec.flags & !(if spec.width == Count::None { F_WIDTH } else { 0 }) & !(if spec.prec == Count::None { F_PREC } else { 0 }),
            align: spec.align,
            ty: spec.ty,
        };
        let d = self.s.spec_data(def);
        self.c_data(d, p.ptr_c)
    }
}

/// `stringify!` of an expression's source, roughly: runs of whitespace
/// become one space.
fn stringify(src: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut ws = false;
    for &c in src {
        if matches!(c, b' ' | b'\t' | b'\n' | b'\r') {
            ws = true;
            continue;
        }
        if ws && !out.is_empty() {
            out.push(b' ');
        }
        ws = false;
        out.push(c);
    }
    out
}

use crate::ty::IntTy;
