//! Pass 1: items. Defines every item's name in its module or block scope,
//! resolves `use`, then resolves the headers (ADT fields, function
//! signatures, const types, impl blocks) into `Tcx`. The same code runs on
//! the items of a block when type checking reaches it, against that body's
//! arena.

use alloc::string::String;
use alloc::vec::Vec;

use super::infer::Infer;
use super::*;
use crate::diag::FileId;
use crate::syntax::ast::{
    self, Ast, AttrKind, Body as AstBody, GenericArg, GenericArgs, ItemId, ItemKind, Meta, Mutability, PatKind,
    PathId, SelfKind as AstSelf, UseKind, UseTreeId, VariantData,
};
use crate::syntax::intern::sym;
use super::traits::{alias_arity, Bound, ImplInfo, TraitInfo, TraitItem, ALIAS, COPY, HOLE, OPAQUE};

/// `Sized`, as `trait_ref` names it (implied, so ignored).
const SIZED: u32 = u32::MAX - 1;
use crate::ty::{AdtDef, AdtKind, FieldDef, FnDef, FnKind, VariantDef};

/// A fn header waiting for every name to be defined.
struct PendFn {
    it: ItemId,
    f: FnId,
    sc: ScopeId,
    self_ty: Option<TyId>,
    /// The index of its impl's lifetimes in `impl_lts`, if any.
    il: Option<u32>,
    /// Its impl's (or trait's) type parameters: count, Copy bits.
    ig: (u32, u64),
    /// Its impl's (or trait's) bounds.
    bounds: Vec<Bound>,
    /// A trait method declaration (a body is optional).
    decl: bool,
}

/// Headers waiting for every name to be defined.
#[derive(Default)]
pub struct Pending {
    fns: Vec<PendFn>,
    traits: Vec<(ItemId, u32, ScopeId, String)>,
    /// Impl methods to check against their trait's declarations: (method,
    /// declaration, the declaration's arguments: [Self, trait args], the
    /// impl's parameter count).
    sig_checks: Vec<(FnId, FnId, Vec<TyId>, u32)>,
    /// Trait impls with associated types from supertraits to fill: (impl,
    /// its scope).
    inherit: Vec<(usize, ScopeId)>,
    impl_lts: Vec<ImplLts>,
    adts: Vec<(ItemId, AdtId, ScopeId)>,
    consts: Vec<(ItemId, ConstId, ScopeId, Option<TyId>)>,
    /// G82: associated consts' fns, typed once their consts are: (fn, const,
    /// for an impl's copy of a default: (the default, [Self, trait args])).
    const_fns: Vec<(FnId, ConstId, Option<(ConstId, Vec<TyId>)>)>,
    uses: Vec<(UseTreeId, ScopeId)>,
    impls: Vec<(ItemId, ScopeId, String)>,
}

/// The lifetimes of `impl<'a> S<'a>`, which its methods number first:
/// the named ones, then the elided ones of the self type (`impl S<'_>`),
/// filled in `names` by `ANON_LT`.
pub struct ImplLts {
    names: Vec<Sym>,
    bounds: Vec<(u32, u32)>,
    /// Its type parameters' `T: 'a` bounds (SigRegions::param_bounds).
    tbounds: Vec<(u32, u32)>,
    /// The region slots of the self type, for `self` and `Self`.
    self_slots: Vec<u32>,
    /// A trait impl's associated types as written (`type Item = &'a T`),
    /// for `Self::Item` in its methods' signatures (G100).
    assoc: Vec<(Sym, ast::TyId)>,
}

/// How `lt_slot` resolves an elided lifetime.
#[derive(Clone, Copy)]
enum LtMode {
    /// a parameter (or an impl's self type): a fresh lifetime
    Input,
    /// the return type: this one (Err(true): no input lifetimes, Err(false): several)
    Output(Result<u32, bool>),
    /// a struct or enum field: E0106
    Field,
    /// a `let` annotation: u32::MAX (no constraint)
    Ascribe,
}

/// The region slots of a signature or field types, as they are walked.
struct Lts<'n> {
    names: &'n [Sym],
    count: u32,
    refs: Vec<u32>,
    /// the lifetimes of the parameters, for elision
    inputs: Vec<u32>,
    mode: LtMode,
    self_slots: &'n [u32],
    /// the impl's associated types as written (ImplLts::assoc)
    assoc: &'n [(Sym, ast::TyId)],
    /// where the types' paths resolve (a type alias's arguments)
    scope: Option<ScopeId>,
}

pub fn mutbl(m: Mutability) -> Mutbl {
    match m {
        Mutability::Not => Mutbl::Not,
        Mutability::Mut => Mutbl::Mut,
    }
}

impl Sema {
    pub fn collect_crate(&mut self, ast: &Ast, pf: &crate::syntax::ParsedFile) {
        let root_scope = if self.std_lib.is_some() {
            // std imported: the prelude (0) and the empty root (1) came with it
            self.mods[0].file = pf.file;
            ScopeId(1)
        } else {
            match self.std_from_source(ast, pf) {
                Some(sc) => sc,
                None => return,
            }
        };
        // `#![allow(overflowing_literals)]`, last in its list (the only lint
        // level rsc reads; an item's or block's `allow` is not, nor another
        // spelling: a known divergence)
        self.allow_lit_overflow = ast.list(pf.attrs).iter().any(|a| {
            let t = self.lit_text(pf.file, a.sp);
            t.starts_with(b"#![allow(") && t.ends_with(b"overflowing_literals)]")
        });
        let mut pend = Pending::default();
        let items: Vec<ItemId> = ast.list(pf.items).to_vec();
        let a0 = self.tcx.adts.len();
        let c0 = self.consts.len();
        self.define_items(ast, &items, root_scope, "", pf.file, false, &mut pend);
        self.finish_items(ast, &mut pend);
        // (until std has std::iter: a unit test's own stand-ins)
        #[cfg(test)]
        {
            if self.iter_lang[0].is_none() {
                self.bind_iter_lang(root_scope);
            }
            let io = self.sy.intern(b"io");
            if let (None, Some(Def::Mod(m))) = (self.io_lang[0], self.lookup_in(root_scope, io, Ns::Type)) {
                self.bind_io_lang(self.mods[m.0 as usize].scope);
            }
        }
        self.check_derives(a0);
        self.eval_new_consts(c0, true);
        // fn main
        let main = self.sy.intern(b"main");
        match self.lookup_in(root_scope, main, Ns::Value) {
            Some(Def::Fn(f)) if !self.opts.lib => self.tcx.lang.main = Some(f),
            _ if self.opts.lib => {}
            _ => self.error(pf.file, Sp::default(), Some("E0601"), String::from("`main` function not found in crate")),
        }
    }

    /// std from the embedded source (host only: `-Z std=source`, `-Z
    /// build-std` and the tests): the prelude, the crate's root scope and
    /// std's items.
    #[cfg(not(feature = "board"))]
    fn std_from_source(&mut self, ast: &Ast, pf: &crate::syntax::ParsedFile) -> Option<ScopeId> {
        self.init_prelude();
        let root_scope = self.new_scope(None, ModId(0));
        self.mods.push(ModInfo { scope: root_scope, parent: None, path: String::new(), file: pf.file });
        self.init_std(ast);
        Some(root_scope)
    }

    /// The board's std is always std.rmeta's (the driver's open_std names
    /// a missing RUNTIME/std.rmeta), so the embedded std's collection is
    /// not in its build.
    #[cfg(feature = "board")]
    fn std_from_source(&mut self, _: &Ast, pf: &crate::syntax::ParsedFile) -> Option<ScopeId> {
        self.error(pf.file, Sp::default(), None, String::from("std.rmeta: not imported"));
        None
    }

    /// Option, Result and the primitive types, in the prelude scope.
    #[cfg(not(feature = "board"))]
    fn init_prelude(&mut self) {
        let pre = self.new_scope(None, ModId(0));
        self.prelude = pre;
        let f = FileId(0);
        let p = self.p;
        let prims: [(&[u8], TyId); 17] = [
            (b"bool", p.bool_),
            (b"char", p.char_),
            (b"str", p.str_),
            (b"i8", p.i8_),
            (b"i16", p.i16_),
            (b"i32", p.i32_),
            (b"i64", p.i64_),
            (b"isize", p.isize_),
            (b"u8", p.u8_),
            (b"u16", p.u16_),
            (b"u32", p.u32_),
            (b"u64", p.u64_),
            (b"usize", p.usize_),
            (b"f32", p.f32_),
            (b"f64", p.f64_),
            (b"i128", p.never),
            (b"u128", p.never),
        ];
        for (n, t) in prims.iter() {
            if *t == p.never {
                continue; // i128/u128: not in the subset; "cannot find type"
            }
            let s = self.sy.intern(n);
            self.define(pre, s, Ns::Type, Def::Prim(*t), f, Sp::default());
        }
        // Option, Result and the rest come from std-lite's prelude
    }

    /// The part of the standard library rsc has as items: `std` (and
    /// `core`, the same module) with `fmt::{Display, Debug, Formatter,
    /// Result, Error}` and `process::exit`. Everything else under `std` is
    /// "not supported".
    #[cfg(not(feature = "board"))]
    fn init_std(&mut self, ast: &Ast) {
        let f = FileId(0);
        let sp = Sp::default();
        let pre = self.prelude;
        let new_mod = |s: &mut Sema, parent: Option<ModId>| -> (ModId, ScopeId) {
            let sc = s.new_scope(None, ModId(s.mods.len() as u32));
            s.mods.push(ModInfo { scope: sc, parent, path: String::from("std."), file: FileId(0) });
            let m = ModId(s.mods.len() as u32 - 1);
            s.std_mods.push(m);
            (m, sc)
        };
        let (std_m, std_sc) = new_mod(self, None);
        // std-lite's files: `std::NAME` (their headers are finished below,
        // once the compiler's own parts of std are in)
        let mut pend = Pending::default();
        let std_src = self.std_src.clone();
        let mut intr_sc = None;
        // std::fmt: the compiler's (Formatter, Display, ..) and its source
        // (stdsrc::FMT: Write) in one module
        let (fmt_m, fmt_sc) = new_mod(self, Some(std_m));
        for &(n, items, file) in std_src.iter() {
            let (m, sc) = if n == "fmt" { (fmt_m, fmt_sc) } else { new_mod(self, Some(std_m)) };
            if n == "intrinsics" {
                intr_sc = Some(sc);
            }
            let path = cat(&["std.", n, "."]);
            self.mods[m.0 as usize].path = path.clone();
            self.mods[m.0 as usize].file = file;
            let name = self.sy.intern(n.as_bytes());
            self.define(std_sc, name, Ns::Type, Def::Mod(m), f, sp);
            let items: Vec<ItemId> = ast.list(items).to_vec();
            self.define_items(ast, &items, sc, &path, file, false, &mut pend);
            if n == "prelude" {
                self.std_prelude = Some(sc);
            }
        }
        // the lang items std-lite declares
        let item = |s: &mut Sema, m: &[u8], n: &[u8], ns: Ns| -> Option<Def> {
            let (m, n) = (s.sy.intern(m), s.sy.intern(n));
            match s.lookup_in(std_sc, m, Ns::Type)? {
                Def::Mod(m) => s.lookup_in(s.mods[m.0 as usize].scope, n, ns),
                _ => None,
            }
        };
        for (m, n) in [(&b"boxed"[..], &b"Box"[..]), (b"vec", b"Vec"), (b"string", b"String"), (b"rc", b"Rc")] {
            if let Some(Def::Adt(a)) = item(self, m, n, Ns::Type) {
                match m {
                    b"boxed" => {
                        self.lang_box = Some(a);
                        self.tcx.lang.boxed = Some(a);
                    }
                    b"vec" => {
                        self.lang_vec = Some(a);
                        self.tcx.lang.vec = Some(a);
                    }
                    b"rc" => self.tcx.lang.rc = Some(a),
                    _ => self.lang_string = Some(a),
                }
            }
        }
        for (m, n) in [(&b"option"[..], &b"Option"[..]), (b"result", b"Result")] {
            let Some(Def::Adt(a)) = item(self, m, n, Ns::Type) else { panic!("std-lite: no {}", core::str::from_utf8(n).unwrap_or("?")) };
            if m == b"option" {
                self.tcx.lang.option = Some(a);
            } else {
                self.tcx.lang.result = Some(a);
            }
        }
        let (proc_m, proc_sc) = new_mod(self, Some(std_m));
        for n in [&b"std"[..], b"core"] {
            let s = self.sy.intern(n);
            self.define(pre, s, Ns::Type, Def::Mod(std_m), f, sp);
        }
        let s = self.sy.intern(b"process");
        self.define(std_sc, s, Ns::Type, Def::Mod(proc_m), f, sp);
        let s = self.sy.intern(b"exit");
        self.define(proc_sc, s, Ns::Value, Def::Exit, f, sp);
        // fmt
        let p = self.p;
        let fa = self.synthetic_struct(b"Formatter", &[(b"out", p.ptr_m), (b"spec", p.ptr_c)]);
        self.formatter = Some(fa);
        let s = self.sy.intern(b"Formatter");
        self.define(fmt_sc, s, Ns::Type, Def::Adt(fa), f, sp);
        let ea = self.synthetic_struct(b"Error", &[]);
        self.adtinfo[ea.0 as usize].derive_debug = true;
        self.adtinfo[ea.0 as usize].derive_eq = true;
        self.adtinfo[ea.0 as usize].ctors[0] = CtorKind::Unit;
        self.fmt_error = Some(ea);
        let s = self.sy.intern(b"Error");
        self.define(fmt_sc, s, Ns::Type, Def::Adt(ea), f, sp);
        self.define(fmt_sc, s, Ns::Value, Def::Variant(ea, 0), f, sp);
        let et = self.ty(TyKind::Adt(ea, Vec::new()));
        let res = self.tcx.lang.result.expect("prelude first");
        let rt = self.ty(TyKind::Adt(res, alloc::vec![p.unit, et]));
        self.fmt_result = rt;
        let s = self.sy.intern(b"Result");
        self.define(fmt_sc, s, Ns::Type, Def::TyAlias(rt), f, sp);
        // `trait Display { fn fmt(&self, f: &mut Formatter) -> Result; }`, Debug
        let ft = self.ty(TyKind::Adt(fa, Vec::new()));
        let fmt = self.sy.intern(b"fmt");
        let fsym = self.sy.intern(b"f");
        for (n, w) in [("Display", FmtTrait::Display), ("Debug", FmtTrait::Debug)] {
            let name = self.sy.intern(n.as_bytes());
            let t = self.traits.len() as u32;
            self.traits.push(TraitInfo { name, generics: 0, items: Vec::new(), supers: Vec::new(), fmt: Some(w), self_defaults: 0, declared: 0, assoc: Vec::new(), own_assoc: 0, file: f, sp });
            self.define(fmt_sc, name, Ns::Type, Def::Trait(t), f, sp);
            let self_t = self.ty(TyKind::Param(0));
            let params = alloc::vec![self.ty(TyKind::Ref(Mutbl::Not, self_t)), self.ty(TyKind::Ref(Mutbl::Mut, ft))];
            let ret = rt;
            let symbol = self.unique_symbol(&cat(&["rs.std.fmt.", n, ".fmt"]));
            let regions = super::rt::fresh_regions(&self.tcx, &params, ret);
            self.tcx.fns.push(FnDef { name: fmt, symbol, kind: FnKind::Local, params, ret, diverges: false, regions, span: sp, file: f, generics: 1, copy_params: 0, instance_of: None });
            let pinfo = [ParamInfo { name: Some(sym::SELF_LOWER), mutable: false, sp }, ParamInfo { name: Some(fsym), mutable: false, sp }];
            let bounds = alloc::vec![Bound { ty: self_t, tr: t, args: Vec::new() }];
            self.fninfo.push(FnInfo { src: FnSrc::User, body: None, file: f, scope: fmt_sc, params: pinfo.to_vec(), self_ty: Some(self_t), lts: None, parent_generics: 1, bounds });
            let decl = FnId(self.tcx.fns.len() as u32 - 1);
            self.traits[t as usize].items.push(TraitItem { name: fmt, decl, has_default: false, self_kind: SelfKind::Ref, sized: false });
            self.trait_decls.insert(decl, (t, 0));
            match w {
                FmtTrait::Display => self.display_trait = t,
                FmtTrait::Debug => self.debug_trait = t,
            }
        }
        // `trait Drop { fn drop(&mut self); }` (std::ops, and the prelude)
        // and `fn drop<T>(_x: T)` (std::mem, and the prelude)
        // (std::ops is a compiler-bound module: Deref, Index, ..)
        let s = self.sy.intern(b"ops");
        let ops_sc = match self.lookup_in(std_sc, s, Ns::Type) {
            Some(Def::Mod(m)) => self.mods[m.0 as usize].scope,
            _ => {
                let (ops_m, ops_sc) = new_mod(self, Some(std_m));
                self.define(std_sc, s, Ns::Type, Def::Mod(ops_m), f, sp);
                ops_sc
            }
        };
        let dname = self.sy.intern(b"Drop");
        let dropn = self.sy.intern(b"drop");
        let t = self.traits.len() as u32;
        self.traits.push(TraitInfo { name: dname, generics: 0, items: Vec::new(), supers: Vec::new(), fmt: None, self_defaults: 0, declared: 0, assoc: Vec::new(), own_assoc: 0, file: f, sp });
        self.drop_trait = t;
        for sc in [ops_sc, pre] {
            self.define(sc, dname, Ns::Type, Def::Trait(t), f, sp);
        }
        let self_t = self.ty(TyKind::Param(0));
        let params = alloc::vec![self.ty(TyKind::Ref(Mutbl::Mut, self_t))];
        let unit = p.unit;
        let symbol = self.unique_symbol("rs.std.ops.Drop.drop");
        let regions = super::rt::fresh_regions(&self.tcx, &params, unit);
        self.tcx.fns.push(FnDef { name: dropn, symbol, kind: FnKind::Local, params, ret: unit, diverges: false, regions, span: sp, file: f, generics: 1, copy_params: 0, instance_of: None });
        let pinfo = alloc::vec![ParamInfo { name: Some(sym::SELF_LOWER), mutable: false, sp }];
        let bounds = alloc::vec![Bound { ty: self_t, tr: t, args: Vec::new() }];
        self.fninfo.push(FnInfo { src: FnSrc::User, body: None, file: f, scope: ops_sc, params: pinfo, self_ty: Some(self_t), lts: None, parent_generics: 1, bounds });
        let decl = FnId(self.tcx.fns.len() as u32 - 1);
        self.traits[t as usize].items.push(TraitItem { name: dropn, decl, has_default: false, self_kind: SelfKind::RefMut, sized: false });
        self.trait_decls.insert(decl, (t, 0));
        // the compiler-bound traits, in the prelude (std-lite's own
        // headers name them too: `impl Clone for String`)
        for (m, n) in [(&b"clone"[..], &b"Clone"[..]), (b"cmp", b"PartialEq"), (b"cmp", b"Eq"), (b"cmp", b"PartialOrd"), (b"cmp", b"Ord"), (b"default", b"Default"), (b"convert", b"From"), (b"convert", b"Into"), (b"ops", b"Fn"), (b"ops", b"FnMut"), (b"ops", b"FnOnce")] {
            if let Some(Def::Trait(t)) = item(self, m, n, Ns::Type) {
                match n {
                    // (declared FnOnce, FnMut, Fn: `fn_kind`)
                    b"FnOnce" => self.fn_traits = Some(t),
                    b"Fn" | b"FnMut" => {}
                    b"Clone" => self.clone_trait = Some(t),
                    b"Default" => self.default_trait = Some(t),
                    b"From" => self.from_trait = Some(t),
                    b"Into" => self.into_trait = Some(t),
                    b"PartialEq" => self.peq_trait = Some(t),
                    b"Eq" => self.eq_trait = Some(t),
                    b"PartialOrd" => self.pord_trait = Some(t),
                    _ => self.ord_trait = Some(t),
                }
                let s = self.sy.intern(n);
                self.define(pre, s, Ns::Type, Def::Trait(t), f, sp);
            }
        }
        // std-lite's headers, then its prelude in every crate's
        self.finish_items(ast, &mut pend);
        // std::intrinsics: lowered in place, never checked
        if let Some(sc) = intr_sc {
            let names = self.scopes.names(sc).clone();
            for (n, _, d) in names {
                if let Def::Fn(fid) = d {
                    if let Some(k) = super::stdsrc::intr_of(self.sy.str(n).as_bytes()) {
                        self.lazy.remove(&fid);
                        self.fninfo[fid.0 as usize].src = FnSrc::Intrinsic(k);
                        self.fninfo[fid.0 as usize].body = None;
                    }
                }
            }
        }
        let pn = self.sy.intern(b"prelude");
        if let Some(Def::Mod(pm)) = self.lookup_in(std_sc, pn, Ns::Type) {
            let names = self.scopes.names(self.mods[pm.0 as usize].scope).clone();
            for (n, ns, d) in names {
                if self.lookup_in(pre, n, ns).is_none() {
                    self.define(pre, n, ns, d, f, sp);
                }
            }
        }
        if let Some(Def::Adt(a)) = item(self, b"cmp", b"Ordering", Ns::Type) {
            self.ordering = Some(a);
        }
        // (Sema::ops_traits' order; then the operators', from Add on)
        let ops = b"Deref DerefMut Index IndexMut Add Sub Mul Div Rem Neg Not AddAssign SubAssign MulAssign DivAssign RemAssign BitXor BitAnd BitOr Shl Shr BitXorAssign BitAndAssign BitOrAssign ShlAssign ShrAssign";
        for (i, n) in ops.split(|&c| c == b' ').enumerate() {
            let Some(Def::Trait(t)) = item(self, b"ops", n, Ns::Type) else { continue };
            if i < 4 {
                self.ops_traits[i] = Some(t);
            } else if i == 4 {
                self.arith_base = Some(t);
            } else {
                // std's ops declares them in this order, one after another
                debug_assert_eq!(self.op_trait(i), Some(t));
            }
        }
        // `drop(x)` is a builder intrinsic (std::mem::drop's body is `{}`)
        if let Some(Def::Fn(md)) = item(self, b"mem", b"drop", Ns::Value) {
            self.mem_drop = Some(md);
        }
        if let Some(Def::Fn(bf)) = item(self, b"boxed", b"box_free", Ns::Value) {
            self.box_free = Some(bf);
        }
        if let Some(Def::Trait(t)) = item(self, b"hash", b"Hash", Ns::Type) {
            let h = self.sy.intern(b"hash");
            self.hash_lang = [Some(t), self.traits[t as usize].items.iter().find(|x| x.name == h).map(|x| x.decl.0)];
        }
        let it = self.sy.intern(b"iter");
        if let Some(Def::Mod(m)) = self.lookup_in(std_sc, it, Ns::Type) {
            let isc = self.mods[m.0 as usize].scope;
            self.bind_iter_lang(isc);
            // `std::ops::RangeInclusive` (3.7), RangeFrom, RangeTo,
            // RangeFull (G63), RangeToInclusive, Bound and RangeBounds
            // (G63b) are std::iter's, when std has them
            for n in [&b"RangeInclusive"[..], b"RangeFrom", b"RangeTo", b"RangeFull", b"RangeToInclusive", b"Bound", b"RangeBounds"] {
                let n = self.sy.intern(n);
                if let Some(d @ (Def::Adt(_) | Def::Trait(_))) = self.lookup_in(isc, n, Ns::Type) {
                    self.define(ops_sc, n, Ns::Type, d, f, sp);
                }
            }
        }
        if let Some(Def::Fn(f)) = item(self, b"rt", b"sink_write", Ns::Value) {
            self.io_lang[2] = Some(f.0);
        }
        let io = self.sy.intern(b"io");
        if let Some(Def::Mod(m)) = self.lookup_in(std_sc, io, Ns::Type) {
            self.bind_io_lang(self.mods[m.0 as usize].scope);
        }
    }

    /// Contract 3.5.3's io::Write and io::FmtAdapter, from scope `sc`
    /// (std::io's; a unit test's own `mod io`).
    #[cfg(not(feature = "board"))]
    fn bind_io_lang(&mut self, sc: ScopeId) {
        let (w, a) = (self.sy.intern(b"Write"), self.sy.intern(b"FmtAdapter"));
        if let (Some(Def::Trait(t)), Some(Def::Adt(ad))) = (self.lookup_in(sc, w, Ns::Type), self.lookup_in(sc, a, Ns::Type)) {
            self.io_lang[0] = Some(t);
            self.io_lang[1] = Some(ad.0);
        }
    }

    /// Contract 3.2.1's lang ids, from scope `sc`'s Iterator, IntoIterator
    /// and Range (std::iter's; a unit test's crate root).
    #[cfg(not(feature = "board"))]
    fn bind_iter_lang(&mut self, sc: ScopeId) {
        for (k, n, m) in [(0, &b"Iterator"[..], &b"next"[..]), (2, b"IntoIterator", b"into_iter")] {
            let n = self.sy.intern(n);
            if let Some(Def::Trait(t)) = self.lookup_in(sc, n, Ns::Type) {
                let m = self.sy.intern(m);
                self.iter_lang[k] = Some(t);
                self.iter_lang[k + 1] = self.traits[t as usize].items.iter().find(|x| x.name == m).map(|x| x.decl.0);
            }
        }
        let r = self.sy.intern(b"Range");
        if let Some(Def::Adt(a)) = self.lookup_in(sc, r, Ns::Type) {
            self.iter_lang[4] = Some(a.0);
        }
    }

    /// The derived impls' requirements, as rustc checks them where the
    /// type is defined: each field's type implements the trait, and the
    /// type its supertraits (PartialOrd and Eq: PartialEq; Ord: Eq and
    /// PartialOrd), the ADT's parameters assumed to (derive's bounds).
    /// PartialEq's fields: E0369; the rest E0277.
    fn check_derives(&mut self, a0: usize) {
        let (peq, eq, pord, ord) = (self.peq_trait, self.eq_trait, self.pord_trait, self.ord_trait);
        for a in a0..self.tcx.adts.len() {
            if self.tcx.adts[a].kind == AdtKind::Union {
                self.union_checks(a);
                continue;
            }
            let info = &self.adtinfo[a];
            // (the hidden parameters too, G6: derive's bounds on `I::Item`)
            let n = self.tcx.adts[a].generics;
            let copy = info.copy_params;
            // (derived, its trait, the supertraits it needs of the type)
            let list = [
                (info.derive_clone, self.clone_trait, [None, None]),
                (info.derive_eq, peq, [None, None]),
                (info.derive_total_eq, eq, [peq, None]),
                (info.derive_pord, pord, [peq, None]),
                (info.derive_ord, ord, [eq, pord]),
                (info.derive_default.is_some(), self.default_trait, [None, None]),
                (info.derive_hash, self.hash_lang[0], [None, None]),
                // G184: Debug's fields too (fmt_builtin takes a derived
                // Debug at its arguments)
                (info.derive_debug, Some(self.debug_trait), [None, None]),
            ];
            let want: Vec<(u32, [Option<u32>; 2])> = list.iter().filter_map(|&(on, tr, sup)| if on { tr.map(|t| (t, sup)) } else { None }).collect();
            if want.is_empty() {
                continue;
            }
            let (file, sp) = (self.tcx.adts[a].file, self.tcx.adts[a].span);
            let args: Vec<TyId> = (0..n).map(|i| self.ty(TyKind::Param(i))).collect();
            let me = self.ty(TyKind::Adt(AdtId(a as u32), args.clone()));
            let fts: Vec<TyId> = {
                let def = &self.tcx.adts[a];
                let mut out = Vec::new();
                for (v, vd) in def.variants.iter().enumerate() {
                    for i in 0..vd.fields.len() {
                        out.push((v as u32, i as u32));
                    }
                }
                out.into_iter().map(|(v, i)| self.tcx.field_ty(AdtId(a as u32), &args, v, i)).collect()
            };
            let is_enum = self.tcx.adts[a].kind == AdtKind::Enum;
            for (tr, sup) in want {
                // (an enum's Default: a unit variant, no bounds)
                if is_enum && Some(tr) == self.default_trait {
                    continue;
                }
                // derive's `T: Trait` bounds (and their supertraits)
                let mut env: Vec<Bound> = Vec::new();
                for &p in args.iter() {
                    for t in core::iter::once(tr).chain(sup.into_iter().flatten()) {
                        env.push(Bound { ty: p, tr: t, args: self.rhs_self(t, p) });
                    }
                }
                for st in sup.into_iter().flatten() {
                    let sa = self.rhs_self(st, me);
                    if self.select(me, st, &sa, &env, copy).is_none() {
                        let m = self.unmet(me, st);
                        self.error(file, sp, Some("E0277"), m);
                    }
                }
                for &ft in fts.iter() {
                    let fa = self.rhs_self(tr, ft);
                    // (G184: Debug only at this crate's own types: std's
                    // have it in rustc, not all in std-lite: raw and fn
                    // pointers, Chars, PhantomData's type_name)
                    if self.select(ft, tr, &fa, &env, copy).is_some() || tr == self.debug_trait && !self.local_head(ft, a0) {
                        continue;
                    }
                    if Some(tr) == peq {
                        let m = cat(&["binary operation `==` cannot be applied to type `", &self.ty_str(ft), "`"]);
                        self.error(file, sp, Some("E0369"), m);
                    } else {
                        let m = self.unmet(ft, tr);
                        self.error(file, sp, Some("E0277"), m);
                    }
                    break;
                }
            }
        }
    }

    /// G176: a union's fields are Copy (E0740: std-lite has no
    /// ManuallyDrop), and it derives Clone and Copy only.
    #[inline(never)]
    fn union_checks(&mut self, a: usize) {
        let (file, sp) = (self.tcx.adts[a].file, self.tcx.adts[a].span);
        let fts: Vec<TyId> = self.tcx.adts[a].variants[0].fields.iter().map(|f| f.ty).collect();
        if fts.iter().any(|&t| !self.tcx.is_copy_in(t, 0)) {
            self.error(file, sp, Some("E0740"), String::from("field must implement `Copy` or be wrapped in `ManuallyDrop<...>` to be used in a union"));
        }
        let i = &self.adtinfo[a];
        if i.derive_debug || i.derive_eq || i.derive_pord || i.derive_hash || i.derive_default.is_some() || i.derive_clone && !self.tcx.adts[a].is_copy {
            self.error(file, sp, None, String::from("this trait cannot be derived for unions (rsc: only Clone with Copy)"));
        }
    }

    /// Whether `t` is, through references, arrays, slices, tuples and
    /// boxes, an ADT of this crate (from `a0`).
    fn local_head(&self, t: TyId, a0: usize) -> bool {
        match self.kind(t) {
            TyKind::Ref(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => self.local_head(*x, a0),
            TyKind::Tuple(ts) => ts.iter().any(|&x| self.local_head(x, a0)),
            TyKind::Adt(b, xs) if Some(*b) == self.lang_box => self.local_head(xs[0], a0),
            TyKind::Adt(b, _) => b.0 as usize >= a0 && !self.is_std_file(self.tcx.adts[b.0 as usize].file),
            _ => false,
        }
    }

    /// A comparison trait's `Rhs = Self` argument (`[t]`), else none.
    fn rhs_self(&self, tr: u32, t: TyId) -> Vec<TyId> {
        if self.traits[tr as usize].generics == 1 { alloc::vec![t] } else { Vec::new() }
    }

    /// rustc's E0277 message for `t: tr` unmet.
    fn unmet(&mut self, t: TyId, tr: u32) -> String {
        let ts = self.ty_str(t);
        if Some(tr) == self.peq_trait || Some(tr) == self.pord_trait {
            return cat(&["can't compare `", &ts, "` with `", &ts, "`"]);
        }
        if tr == self.debug_trait {
            return cat(&["`", &ts, "` doesn't implement `Debug`"]);
        }
        cat(&["the trait bound `", &ts, ": ", self.sy.str(self.traits[tr as usize].name), "` is not satisfied"])
    }

    /// A synthetic struct for the runtime records the IR builds.
    pub fn synthetic_struct(&mut self, name: &[u8], fields: &[(&[u8], TyId)]) -> AdtId {
        let fs = fields.iter().map(|(n, t)| FieldDef { name: Some(self.sy.intern(n)), ty: *t }).collect();
        let name = self.sy.intern(name);
        self.tcx.adts.push(AdtDef {
            name,
            kind: AdtKind::Struct,
            variants: alloc::vec![VariantDef { name, fields: fs, discr: 0 }],
            is_copy: true,
            has_drop: false,
            drop_fn: None,
            span: Sp::default(),
            file: FileId(0),
            generics: 0,
            repr: 0,
        });
        self.adtinfo.push(AdtInfo { derive_debug: false, derive_eq: false, derive_clone: false, derive_total_eq: false, derive_pord: false, derive_ord: false, derive_default: None, derive_hash: false, ctors: alloc::vec![CtorKind::Named], params: 0, lifetimes: 0, copy_params: 0 });
        AdtId(self.tcx.adts.len() as u32 - 1)
    }

    /// The items of a block, collected when type checking enters it.
    /// Returns the block's item scope (or `parent` if it has no items).
    pub fn collect_block_items(&mut self, ast: &Ast, items: &[ItemId], parent: ScopeId, prefix: &str, file: FileId) -> ScopeId {
        if items.is_empty() {
            return parent;
        }
        let m = self.module_of(parent);
        let sc = self.new_scope(Some(parent), m);
        let mut pend = Pending::default();
        let c0 = self.consts.len();
        self.define_items(ast, items, sc, prefix, file, true, &mut pend);
        self.finish_items(ast, &mut pend);
        self.eval_new_consts(c0, false);
        sc
    }

    /// Statics and consts from `c0` on, evaluated (and their errors
    /// reported) used or not, as rustc does; a static's data is made on
    /// first use. Associated consts (with a Self type) wait for a use, and
    /// so does one rsc can't evaluate (its "not supported" waits for it),
    /// but for a `root` static (always evaluated so, as before).
    fn eval_new_consts(&mut self, c0: usize, root: bool) {
        for c in c0..self.consts.len() {
            let ci = &self.consts[c];
            if ci.body.is_some() && (ci.is_static || ci.self_ty.is_none()) && matches!(ci.val, CState::Todo) {
                // (a crate's static: reported now, unless it is computed
                // at run time, G242)
                let c = ConstId(c as u32);
                if root && ci.is_static && self.const_init(c).is_some() {
                    continue;
                }
                self.const_defer = !(root && self.consts[c.0 as usize].is_static) as u8;
                self.const_value(c);
                self.const_defer = 0;
            }
        }
    }

    fn finish_items(&mut self, ast: &Ast, pend: &mut Pending) {
        // E0038 waits for this pass's method signatures (std's pass, then
        // the crate's)
        self.dyn_checks = Some(Vec::new());
        // uses: twice, so a use of a name another use brings in resolves
        let uses = core::mem::take(&mut pend.uses);
        let mut left = Vec::new();
        for &(u, sc) in uses.iter() {
            let file = self.scope_file(sc);
            if !self.use_tree(ast, u, sc, None, None, file, false) {
                left.push((u, sc));
            }
        }
        for &(u, sc) in left.iter() {
            let file = self.scope_file(sc);
            self.use_tree(ast, u, sc, None, None, file, true);
        }
        // the consts' types first: an alias's array length may name one
        // (`type Row = [u8; N]`, G33; an alias is resolved on first use)
        let consts = core::mem::take(&mut pend.consts);
        for &(it, c, sc, self_ty) in consts.iter() {
            let item = ast[it];
            let ty = match item.kind {
                ItemKind::Const(t, _) | ItemKind::Static(_, t, _) => t,
                _ => continue,
            };
            let file = self.scope_file(sc);
            let t = self.resolve_ty(ast, ty, sc, self_ty, file, None);
            self.consts[c.0 as usize].ty = t;
        }
        // the aliases: each resolved, then named by its type everywhere
        // (a use copied its Def)
        if !self.aliases.is_empty() {
            for k in 0..self.aliases.len() as u32 {
                let m = self.ty(TyKind::Param(ALIAS + k));
                self.alias_ty(ast, m);
            }
            // (the crate's scopes, and std's root: a library's aliases
            // are resolved in its file; only this crate's collect makes an
            // unresolved one, in its own scopes, and `use` copies it only
            // into those)
            let lib = self.scopes.lib_len();
            for s in (if lib > 1 { 1..2 } else { 0..0 }).chain(lib..self.scopes.len()) {
                for x in self.scopes.names_mut(ScopeId(s as u32)).iter_mut() {
                    if let Def::TyAlias(t) = x.2 {
                        if let TyKind::Param(p @ ALIAS..HOLE) = *self.tcx.kind(t) {
                            x.2 = Def::TyAlias(self.aliases[(p - ALIAS) as usize].2.unwrap_or(self.p.unit));
                        }
                    }
                }
            }
        }
        let adts = core::mem::take(&mut pend.adts);
        // each trait's parameter count, `= Self` defaults and associated
        // type names first: other traits' headers may name it (a std
        // file's `trait Step: PartialOrd`, before cmp's header)
        for &(it, t, ..) in pend.traits.iter() {
            let ItemKind::Trait(td) = ast[it].kind else { continue };
            let td = ast[td];
            let (mut d, mut defs) = (0u32, 0u64);
            for gp in ast.list(ast.generics(td.generics).params) {
                let ast::GenericParamKind::Type(_, def) = gp.kind else { continue };
                let is_self = def.is_some_and(|d| matches!(ast[d].kind, ast::TyKind::Path(p) if { let s = ast.list(ast[p].segs); s.len() == 1 && s[0].name == sym::SELF_UPPER }));
                if is_self && d < 64 {
                    defs |= 1u64 << d;
                }
                d += 1;
            }
            let assoc: Vec<Sym> = ast.list(td.items).iter().filter(|&&x| matches!(ast[x].kind, ItemKind::TypeAlias(_))).map(|&x| ast[x].name.unwrap_or(sym::UNDERSCORE)).collect();
            let ti = &mut self.traits[t as usize];
            (ti.declared, ti.generics, ti.self_defaults, ti.own_assoc) = (d, d + assoc.len() as u32, defs, assoc.len() as u32);
            ti.assoc = assoc;
        }
        // the ADTs' parameter bounds (G22), once traits' arities are known;
        // their associated types hidden parameters after the written ones
        // (G6: `struct P<I: Iterator> { x: Option<I::Item> }` is `P<I,
        // I::Item>`), named in the scope the fields are resolved in
        let mut scs = Vec::new();
        for &(it, a, sc) in adts.iter() {
            let (ItemKind::Struct(g, _) | ItemKind::Enum(g, _)) = ast[it].kind else {
                scs.push(sc);
                continue;
            };
            let file = self.scope_file(sc);
            let (fsc, n, copy, bs) = self.generic_bounds(ast, g, sc, sc, 0, None, true, file);
            self.adtinfo[a.0 as usize].copy_params = copy;
            self.tcx.adts[a.0 as usize].generics = n;
            if !bs.is_empty() {
                self.adt_bounds.push((a, bs));
            }
            scs.push(fsc);
        }
        self.in_adt = true;
        for (&(it, a, _), &sc) in adts.iter().zip(scs.iter()) {
            self.adt_header(ast, it, a, sc);
        }
        self.in_adt = false;
        for (it, t, sc, prefix) in core::mem::take(&mut pend.traits).into_iter() {
            self.trait_header(ast, it, t, sc, &prefix, pend);
        }
        let impls0 = self.impls.len();
        for (it, sc, prefix) in core::mem::take(&mut pend.impls).into_iter() {
            self.impl_header(ast, it, sc, &prefix, pend);
        }
        self.fill_inherited(pend);
        self.check_impl_supers(impls0);
        // associated consts of the impls
        for &(it, c, sc, self_ty) in core::mem::take(&mut pend.consts).iter() {
            let item = ast[it];
            let ty = match item.kind {
                ItemKind::Const(t, _) | ItemKind::Static(_, t, _) => t,
                _ => continue,
            };
            let file = self.scope_file(sc);
            let t = self.resolve_ty(ast, ty, sc, self_ty, file, None);
            self.consts[c.0 as usize].ty = t;
        }
        for (f, c, from) in core::mem::take(&mut pend.const_fns) {
            if let Some((d, args)) = from {
                let t = self.tcx.subst(self.consts[d.0 as usize].ty, &args);
                self.consts[c.0 as usize].ty = t;
            }
            let t = self.consts[c.0 as usize].ty;
            // its references `'static` (ctor_fn's)
            let n = crate::sema::rt::fresh_regions(&self.tcx, &[], t).map_or(0, |r| r.refs.len());
            let fd = &mut self.tcx.fns[f.0 as usize];
            fd.ret = t;
            fd.regions = Some(crate::ty::SigRegions { refs: alloc::vec![0; n], ..Default::default() });
        }
        let impl_lts = core::mem::take(&mut pend.impl_lts);
        // `#[track_caller]` on a trait method's declaration is its impls'
        // too (their callers go through the declaration); on an impl's
        // method alone, that method's: its static callers pass their
        // location, a generic body's trait call its own once mono resolves
        // it (mono::instantiate), as core's operator impls are
        // (Vecs, not sets: few, and a BTreeSet's bulk build is ~0.7 KiB)
        let tc_decls: Vec<FnId> = pend.fns.iter().filter(|pf| pf.decl && self.word_attr(ast, ast[pf.it].attrs, b"track_caller")).map(|pf| pf.f).collect();
        let mut tc_impl = Vec::new();
        // (the crate's impls: a library's impl methods aren't in pend.fns,
        // and its track_caller ones are in self.track_caller already)
        for im in (self.impls.lib_len()..self.impls.len()).map(|i| &self.impls[i]) {
            for (k, m) in im.methods.iter().enumerate() {
                if let Some(m) = m {
                    if let Some(it) = self.traits[im.tr as usize].items.get(k) {
                        if tc_decls.contains(&it.decl) || self.track_caller.contains(&it.decl) {
                            tc_impl.push(*m);
                        }
                    }
                }
            }
        }
        for mut pf in core::mem::take(&mut pend.fns).into_iter() {
            let tc = tc_decls.contains(&pf.f) || tc_impl.contains(&pf.f) || !pf.decl && self.word_attr(ast, ast[pf.it].attrs, b"track_caller");
            let il = pf.il.map(|i| &impl_lts[i as usize]);
            self.fn_header(ast, &mut pf, il);
            // (G226: an `extern "C" fn` definition too: with scalars only,
            // rsc's own convention is AAPCS's, so it is an ordinary fn)
            let c_def = matches!(ast[pf.it].kind, ItemKind::Fn(d) if ast[d].quals.abi.is_some());
            if c_def || matches!(self.fninfo[pf.f.0 as usize].src, FnSrc::Extern) {
                // 3.8: scalars and raw pointers only
                let fd = self.tcx.func(pf.f);
                if fd.generics > 0 || !fd.params.iter().chain([&fd.ret]).all(|&t| self.c_scalar(t)) {
                    let f = self.fninfo[pf.f.0 as usize].file;
                    self.unsupported(f, ast[pf.it].sp, "an `extern` fn whose parameters or result aren't scalars or raw pointers");
                }
            }
            if tc {
                // the hidden location parameter
                let loc = self.p.ptr_c;
                self.tcx.fns[pf.f.0 as usize].params.push(loc);
                self.track_caller.insert(pf.f);
            }
        }
        for (m, decl, dargs, k) in core::mem::take(&mut pend.sig_checks) {
            self.check_impl_sig(m, decl, &dargs, k);
        }
        for (tr, file, sp) in self.dyn_checks.take().unwrap_or_default() {
            self.dyn_safe(tr, file, sp);
        }
    }

    /// E0038 unless `dyn tr` is object safe (3.4.2; COPY: a marker's).
    fn dyn_safe(&mut self, tr: u32, file: FileId, sp: Sp) {
        if tr == COPY || self.not_object_safe(tr) {
            let m = cat(&["the trait `", if tr == COPY { "Copy" } else { self.trait_name(tr) }, "` is not dyn compatible"]);
            self.error(file, sp, Some("E0038"), m);
        }
    }

    /// An impl's method against its trait's declaration (E0049, E0050,
    /// E0053, E0185, E0186): the declaration at `[Self, trait args, the
    /// method's own parameters]` must be the method's signature.
    fn check_impl_sig(&mut self, m: FnId, decl: FnId, dargs: &[TyId], k: u32) {
        let (dd, md) = (self.tcx.func(decl), self.tcx.func(m));
        let own_d = dd.generics as usize - dargs.len();
        let own_m = md.generics as usize - k as usize;
        let (sp, file, name) = (md.span, md.file, md.name);
        let nm = String::from(self.sy.str(name));
        if own_d != own_m {
            let msg = cat(&["method `", &nm, "` has ", &num(own_m as u64), " type parameters but its trait declaration has ", &num(own_d as u64)]);
            self.error(file, sp, Some("E0049"), msg);
            return;
        }
        let dself = self.trait_decls.get(&decl).map(|&(t, i)| self.traits[t as usize].items[i as usize].self_kind).unwrap_or(SelfKind::None);
        let mself = self.fninfo[m.0 as usize].params.first().map(|p| p.name == Some(sym::SELF_LOWER)).unwrap_or(false);
        if (dself != SelfKind::None) != mself {
            let (code, msg) = if mself {
                ("E0185", cat(&["method `", &nm, "` has a `self` declaration in the impl, but not in the trait"]))
            } else {
                ("E0186", cat(&["method `", &nm, "` has a `self` declaration in the trait, but not in the impl"]))
            };
            self.error(file, sp, Some(code), msg);
            return;
        }
        // (without a `#[track_caller]` method's location)
        let (dp, dr) = (self.src_params(decl).to_vec(), self.tcx.func(decl).ret);
        let (mp, mr) = (self.src_params(m).to_vec(), self.tcx.func(m).ret);
        if dp.len() != mp.len() {
            let msg = cat(&["method `", &nm, "` has ", &num(mp.len() as u64), " parameters but the declaration in trait has ", &num(dp.len() as u64)]);
            self.error(file, sp, Some("E0050"), msg);
            return;
        }
        let mut args = dargs.to_vec();
        for j in 0..own_m as u32 {
            args.push(self.ty(TyKind::Param(k + j)));
        }
        let want: Vec<TyId> = dp.iter().map(|&t| self.tcx.subst(t, &args)).collect();
        let wr = self.tcx.subst(dr, &args);
        if want != mp || wr != mr {
            let msg = cat(&["method `", &nm, "` has an incompatible type for trait"]);
            self.error(file, sp, Some("E0053"), msg);
        }
    }

    /// Defines the names of `items` in `scope`; headers go to `pend`.
    #[allow(clippy::too_many_arguments)]
    fn define_items(&mut self, ast: &Ast, items: &[ItemId], scope: ScopeId, prefix: &str, file: FileId, in_body: bool, pend: &mut Pending) {
        for &it in items {
            let item = ast[it];
            let sp = item.sp;
            match item.kind {
                ItemKind::Fn(fd) => {
                    let name = item.name.unwrap_or(sym::UNDERSCORE);
                    let f = self.new_fn(ast, it, fd, name, prefix, file, scope, None);
                    self.define(scope, name, Ns::Value, Def::Fn(f), file, sp);
                    pend.fns.push(PendFn { it, f, sc: scope, self_ty: None, il: None, ig: (0, 0), bounds: Vec::new(), decl: false });
                }
                ItemKind::Struct(g, data) | ItemKind::Union(g, data) => {
                    let name = item.name.unwrap_or(sym::UNDERSCORE);
                    // G176: a union, not generic (by design for now)
                    let union = matches!(item.kind, ItemKind::Union(..));
                    if union && ast.generics(g).params.len > 0 {
                        self.unsupported(file, sp, "a generic union");
                        continue;
                    }
                    let (gsc, ng, _, _) = self.type_params(ast, g, scope, 0, None, false, file);
                    let ctor = match data {
                        VariantData::Unit => CtorKind::Unit,
                        VariantData::Tuple(_) => CtorKind::Tuple,
                        VariantData::Named(_) => CtorKind::Named,
                    };
                    let a = self.new_adt(ast, it, name, if union { AdtKind::Union } else { AdtKind::Struct }, alloc::vec![(name, 0)], alloc::vec![ctor], file);
                    self.adtinfo[a.0 as usize].lifetimes = self.lifetime_count(ast, g);
                    self.adtinfo[a.0 as usize].params = ng;
                    self.tcx.adts[a.0 as usize].generics = ng;
                    self.define(scope, name, Ns::Type, Def::Adt(a), file, sp);
                    if ctor != CtorKind::Named {
                        self.define(scope, name, Ns::Value, Def::Variant(a, 0), file, sp);
                    }
                    pend.adts.push((it, a, gsc));
                }
                ItemKind::Enum(g, vs) => {
                    let name = item.name.unwrap_or(sym::UNDERSCORE);
                    let (gsc, ng, _, _) = self.type_params(ast, g, scope, 0, None, false, file);
                    let mut names = Vec::new();
                    let mut ctors = Vec::new();
                    for (i, v) in ast.list(vs).iter().enumerate() {
                        names.push((v.name, i as i64));
                        ctors.push(match v.data {
                            VariantData::Unit => CtorKind::Unit,
                            VariantData::Tuple(_) => CtorKind::Tuple,
                            VariantData::Named(_) => CtorKind::Named,
                        });
                    }
                    let a = self.new_adt(ast, it, name, AdtKind::Enum, names, ctors, file);
                    self.adtinfo[a.0 as usize].lifetimes = self.lifetime_count(ast, g);
                    self.adtinfo[a.0 as usize].params = ng;
                    self.tcx.adts[a.0 as usize].generics = ng;
                    self.define(scope, name, Ns::Type, Def::Adt(a), file, sp);
                    pend.adts.push((it, a, gsc));
                }
                ItemKind::Const(_, body) | ItemKind::Static(_, _, body) => {
                    let name = item.name.unwrap_or(sym::UNDERSCORE);
                    let c = self.new_const(ast, name, body, file, scope, None, sp, true);
                    self.consts[c.0 as usize].is_static = matches!(item.kind, ItemKind::Static(..));
                    // G169: `static mut`
                    self.consts[c.0 as usize].mutable = matches!(item.kind, ItemKind::Static(Mutability::Mut, ..));
                    self.define(scope, name, Ns::Value, Def::Const(c), file, sp);
                    pend.consts.push((it, c, scope, None));
                }
                ItemKind::Mod(m) => {
                    if in_body {
                        self.unsupported(file, sp, "a module inside a function body");
                        continue;
                    }
                    // `mod NAME;`: the file `load_mod_files` parsed
                    let (list, mfile) = match m {
                        Some(list) => (list, file),
                        None => match self.mod_files.iter().find(|x| x.0 == it) {
                            Some(&(_, list, f)) => (list, f),
                            None => continue,
                        },
                    };
                    let name = item.name.unwrap_or(sym::UNDERSCORE);
                    let parent = self.module_of(scope);
                    let m = ModId(self.mods.len() as u32);
                    let sc = self.new_scope(None, m);
                    let path = cat(&[prefix, self.sy.str(name), "."]);
                    self.mods.push(ModInfo { scope: sc, parent: Some(parent), path: path.clone(), file: mfile });
                    self.define(scope, name, Ns::Type, Def::Mod(m), file, sp);
                    let items: Vec<ItemId> = ast.list(list).to_vec();
                    self.define_items(ast, &items, sc, &path, mfile, false, pend);
                }
                ItemKind::Use(u) => pend.uses.push((u, scope)),
                // (G98: one in a fn body too, collected with its block's
                // items as the others are)
                ItemKind::Impl(_) => pend.impls.push((it, scope, String::from(prefix))),
                ItemKind::Trait(_) => {
                    if in_body {
                        self.unsupported(file, sp, "a trait inside a function body");
                        continue;
                    }
                    let name = item.name.unwrap_or(sym::UNDERSCORE);
                    let t = self.traits.len() as u32;
                    self.traits.push(TraitInfo { name, generics: 0, items: Vec::new(), supers: Vec::new(), fmt: None, self_defaults: 0, declared: 0, assoc: Vec::new(), own_assoc: 0, file, sp });
                    self.define(scope, name, Ns::Type, Def::Trait(t), file, sp);
                    pend.traits.push((it, t, scope, String::from(prefix)));
                }
                ItemKind::TypeAlias(_) if in_body => self.unsupported(file, sp, "a type alias inside a function body"),
                // resolved on first use, or after the uses (G21)
                ItemKind::TypeAlias(_) => {
                    let m = self.ty(TyKind::Param(ALIAS + self.aliases.len() as u32));
                    self.aliases.push((it, scope, None));
                    self.define(scope, item.name.unwrap_or(sym::UNDERSCORE), Ns::Type, Def::TyAlias(m), file, sp);
                }
                ItemKind::ExternCrate(_) => self.unsupported(file, sp, "`extern crate`"),
                // contract 3.8: `extern "C" { fn f(..) -> R; }`
                ItemKind::ForeignMod(abi, fs) if abi.is_none_or(|a| a == sym::C) && !in_body => {
                    for &fi in ast.list(fs) {
                        let fit = ast[fi];
                        let ItemKind::Fn(fd) = fit.kind else {
                            self.unsupported(file, fit.sp, "this item in an `extern` block");
                            continue;
                        };
                        let name = fit.name.unwrap_or(sym::UNDERSCORE);
                        let f = self.new_fn(ast, fi, fd, name, prefix, file, scope, None);
                        // its symbol: the name, or `#[link_name = "sym"]`'s
                        let mut symbol = String::from(self.sy.str(name));
                        for a in ast.list(fit.attrs) {
                            if let AttrKind::Normal { meta: Some(m), .. } = a.kind {
                                if let Meta::NameValue(p, v) = ast[m] {
                                    if self.path_is(ast, p, b"link_name") {
                                        let t = self.lit_text(file, ast[v].sp);
                                        symbol = String::from(core::str::from_utf8(t.get(1..t.len().saturating_sub(1)).unwrap_or(b"")).unwrap_or(""));
                                    }
                                }
                            }
                        }
                        let fdef = &mut self.tcx.fns[f.0 as usize];
                        (fdef.kind, fdef.symbol) = (FnKind::Extern, symbol);
                        self.fninfo[f.0 as usize].src = FnSrc::Extern;
                        self.define(scope, name, Ns::Value, Def::Fn(f), file, fit.sp);
                        pend.fns.push(PendFn { it: fi, f, sc: scope, self_ty: None, il: None, ig: (0, 0), bounds: Vec::new(), decl: true });
                    }
                }
                ItemKind::ForeignMod(..) => self.unsupported(file, sp, "this `extern` block"),
                ItemKind::Macro(_) => self.unsupported(file, sp, "a macro definition or item macro"),
                ItemKind::Err => {}
            }
        }
    }

    fn lifetime_count(&self, ast: &Ast, g: Option<ast::GenericsId>) -> u32 {
        let g = ast.generics(g);
        ast.list(g.params).iter().filter(|p| matches!(p.kind, ast::GenericParamKind::Lifetime(_))).count() as u32
    }

    /// The type parameters of `g`, numbered from `base` (an impl's or a
    /// trait's come first): a child scope of `parent` that names them
    /// (`parent` itself if there are none), their count, the bits of those
    /// bounded by Copy, and their trait bounds (inline and `where`). With
    /// `bounds` false (a struct's or enum's, an alias's), the names only:
    /// an ADT's bounds come later (generic_bounds, from finish_items).
    #[allow(clippy::too_many_arguments)]
    fn type_params(&mut self, ast: &Ast, g: Option<ast::GenericsId>, parent: ScopeId, base: u32, self_ty: Option<TyId>, bounds: bool, file: FileId) -> (ScopeId, u32, u64, Vec<Bound>) {
        use crate::syntax::ast::GenericParamKind;
        let gs = ast.generics(g);
        let mut sc = parent;
        let mut names: Vec<(Sym, u32)> = Vec::new();
        for gp in ast.list(gs.params) {
            match gp.kind {
                GenericParamKind::Type(_, default) => {
                    if sc == parent {
                        let m = self.module_of(parent);
                        sc = self.new_scope(Some(parent), m);
                    }
                    let idx = base + names.len() as u32;
                    if names.iter().any(|x| x.0 == gp.name) {
                        let m = cat(&["the name `", self.sy.str(gp.name), "` is already used for a generic parameter"]);
                        self.error(file, gp.sp, Some("E0403"), m);
                    } else {
                        let t = self.ty(TyKind::Param(idx));
                        self.define(sc, gp.name, Ns::Type, Def::Prim(t), file, gp.sp);
                    }
                    names.push((gp.name, idx));
                    // (a trait's own `= Self` defaults: trait_header's)
                    let trait_own = base == 1 && bounds && self_ty.is_some_and(|t| matches!(*self.kind(t), TyKind::Param(0)));
                    if default.is_some() && !trait_own {
                        self.unsupported(file, gp.sp, "a default for a type parameter");
                    }
                }
                // an impl's `const N: usize` (plan 3.9): a slot of its own;
                // `N` (a value name) is its length marker in a type
                GenericParamKind::Const(ct, default) if self.const_ok => {
                    if sc == parent {
                        let m = self.module_of(parent);
                        sc = self.new_scope(Some(parent), m);
                    }
                    let idx = base + names.len() as u32;
                    let t = self.ty(TyKind::Param(idx));
                    self.define(sc, gp.name, Ns::Value, Def::Prim(t), file, gp.sp);
                    names.push((gp.name, idx));
                    if default.is_some() || self.resolve_ty(ast, ct, sc, self_ty, file, None) != self.p.usize_ {
                        self.unsupported(file, gp.sp, "a const generic parameter other than `const N: usize`");
                    }
                }
                GenericParamKind::Const(..) => self.unsupported(file, gp.sp, "a const generic parameter"),
                GenericParamKind::Lifetime(_) => {}
            }
        }
        if !bounds {
            return (sc, names.len() as u32, 0, Vec::new());
        }
        self.generic_bounds(ast, g, parent, sc, base, self_ty, true, file)
    }

    /// The bounds of `g`'s parameters (named in `sc`, from `base`), once
    /// every one is named (`T: Tr<U>`): as type_params. With `assoc` false
    /// (an ADT's), a bound's associated types stay holes (`F: FnOnce()`'s
    /// Output is open; `I::Item` names nothing).
    #[allow(clippy::too_many_arguments)]
    fn generic_bounds(&mut self, ast: &Ast, g: Option<ast::GenericsId>, parent: ScopeId, mut sc: ScopeId, base: u32, self_ty: Option<TyId>, assoc: bool, file: FileId) -> (ScopeId, u32, u64, Vec<Bound>) {
        use crate::syntax::ast::{GenericParamKind, WherePred};
        let gs = ast.generics(g);
        let mut copy = 0u64;
        let mut out = Vec::new();
        // the written parameters, then the bounds' associated types, each
        // named once its bound is (`I: Iterator, F: FnMut(I::Item)`)
        let mut n = ast.list(gs.params).iter().filter(|gp| !matches!(gp.kind, GenericParamKind::Lifetime(_))).count() as u32;
        let mut k = 0u32;
        for gp in ast.list(gs.params) {
            // (a const parameter's slot: plan 3.9)
            if let GenericParamKind::Const(..) = gp.kind {
                k += 1;
            }
            if let GenericParamKind::Type(bounds, _) = gp.kind {
                let t = self.ty(TyKind::Param(base + k));
                let from = out.len();
                copy |= self.param_bounds(ast, bounds, t, sc, self_ty, file, gp.sp, &mut out);
                k += 1;
                if assoc {
                    self.name_assoc(&mut out, from, parent, &mut sc, base, &mut n);
                }
            }
        }
        // `where` bounds: on parameters, then (once the bounds' associated
        // types are parameters) on associated types (`where T::Item: Copy`)
        for pass in 0..2 {
            for wp in ast.list(gs.preds) {
                let WherePred::Bound(_, t, bounds, sp) = *wp else { continue };
                // `T: ..`, or `Self: ..` in a trait
                let pt = match ast[t].kind {
                    ast::TyKind::Path(p) if ast[p].qself.is_none() => {
                        let segs = ast.list(ast[p].segs);
                        match segs {
                            [s] if s.args.is_none() && s.name == sym::SELF_UPPER => self_ty.filter(|&st| matches!(*self.kind(st), TyKind::Param(_))),
                            // (or an enclosing impl's: `where A: 'static`)
                            [s] if s.args.is_none() => match self.lookup(sc, s.name, Ns::Type) {
                                Some(Def::Prim(t)) if matches!(*self.kind(t), TyKind::Param(_)) => Some(t),
                                _ => None,
                            },
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let pt = match (pass, pt) {
                    (0, Some(t)) => t,
                    (1, None) => match self.assoc_path_of(ast, t, sc, self_ty, file) {
                        Some(t) => t,
                        None => {
                            self.unsupported(file, sp, "a `where` bound on a type that is not a type parameter");
                            continue;
                        }
                    },
                    _ => continue,
                };
                let from = out.len();
                copy |= self.param_bounds(ast, bounds, pt, sc, self_ty, file, sp, &mut out);
                if assoc {
                    self.name_assoc(&mut out, from, parent, &mut sc, base, &mut n);
                }
            }
        }
        // G129: a bound's associated type the trait declares Copy (`type
        // Buf: Copy`): the parameter standing for it copies
        for b in out.iter() {
            for (k, &a) in b.args.iter().enumerate() {
                if let TyKind::Param(p @ 0..64) = *self.kind(a) {
                    if self.traits[b.tr as usize].supers.iter().any(|s| s.tr == COPY && matches!(*self.kind(s.ty), TyKind::Param(q) if q == k as u32 + 1)) {
                        copy |= 1u64 << p;
                    }
                }
            }
        }
        (sc, n, copy, out)
    }

    /// Bounds `bs`' associated types (`T: Deref`'s Target): fresh
    /// parameters from `base + n`, after the written ones, named `T::Target`
    /// in `sc` (made a scope of its own under `parent` first).
    fn name_assoc(&mut self, bs: &mut [Bound], from: usize, parent: ScopeId, sc: &mut ScopeId, base: u32, n: &mut u32) {
        for i in from..bs.len() {
            for k in 0..bs[i].args.len() {
                let TyKind::Param(h @ HOLE..) = *self.kind(bs[i].args[k]) else { continue };
                // G13: the same supertrait's associated type at another bound
                // on the type (`I: ExactSizeIterator + DoubleEndedIterator`'s
                // Item): its parameter, or the type written there
                let key = self.assoc_key(&bs[i], k);
                // (G189: or at the enclosing trait's or impl's)
                if let Some(t) = bs.iter().chain(self.fn_outer.iter()).flat_map(|b| (0..b.args.len()).map(move |q| (b, q))).find(|&(b, q)| !matches!(*self.kind(b.args[q]), TyKind::Param(HOLE..)) && self.assoc_key(b, q) == key).map(|(b, q)| b.args[q]) {
                    bs[i].args[k] = t;
                    continue;
                }
                // G115: or an associated type's own bound's, at a bound on
                // its owner (IntoIterator's `IntoIter: Iterator<Item =
                // Self::Item>`, `where U::IntoIter: DoubleEndedIterator`)
                let mut via = None;
                'b: for b in bs.iter() {
                    for s in self.traits[b.tr as usize].supers.iter() {
                        if let (true, &TyKind::Param(j @ 1..), Some(&v)) = (s.tr == key.0, self.kind(s.ty), s.args.get(key.1)) {
                            if b.args.get(j as usize - 1) == Some(&key.2) {
                                via = Some((v, core::iter::once(b.ty).chain(b.args.iter().copied()).collect::<Vec<_>>()));
                                break 'b;
                            }
                        }
                    }
                }
                if let Some((v, full)) = via {
                    let t = self.tcx.subst(v, &full);
                    if !matches!(*self.kind(t), TyKind::Param(HOLE..)) {
                        bs[i].args[k] = t;
                        continue;
                    }
                }
                if *sc == parent {
                    let m = self.module_of(parent);
                    *sc = self.new_scope(Some(parent), m);
                }
                let p = self.ty(TyKind::Param(base + *n));
                *n += 1;
                bs[i].args[k] = p;
                let name = self.traits[bs[i].tr as usize].assoc[(h - HOLE) as usize];
                self.assoc_env.push((*sc, key.2, name, p));
            }
        }
    }

    /// Bound `b`'s argument `k`, an associated type, as (the trait and
    /// position it is declared at: its own, or a Self supertrait's; the
    /// type it is of).
    #[inline(never)]
    fn assoc_key(&self, b: &Bound, k0: usize) -> (u32, usize, TyId) {
        let (mut tr, mut k) = (b.tr, k0);
        'up: loop {
            let ti = &self.traits[tr as usize];
            if k >= (ti.declared + ti.own_assoc) as usize {
                for s in ti.supers.iter() {
                    // (Self's, or a parameter's: G102's `S: Cat` in `Tr<S>`)
                    if let (Some(j), &TyKind::Param(i)) = (s.args.iter().position(|&a| *self.kind(a) == TyKind::Param(1 + k as u32)), self.kind(s.ty)) {
                        if i > ti.declared {
                            continue;
                        }
                        (tr, k) = (s.tr, j);
                        continue 'up;
                    }
                }
            }
            break;
        }
        (tr, k, self.assoc_owner(b, k0))
    }

    /// Expression `e` as a const parameter (plan 3.9): its slot.
    pub fn const_param(&self, ast: &Ast, e: crate::syntax::ast::ExprId, scope: ScopeId) -> Option<u32> {
        let crate::syntax::ast::ExprKind::Path(p) = ast[e].kind else { return None };
        self.const_param_path(ast, p, scope)
    }

    /// As `const_param`, of a path (G209: `f::<N>()` parses `N` a type).
    pub fn const_param_path(&self, ast: &Ast, p: PathId, scope: ScopeId) -> Option<u32> {
        let [s] = ast.list(ast[p].segs) else { return None };
        match self.lookup(scope, s.name, Ns::Value) {
            Some(Def::Prim(t)) if s.args.is_none() && ast[p].qself.is_none() => match *self.kind(t) {
                TyKind::Param(i) => Some(i),
                _ => None,
            },
            _ => None,
        }
    }

    /// `T::Name` (ast type `t`) as a parameter's associated type, if it is one.
    fn assoc_path_of(&mut self, ast: &Ast, t: ast::TyId, sc: ScopeId, self_ty: Option<TyId>, file: FileId) -> Option<TyId> {
        let ast::TyKind::Path(p) = ast[t].kind else { return None };
        self.assoc_path(ast, p, sc, self_ty, file)?
    }

    /// An associated type path (`T::Name`, `Self::Name`, `<T as Tr>::Name`):
    /// its type, or Some(None) after an error; None if `p` isn't one.
    fn assoc_path(&mut self, ast: &Ast, p: PathId, scope: ScopeId, self_ty: Option<TyId>, file: FileId) -> Option<Option<TyId>> {
        let path = ast[p];
        let segs = ast.list(path.segs);
        let psp = ast.path_sp(p);
        let qp = path.qpos as usize;
        let (owner, tr, name) = match (path.qself, segs) {
            // (G177: `<I as std::iter::Iterator>::Item`, modules first)
            (Some(q), [.., t, n]) if qp >= 1 && segs.len() == qp + 1 => {
                let tr = self.trait_at(scope, &segs[..qp])?;
                (self.resolve_ty(ast, q, scope, self_ty, file, None), Some((tr, t.args)), n.name)
            }
            (None, [t, n]) if t.args.is_none() && n.args.is_none() => {
                let owner = match self.lookup(scope, t.name, Ns::Type) {
                    _ if t.name == sym::SELF_UPPER => self_ty?,
                    Some(Def::Prim(x)) if matches!(*self.kind(x), TyKind::Param(_)) => x,
                    _ => return None,
                };
                (owner, None, n.name)
            }
            _ => return None,
        };
        if let Some(v) = self.assoc_named(scope, owner, name) {
            return Some(Some(v));
        }
        // `<X as Tr>::Name` of a concrete X: its impl's
        if let Some((tr, ga)) = tr {
            let pos = self.traits[tr as usize].assoc.iter().position(|&a| a == name);
            let d = self.traits[tr as usize].declared as usize;
            let mut pre = Vec::new();
            if let Some(GenericArgs::Angle(l)) = ga.map(|g| ast[g]) {
                for g in ast.list(l).to_vec() {
                    if let GenericArg::Type(x) = g {
                        pre.push(self.resolve_ty(ast, x, scope, self_ty, file, None));
                    }
                }
            }
            while pre.len() < d && self.traits[tr as usize].self_defaults & (1u64 << pre.len()) != 0 {
                pre.push(owner);
            }
            if let Some(v) = pos.and_then(|k| self.project(owner, tr, &pre, d + k, &[])) {
                return Some(Some(v));
            }
        }
        // Known (G22): an ADT's bound's associated types are holes, so a
        // field can't name one (`struct P<I: Iterator> { x: Option<I::Item> }`,
        // std's Peekable); rustc accepts it.
        if self.in_adt {
            self.unsupported(file, psp, "an associated type of a struct's or enum's parameter");
        } else {
            let m = cat(&["associated type `", self.sy.str(name), "` not found for `", &self.ty_str(owner), "`"]);
            self.error(file, psp, Some("E0220"), m);
        }
        Some(None)
    }

    /// The type whose associated type argument `k` of bound `b` is: b.ty,
    /// or for one inherited from an associated type's own bound
    /// (`type I: It;`'s Item), that associated type (its argument).
    fn assoc_owner(&self, b: &Bound, k: usize) -> TyId {
        let ti = &self.traits[b.tr as usize];
        if k >= (ti.declared + ti.own_assoc) as usize {
            let want = TyKind::Param(1 + k as u32);
            for s in ti.supers.iter() {
                if s.args.iter().any(|&a| *self.kind(a) == want) {
                    if let TyKind::Param(i @ 1..) = *self.kind(s.ty) {
                        return b.args[i as usize - 1];
                    }
                    break;
                }
            }
        }
        b.ty
    }

    /// G6: ADT `a`'s hidden parameters (its bounds' associated types:
    /// `Peekable<I>`'s `I::Item`) after the `args` written, each the
    /// projection: a parameter's bound's in `scope`, an impl's for a known
    /// type, else a fresh variable (unit outside a body).
    /// 3.8: a type an `extern "C"` signature may have (scalars and raw
    /// pointers; G226: fn pointers, a word, a C one's by `c_scalar` too).
    fn c_scalar(&self, t: TyId) -> bool {
        // (G235: an enum with a C or an integer repr, without data)
        t == self.p.unit
            || match *self.tcx.kind(t) {
                TyKind::Adt(a, _) => self.tcx.adt(a).repr != 0 && self.tcx.adt(a).variants.iter().all(|v| v.fields.is_empty()),
                ref k => matches!(k, TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Float(_) | TyKind::RawPtr(..) | TyKind::FnPtr(..) | TyKind::Never),
            }
    }

    pub fn adt_hidden(&mut self, a: AdtId, args: &mut Vec<TyId>, scope: ScopeId, mut inf: Option<&mut Infer>) {
        let (n, g) = (self.adtinfo[a.0 as usize].params as usize, self.tcx.adts[a.0 as usize].generics as usize);
        if g <= n || args.len() != n {
            return;
        }
        let bs = self.adt_bounds.iter().find(|x| x.0 == a).map(|x| x.1.clone()).unwrap_or_default();
        args.resize(g, self.p.unit);
        for b in bs {
            let d = self.traits[b.tr as usize].declared as usize;
            for j in d..b.args.len() {
                let TyKind::Param(p) = *self.kind(b.args[j]) else { continue };
                let p = p as usize;
                if p < n || p >= g {
                    continue;
                }
                let owner = self.assoc_owner(&b, j);
                let owner = self.tcx.subst(owner, args);
                let name = self.traits[b.tr as usize].assoc.get(j - d).copied();
                let v = match (matches!(self.kind(owner), TyKind::Param(_)), inf.as_ref().is_some_and(|i| i.has_vars(&self.tcx, owner))) {
                    (true, _) => name.and_then(|x| self.assoc_named(scope, owner, x)),
                    (_, true) => None,
                    _ => {
                        let pre: Vec<TyId> = b.args[..d].iter().map(|&x| self.tcx.subst(x, args)).collect();
                        // (G219: `[T]` of a signature's T: its impl's header)
                        self.project(owner, b.tr, &pre, j, &[]).or_else(|| if super::mono::has_param(&self.tcx, owner) { self.project_header(owner, b.tr, &pre, j) } else { None })
                    }
                };
                args[p] = v.or_else(|| inf.as_deref_mut().map(|i| i.new_var(super::infer::VarKind::Gen))).unwrap_or(self.p.unit);
            }
        }
    }

    /// An alias's type: `t` itself, or (a marker, `Param(ALIAS + k)`)
    /// alias k's, resolved now if it isn't yet: over its own parameters,
    /// `Param(0..)`.
    fn alias_ty(&mut self, ast: &Ast, t: TyId) -> TyId {
        let TyKind::Param(p @ ALIAS..HOLE) = *self.kind(t) else { return t };
        let k = (p - ALIAS) as usize;
        let (it, sc, done) = self.aliases[k];
        // (resolved: std's too, whose item is in std's Ast, not this one)
        if let Some(r) = done.filter(|&r| r != t) {
            return r;
        }
        let item = ast[it];
        let file = self.scope_file(sc);
        let err = self.p.unit;
        // (its own marker while it is resolved: met again, a cycle)
        if done.is_some() {
            let m = cat(&["cycle detected when expanding type alias `", self.sy.str(item.name.unwrap_or(sym::UNDERSCORE)), "`"]);
            self.error(file, item.sp, Some("E0391"), m);
            self.aliases[k].2 = Some(err);
            return err;
        }
        let ItemKind::TypeAlias(ta) = item.kind else { return err };
        let ta = ast[ta];
        self.aliases[k].2 = Some(t);
        let (asc, _, _, _) = self.type_params(ast, ta.generics, sc, 0, None, false, file);
        let r = match ta.ty {
            Some(x) => self.resolve_ty(ast, x, asc, None, file, None),
            None => err,
        };
        if self.aliases[k].2 == Some(t) {
            self.aliases[k].2 = Some(r);
        }
        self.aliases[k].2.unwrap_or(err)
    }

    /// `ty`'s associated type `name` as scope `sc` (or a parent) names it.
    pub fn assoc_named(&self, sc: ScopeId, ty: TyId, name: Sym) -> Option<TyId> {
        let mut s = Some(sc);
        while let Some(id) = s {
            if let Some(e) = self.assoc_env.iter().find(|e| e.0 == id && e.1 == ty && e.2 == name) {
                return Some(e.3);
            }
            s = self.scopes.parent(id);
        }
        None
    }

    /// The bounds on type `t` (a `Param`): its Copy bit (the return value;
    /// `Sized` is implied) and its trait bounds, into `out`.
    #[allow(clippy::too_many_arguments)]
    fn param_bounds(&mut self, ast: &Ast, bounds: ast::List<ast::Bound>, t: TyId, sc: ScopeId, self_ty: Option<TyId>, file: FileId, _sp: Sp, out: &mut Vec<Bound>) -> u64 {
        let mut bits = 0u64;
        for b in ast.list(bounds).to_vec() {
            let ast::Bound::Trait(hr, maybe, path) = b else { continue };
            if hr.len > 0 {
                self.unsupported(file, ast.path_sp(path), "a higher-ranked `for<'a>` bound");
                continue;
            }
            if maybe {
                // `?Sized`: rsc doesn't track sizedness (but G208's
                // unsized_params, for an impl's bare-parameter self type)
                continue;
            }
            match self.trait_ref_for(ast, path, sc, self_ty, Some(t), file) {
                Some((COPY, _)) => {
                    if let TyKind::Param(n) = *self.kind(t) {
                        if n < 64 {
                            bits |= 1u64 << n;
                        }
                    }
                }
                Some((tr, _)) if tr == SIZED => {}
                Some((tr, args)) => {
                    if let TyKind::Param(n @ 0..64) = *self.kind(t) {
                        if self.copy_implied(tr, 0) {
                            bits |= 1u64 << n;
                        }
                    }
                    let b = Bound { ty: t, tr, args };
                    if !out.contains(&b) {
                        out.push(b);
                    }
                }
                None => {}
            }
        }
        bits
    }

    /// Whether `Self: tr` implies `Self: Copy` (a supertrait's).
    fn copy_implied(&self, tr: u32, depth: u32) -> bool {
        depth < 16 && self.traits[tr as usize].supers.iter().any(|s| *self.kind(s.ty) == TyKind::Param(0) && (s.tr == COPY || self.copy_implied(s.tr, depth + 1)))
    }

    /// The trait a bound or an impl names, with its arguments: `COPY` and
    /// `SIZED` for the built-in markers. Reports E0404, E0405 and E0107.
    pub fn trait_ref(&mut self, ast: &Ast, path: PathId, sc: ScopeId, self_ty: Option<TyId>, file: FileId) -> Option<(u32, Vec<TyId>)> {
        self.trait_ref_for(ast, path, sc, self_ty, self_ty, file)
    }

    /// As `trait_ref`, `for_ty` being the type it is a bound on (or the
    /// impl's self type): the value of its `= Self` defaults.
    pub fn trait_ref_for(&mut self, ast: &Ast, path: PathId, sc: ScopeId, self_ty: Option<TyId>, for_ty: Option<TyId>, file: FileId) -> Option<(u32, Vec<TyId>)> {
        let segs = ast.list(ast[path].segs);
        let last = *segs.last()?;
        let psp = ast.path_sp(path);
        let d = self.resolve_path(ast, path, sc, Ns::Type, self_ty, file, false);
        let tr = match d {
            Some(Def::Trait(t)) => t,
            Some(_) => {
                let m = cat(&["expected trait, found type `", self.sy.str(last.name), "`"]);
                self.error(file, psp, Some("E0404"), m);
                return None;
            }
            None => {
                let n = self.sy.get(last.name);
                if n == b"Copy" {
                    return Some((COPY, Vec::new()));
                }
                // (G241: Send and Sync too, markers every type meets until
                // a structural check: a !Send use is a missed error)
                if n == b"Sized" || n == b"Send" || n == b"Sync" {
                    return Some((SIZED, Vec::new()));
                }
                const STD: &[&[u8]] = &[
                    b"Clone", b"PartialEq", b"Eq", b"PartialOrd", b"Ord", b"Default", b"Hash", b"Iterator", b"IntoIterator",
                    b"From", b"Into", b"AsRef", b"AsMut", b"Add", b"Sub", b"Mul", b"Div", b"Rem", b"Neg", b"Not", b"Deref", b"DerefMut",
                    b"Index", b"IndexMut", b"Fn", b"FnMut", b"FnOnce", b"Unpin", b"ToString", b"Error",
                ];
                if STD.contains(&n) {
                    self.unsupported(file, psp, "this standard library trait (until M5's std-lite and derives)");
                } else {
                    let m = cat(&["cannot find trait `", self.sy.str(last.name), "` in this scope"]);
                    self.error(file, psp, Some("E0405"), m);
                }
                return None;
            }
        };
        let want = self.traits[tr as usize].declared as usize;
        let mut args = Vec::new();
        // `Deref<Target = u8>`: by associated type
        let assoc = self.traits[tr as usize].assoc.clone();
        let mut bound: Vec<Option<TyId>> = alloc::vec![None; assoc.len()];
        if let Some(ga) = last.args {
            match ast[ga] {
                GenericArgs::Angle(l) => {
                    for g in ast.list(l).to_vec() {
                        match g {
                            GenericArg::Type(x) => args.push(self.resolve_ty(ast, x, sc, self_ty, file, None)),
                            GenericArg::Lifetime(_) => {}
                            GenericArg::Binding(n, x) => match assoc.iter().position(|&a| a == n) {
                                Some(k) => bound[k] = Some(self.resolve_ty(ast, x, sc, self_ty, file, None)),
                                None => {
                                    let m = cat(&["associated type `", self.sy.str(n), "` not found for `", self.sy.str(self.traits[tr as usize].name), "`"]);
                                    self.error(file, psp, Some("E0220"), m);
                                }
                            },
                            _ => {
                                self.unsupported(file, psp, "an associated type constraint");
                                return None;
                            }
                        }
                    }
                }
                // `Fn(A, B) -> C`: `Fn<(A, B), Output = C>`
                GenericArgs::Paren(ps, r) if self.fn_kind(tr).is_some() => {
                    let ts = ast.list(ps).iter().map(|&x| self.resolve_ty(ast, x, sc, self_ty, file, None)).collect();
                    args.push(self.ty(TyKind::Tuple(ts)));
                    bound[0] = Some(r.map_or(self.p.unit, |x| self.resolve_ty(ast, x, sc, self_ty, file, None)));
                }
                _ => {
                    self.error(file, psp, Some("E0214"), String::from("parenthesized type parameters may only be used with a `Fn` trait"));
                    return None;
                }
            }
        }
        // `PartialEq` for `PartialEq<Self>`
        let defs = self.traits[tr as usize].self_defaults;
        while args.len() < want && defs & (1u64 << args.len()) != 0 {
            match for_ty {
                Some(t) => args.push(t),
                None => break,
            }
        }
        if args.len() != want {
            let m = cat(&["wrong number of generic arguments: expected ", &num(want as u64), ", found ", &num(args.len() as u64)]);
            self.error(file, psp, Some("E0107"), m);
            return None;
        }
        // the associated types not bound: HOLEs, for the caller to fill
        for (k, b) in bound.into_iter().enumerate() {
            let t = b.unwrap_or_else(|| self.ty(TyKind::Param(HOLE + k as u32)));
            args.push(t);
        }
        Some((tr, args))
    }

    #[allow(clippy::too_many_arguments)]
    fn new_fn(&mut self, ast: &Ast, it: ItemId, fd: ast::FnId, name: Sym, prefix: &str, file: FileId, scope: ScopeId, self_ty: Option<TyId>) -> FnId {
        let item = ast[it];
        let decl = ast[fd];
        let base = cat(&["rs.", prefix, self.sy.str(name)]);
        let symbol = self.unique_symbol(&base);
        let body = match decl.body {
            Some(b) => match ast[b] {
                AstBody::Lazy(sp) => Some(sp),
                AstBody::Parsed(_) => None,
            },
            None => None,
        };
        let unit = self.p.unit;
        self.tcx.fns.push(FnDef {
            name,
            symbol,
            kind: FnKind::Local,
            params: Vec::new(),
            ret: unit,
            diverges: false,
            regions: None,
            span: item.sp,
            file,
            generics: 0,
            copy_params: 0,
            instance_of: None,
        });
        self.fninfo.push(FnInfo { src: FnSrc::User, body, file, scope, params: Vec::new(), self_ty, lts: None, parent_generics: 0, bounds: Vec::new() });
        FnId(self.tcx.fns.len() as u32 - 1)
    }

    #[allow(clippy::too_many_arguments)]
    fn new_adt(&mut self, ast: &Ast, it: ItemId, name: Sym, kind: AdtKind, vs: Vec<(Sym, i64)>, ctors: Vec<CtorKind>, file: FileId) -> AdtId {
        let item = ast[it];
        let (mut debug, mut copy, mut eq, mut clone, mut total, mut pord, mut ord, mut dflt) = (false, false, false, false, false, false, false, None);
        let mut hash = false;
        let (mut repr, mut repr_c) = (0, false);
        for a in ast.list(item.attrs) {
            if let AttrKind::Normal { meta: Some(m), .. } = a.kind {
                if let Meta::List(p, list) = ast[m] {
                    // G235: `#[repr(C)]` (a struct's layout is C's already:
                    // declaration order) and an enum's integer tag
                    if self.path_is(ast, p, b"repr") {
                        for &mi in ast.list(list) {
                            let w = match ast[mi] {
                                Meta::Word(w) => ast.list(ast[w].segs).last().map_or(&b""[..], |s| self.sy.get(s.name)),
                                _ => b"",
                            };
                            match w {
                                b"C" => repr_c = true,
                                b"transparent" | b"Rust" => {}
                                b"u8" | b"i8" => repr = 1,
                                b"u16" | b"i16" => repr = 2,
                                b"u32" | b"i32" | b"usize" | b"isize" => repr = 4,
                                _ => self.unsupported(file, a.sp, "this `#[repr]`"),
                            }
                        }
                    }
                    if self.path_is(ast, p, b"derive") {
                        for &mi in ast.list(list) {
                            if let Meta::Word(w) = ast[mi] {
                                let segs = ast.list(ast[w].segs);
                                if let Some(last) = segs.last() {
                                    match self.sy.get(last.name) {
                                        b"Debug" => debug = true,
                                        b"Copy" => copy = true,
                                        b"PartialEq" => eq = true,
                                        b"Clone" => clone = true,
                                        b"Eq" => total = true,
                                        b"PartialOrd" => pord = true,
                                        b"Ord" => ord = true,
                                        b"Default" => dflt = Some(0),
                                        b"Hash" => hash = true,
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // an enum's Default: its one `#[default]` variant, a unit one
        if let (Some(_), ItemKind::Enum(_, evs)) = (dflt, item.kind) {
            let evs = ast.list(evs);
            let (mut n, mut first) = (0, 0);
            for (i, v) in evs.iter().enumerate().rev() {
                if self.word_attr(ast, v.attrs, b"default") {
                    n += 1;
                    first = i;
                }
            }
            dflt = Some(first as u32);
            let (sp, code, m) = match n {
                0 => (item.sp, Some("E0665"), "`#[derive(Default)]` on enum with no `#[default]`"),
                1 if !matches!(evs[first].data, VariantData::Unit) => (evs[first].sp, None, "the `#[default]` attribute may only be used on unit enum variants"),
                1 => (item.sp, None, ""),
                _ => (item.sp, None, "multiple declared defaults"),
            };
            if !m.is_empty() {
                self.error(file, sp, code, String::from(m));
            }
        }
        let variants = vs.into_iter().map(|(n, d)| VariantDef { name: n, fields: Vec::new(), discr: d }).collect();
        if repr_c && repr == 0 && kind == AdtKind::Enum {
            repr = 4;
        }
        self.tcx.adts.push(AdtDef { name, kind, variants, is_copy: copy, has_drop: false, drop_fn: None, span: item.sp, file, generics: 0, repr });
        self.adtinfo.push(AdtInfo { derive_debug: debug, derive_eq: eq, derive_clone: clone, derive_total_eq: total, derive_pord: pord, derive_ord: ord, derive_default: dflt, derive_hash: hash, ctors, params: 0, lifetimes: 0, copy_params: 0 });
        AdtId(self.tcx.adts.len() as u32 - 1)
    }

    #[allow(clippy::too_many_arguments)]
    fn new_const(&mut self, ast: &Ast, name: Sym, body: Option<ast::BodyId>, file: FileId, scope: ScopeId, self_ty: Option<TyId>, sp: Sp, need: bool) -> ConstId {
        let body = match body {
            Some(b) => match ast[b] {
                AstBody::Lazy(s) => Some(s),
                AstBody::Parsed(_) => None,
            },
            None => None,
        };
        if body.is_none() && need {
            self.error(file, sp, None, String::from("a constant needs a value"));
        }
        let unit = self.p.unit;
        self.consts.push(ConstInfo { name, ty: unit, body, file, scope, self_ty, val: CState::Todo, sp, is_static: false, mutable: false, data: None, init: None });
        ConstId(self.consts.len() as u32 - 1)
    }

    /// G82: an associated const's fn: a trait's declaration (no body) or an
    /// impl's (synthesized: the const's value), generic as its trait or
    /// impl, its `'static` references the caller's.
    #[allow(clippy::too_many_arguments)]
    fn const_fn(&mut self, name: Sym, prefix: &str, c: ConstId, g: u32, copy: u64, file: FileId, scope: ScopeId, self_ty: Option<TyId>, bounds: Vec<Bound>, span: Sp, body: bool) -> FnId {
        let symbol = self.unique_symbol(&cat(&["rs.", prefix, self.sy.str(name)]));
        let ret = self.p.unit;
        let regions = Some(crate::ty::SigRegions::default());
        self.tcx.fns.push(FnDef { name, symbol, kind: FnKind::Local, params: Vec::new(), ret, diverges: false, regions, span, file, generics: g, copy_params: copy, instance_of: None });
        self.fninfo.push(FnInfo { src: FnSrc::AssocConst(c), body: None, file, scope, params: Vec::new(), self_ty, lts: None, parent_generics: g, bounds });
        let f = FnId(self.tcx.fns.len() as u32 - 1);
        if body {
            self.synth.push(f);
        }
        f
    }

    /// G105: whether inherent item `d`'s impl self type may be `t` (an impl
    /// with `k` parameters).
    fn same_impl_ty(&self, d: Def, t: TyId, k: u32) -> bool {
        let is = match d {
            Def::Fn(f) => self.fninfo[f.0 as usize].self_ty,
            Def::Const(c) => self.consts[c.0 as usize].self_ty,
            _ => None,
        };
        is.is_none_or(|is| super::traits::overlap(&self.tcx, &[is], &[t], 64, k))
    }

    /// G82: the index of trait `tr`'s associated const `name`.
    fn trait_const(&self, tr: u32, name: Sym) -> Option<usize> {
        self.traits[tr as usize].items.iter().position(|x| x.name == name && matches!(self.fninfo[x.decl.0 as usize].src, FnSrc::AssocConst(_)))
    }

    /// G82: the one trait impl const named `name` of ADT `a` (`Tri::N`),
    /// as a const; None if none or several (a call then, picked by type).
    fn impl_const(&self, a: AdtId, name: Sym) -> Option<Def> {
        let mut hit = None;
        for i in 0..self.impls.len() {
            // (by the head first: a library impl decodes only if it is a's)
            if !matches!(*self.kind(self.impls.self_ty(i)), TyKind::Adt(b, _) if b == a) {
                continue;
            }
            let im = &self.impls[i];
            let Some(k) = self.traits[im.tr as usize].items.iter().position(|x| x.name == name) else { continue };
            if let Some(FnSrc::AssocConst(c)) = im.methods[k].map(|f| self.fninfo[f.0 as usize].src) {
                if hit.is_some() {
                    return None;
                }
                hit = Some(Def::Const(c));
            }
        }
        hit
    }

    /// Whether item `it` has the attribute `#[name]`.
    fn word_attr(&self, ast: &Ast, attrs: ast::List<ast::Attr>, name: &[u8]) -> bool {
        ast.list(attrs).iter().any(|a| match a.kind {
            AttrKind::Normal { meta: Some(m), .. } => matches!(ast[m], Meta::Word(w) if self.path_is(ast, w, name)),
            _ => false,
        })
    }

    fn path_is(&self, ast: &Ast, p: PathId, name: &[u8]) -> bool {
        let segs = ast.list(ast[p].segs);
        segs.len() == 1 && self.sy.get(segs[0].name) == name
    }

    // ------------------------------------------------------------ use

    /// Resolves one use tree into `scope`. With `report` false, failures
    /// are left for a second round.
    /// `base_name`: the last name of the path `base` came from (what
    /// `{self}` in a nested import binds).
    #[allow(clippy::too_many_arguments)]
    fn use_tree(&mut self, ast: &Ast, u: UseTreeId, scope: ScopeId, base: Option<Def>, base_name: Option<Sym>, file: FileId, report: bool) -> bool {
        let tree = ast[u];
        let segs: Vec<ast::PathSeg> = ast.list(ast[tree.prefix].segs).to_vec();
        let mut cur = base;
        let mut cur_name = base_name;
        for (i, seg) in segs.iter().enumerate() {
            let last = i + 1 == segs.len();
            if last {
                if let UseKind::Simple(rename) = tree.kind {
                    // `use a::b::{self}` binds `b`
                    let own = if seg.name == sym::SELF_LOWER && i == 0 { cur_name.unwrap_or(seg.name) } else { seg.name };
                    let name = rename.unwrap_or(own);
                    let mut found = false;
                    for ns in [Ns::Type, Ns::Value] {
                        if let Some(d) = self.use_step(cur, seg.name, scope, ns) {
                            // (a nested import retried in the second round
                            // finds its own earlier bindings)
                            if name != sym::UNDERSCORE && self.lookup_in(scope, name, ns) != Some(d) {
                                self.define(scope, name, ns, d, file, tree.sp);
                            }
                            found = true;
                        }
                    }
                    if !found && report {
                        self.unresolved_import(cur, seg, file);
                    }
                    return found || report;
                }
            }
            match self.use_step(cur, seg.name, scope, Ns::Type) {
                Some(d) => {
                    cur = Some(d);
                    cur_name = Some(seg.name);
                }
                None => {
                    if report {
                        self.unresolved_import(cur, seg, file);
                    }
                    return report;
                }
            }
        }
        match tree.kind {
            UseKind::Glob => {
                match cur {
                    Some(Def::Mod(m)) => {
                        let sc = self.mods[m.0 as usize].scope;
                        let names = self.scopes.names(sc).clone();
                        for (n, ns, d) in names {
                            if self.lookup_in(scope, n, ns).is_none() {
                                self.define(scope, n, ns, d, file, tree.sp);
                            }
                        }
                    }
                    Some(Def::Adt(a)) if self.tcx.adt(a).kind == AdtKind::Enum => {
                        let n = self.tcx.adt(a).variants.len();
                        // (both namespaces, as rustc: `B { x }` is a type path, G47)
                        for v in 0..n * 2 {
                            let (name, ns) = (self.tcx.adt(a).variants[v / 2].name, [Ns::Value, Ns::Type][v % 2]);
                            if self.lookup_in(scope, name, ns).is_none() {
                                self.define(scope, name, ns, Def::Variant(a, v as u32 / 2), file, tree.sp);
                            }
                        }
                    }
                    _ => {
                        if !report {
                            return false;
                        }
                        self.unsupported(file, tree.sp, "this glob import");
                    }
                }
                true
            }
            UseKind::Nested(list) => {
                let mut ok = true;
                for &sub in ast.list(list) {
                    ok &= self.use_tree(ast, sub, scope, cur, cur_name, file, report);
                }
                ok
            }
            UseKind::Simple(_) => true,
        }
    }

    /// E0432, or "not supported" for the parts of `std` rsc doesn't have.
    fn unresolved_import(&mut self, cur: Option<Def>, seg: &ast::PathSeg, file: FileId) {
        if let Some(Def::Mod(m)) = cur {
            if self.std_mods.contains(&m) {
                // (G241: the compiler-known markers resolve by name in a
                // bound: `use std::marker::Send;` imports nothing)
                if !matches!(self.sy.get(seg.name), b"Copy" | b"Sized" | b"Send" | b"Sync") {
                    self.unsupported(file, seg.sp, "this part of the standard library");
                }
                return;
            }
        }
        let m = cat(&["unresolved import `", self.sy.str(seg.name), "`"]);
        self.error(file, seg.sp, Some("E0432"), m);
    }

    fn use_step(&self, cur: Option<Def>, name: Sym, scope: ScopeId, ns: Ns) -> Option<Def> {
        match cur {
            None => {
                if name == sym::CRATE {
                    return Some(Def::Mod(ModId(0)));
                }
                if name == sym::SELF_LOWER {
                    return Some(Def::Mod(self.module_of(scope)));
                }
                if name == sym::SUPER {
                    return self.mods[self.module_of(scope).0 as usize].parent.map(Def::Mod);
                }
                self.lookup(scope, name, ns)
            }
            Some(Def::Mod(m)) => {
                if name == sym::SUPER {
                    return self.mods[m.0 as usize].parent.map(Def::Mod);
                }
                if name == sym::SELF_LOWER {
                    return Some(Def::Mod(m));
                }
                self.lookup_in(self.mods[m.0 as usize].scope, name, ns)
            }
            // `use e::Enum::{self, A}`: `self` is the enum (a type)
            Some(d @ Def::Adt(_)) if name == sym::SELF_LOWER => (ns == Ns::Type).then_some(d),
            Some(Def::Adt(a)) => {
                let ad = self.tcx.adt(a);
                if ad.kind != AdtKind::Enum {
                    return None;
                }
                ad.variants.iter().position(|v| v.name == name).map(|v| Def::Variant(a, v as u32))
            }
            _ => None,
        }
    }

    // ------------------------------------------------------------ headers

    fn adt_header(&mut self, ast: &Ast, it: ItemId, a: AdtId, sc: ScopeId) {
        let item = ast[it];
        let file = item.file;
        if let ItemKind::Enum(_, vs) = item.kind {
            let mut next: i64 = 0;
            let isz = self.p.isize_;
            for (i, v) in ast.list(vs).to_vec().iter().enumerate() {
                let d = match v.disc {
                    Some(e) => match self.eval_in(ast, e, sc, None, file, isz) {
                        Some(CVal::Int(x)) => x as i64,
                        _ => next,
                    },
                    None => next,
                };
                if self.tcx.adts[a.0 as usize].variants[..i].iter().any(|x| x.discr == d) {
                    self.error(file, v.sp, Some("E0081"), String::from("discriminant value assigned more than once"));
                }
                self.tcx.adts[a.0 as usize].variants[i].discr = d;
                next = d.wrapping_add(1);
            }
        }
        let datas: Vec<VariantData> = match item.kind {
            ItemKind::Struct(_, d) | ItemKind::Union(_, d) => alloc::vec![d],
            ItemKind::Enum(_, vs) => ast.list(vs).iter().map(|v| v.data).collect(),
            _ => return,
        };
        let mut tys: Vec<Vec<(ast::TyId, TyId)>> = Vec::new();
        for (vi, d) in datas.iter().enumerate() {
            tys.push(Vec::new());
            let fl = match *d {
                VariantData::Unit => continue,
                VariantData::Tuple(l) | VariantData::Named(l) => l,
            };
            let mut fields = Vec::new();
            for f in ast.list(fl) {
                let t = self.resolve_ty(ast, f.ty, sc, None, file, None);
                tys[vi].push((f.ty, t));
                if let Some(n) = f.name {
                    if fields.iter().any(|x: &FieldDef| x.name == Some(n)) {
                        let m = cat(&["field `", self.sy.str(n), "` is already declared"]);
                        self.error(file, f.sp, Some("E0124"), m);
                    }
                }
                fields.push(FieldDef { name: f.name, ty: t });
            }
            self.tcx.adts[a.0 as usize].variants[vi].fields = fields;
        }
        self.adt_regions(ast, it, a, &tys);
    }

    /// `trait Tr<T>: Super { fn m(&self) -> T; fn d(&self) { .. } }`: its
    /// declarations are generic FnDefs (`Param(0)` = Self, then the
    /// trait's parameters, then the method's), bounded by `Self: Tr<T>`.
    fn trait_header(&mut self, ast: &Ast, it: ItemId, t: u32, sc: ScopeId, prefix: &str, pend: &mut Pending) {
        let item = ast[it];
        let file = item.file;
        let ItemKind::Trait(td) = item.kind else { return };
        let td = ast[td];
        if td.is_unsafe || td.is_auto {
            self.unsupported(file, item.sp, "an `unsafe` or `auto` trait");
        }
        let self_t = self.ty(TyKind::Param(0));
        let ae = self.assoc_env.len();
        let (mut tsc, n0, mut tcopy, mut tbounds) = self.type_params(ast, td.generics, sc, 1, Some(self_t), true, file);
        let n = ast.list(ast.generics(td.generics).params).iter().filter(|g| matches!(g.kind, ast::GenericParamKind::Type(..))).count() as u32;
        self.traits[t as usize].declared = n;
        self.traits[t as usize].generics = n;
        // its associated types: `Param(1 + n + k)`, `Self::Name` here
        let mut assoc: Vec<Sym> = Vec::new();
        let mut abounds = Vec::new();
        for &sub in ast.list(td.items) {
            let si = ast[sub];
            if let ItemKind::TypeAlias(ta) = si.kind {
                let ta = ast[ta];
                if ta.ty.is_some() || ta.generics.is_some() {
                    self.unsupported(file, si.sp, "an associated type with a default or generics");
                }
                abounds.push((assoc.len() as u32, ta.bounds, si.sp));
                assoc.push(si.name.unwrap_or(sym::UNDERSCORE));
            }
        }
        let own = assoc.len() as u32;
        // G102: the parameters' bounds' associated types (`S: Cat`'s
        // `S::Output`), after the own ones: inherited, each impl's from
        // its argument's impl (fill_inherited), as a supertrait's
        let mut moved = Vec::new();
        if n0 > n {
            let map: Vec<TyId> = (0..1 + n0).map(|i| self.ty(TyKind::Param(if i > n { i + own } else { i }))).collect();
            for e in self.assoc_env[ae..].iter_mut() {
                if let TyKind::Param(i) = *self.tcx.kind(e.3) {
                    if i > n && i <= n0 {
                        assoc.push(e.2);
                        e.3 = map[i as usize];
                    }
                }
            }
            for b in tbounds.iter_mut() {
                b.ty = self.tcx.subst(b.ty, &map);
                for a in b.args.iter_mut() {
                    *a = self.tcx.subst(*a, &map);
                }
                if b.args.iter().any(|&a| matches!(*self.tcx.kind(a), TyKind::Param(i) if i > n + own)) {
                    moved.push(b.clone());
                }
            }
            let hi = !0u64 << (n + 1).min(63);
            tcopy = tcopy & !hi | (tcopy & hi).checked_shl(own).unwrap_or(0);
        }
        if tsc == sc && own > 0 {
            let m = self.module_of(sc);
            tsc = self.new_scope(Some(sc), m);
        }
        for (k, &a) in assoc.iter().enumerate().take(own as usize) {
            let p = self.ty(TyKind::Param(1 + n + k as u32));
            self.assoc_env.push((tsc, self_t, a, p));
        }
        // (the `= Self` defaults: set before the headers)
        let mut i = 0u32;
        for gp in ast.list(ast.generics(td.generics).params) {
            let ast::GenericParamKind::Type(_, def) = gp.kind else { continue };
            if def.is_some() && (i >= 64 || self.traits[t as usize].self_defaults & (1u64 << i) == 0) {
                self.unsupported(file, gp.sp, "a default type parameter other than `Self`");
            }
            i += 1;
        }
        let mut supers = moved;
        let mut scopy = self.param_bounds(ast, td.supertraits, self_t, tsc, Some(self_t), file, item.sp, &mut supers);
        // `trait Step: Copy`: a supertrait bound too (`T: Step` copies)
        if scopy & 1 != 0 {
            supers.push(Bound { ty: self_t, tr: COPY, args: Vec::new() });
        }
        // the associated types' own bounds (`type I: It<Item = Self::Item>`):
        // supertrait bounds of `Self::I`, implied where `Self: Tr` is
        for (k, bs, sp) in abounds {
            let at = self.ty(TyKind::Param(1 + n + k));
            let c = self.param_bounds(ast, bs, at, tsc, Some(self_t), file, sp, &mut supers);
            // G129: `type Buf: Copy`, as `trait Step: Copy` (a bound's
            // `T::Buf` copies: generic_bounds)
            if (1 + n + k) < 64 && c & (1u64 << (1 + n + k)) != 0 {
                supers.push(Bound { ty: at, tr: COPY, args: Vec::new() });
            }
            scopy |= c;
        }
        // the bounds' unnamed associated types: parameters too (inherited),
        // named under their bound's type (`Self::Target`, `Self::I::Item`)
        for b in supers.iter_mut() {
            for k in 0..b.args.len() {
                if let TyKind::Param(h) = *self.kind(b.args[k]) {
                    if h >= HOLE {
                        if tsc == sc {
                            let m = self.module_of(sc);
                            tsc = self.new_scope(Some(sc), m);
                        }
                        let p = self.ty(TyKind::Param(1 + n + assoc.len() as u32));
                        b.args[k] = p;
                        let a = self.traits[b.tr as usize].assoc[(h - HOLE) as usize];
                        assoc.push(a);
                        self.assoc_env.push((tsc, b.ty, a, p));
                    }
                }
            }
        }
        let n = n + assoc.len() as u32;
        let ti = &mut self.traits[t as usize];
        ti.generics = n;
        ti.own_assoc = own;
        ti.assoc = assoc;
        if supers.iter().any(|b| b.tr == t) {
            let m = cat(&["cycle detected when computing the super predicates of `", self.sy.str(self.traits[t as usize].name), "`"]);
            self.error(file, item.sp, Some("E0391"), m);
            supers.retain(|b| b.tr != t);
        }
        self.traits[t as usize].supers = supers;
        let targs: Vec<TyId> = (1..=n).map(|i| self.ty(TyKind::Param(i))).collect();
        let mut bounds = alloc::vec![Bound { ty: self_t, tr: t, args: targs }];
        bounds.extend(tbounds);
        let tname = String::from(self.sy.str(self.traits[t as usize].name));
        let pre = cat(&[prefix, &tname, "."]);
        // G154: the trait's lifetimes, numbered first in its methods'
        let il = self.impl_lts(ast, td.generics, None, self_t, tsc, file, pend);
        for &sub in ast.list(td.items) {
            let si = ast[sub];
            let name = si.name.unwrap_or(sym::UNDERSCORE);
            match si.kind {
                ItemKind::Fn(fd) => {
                    if self.traits[t as usize].items.iter().any(|x| x.name == name) {
                        let m = cat(&["the name `", self.sy.str(name), "` is defined multiple times"]);
                        self.error(file, si.sp, Some("E0428"), m);
                        continue;
                    }
                    let f = self.new_fn(ast, sub, fd, name, &pre, file, tsc, Some(self_t));
                    let self_kind = self.self_kind(ast, fd, file);
                    let has_default = ast[fd].body.is_some();
                    let idx = self.traits[t as usize].items.len() as u32;
                    self.traits[t as usize].items.push(TraitItem { name, decl: f, has_default, self_kind, sized: self_sized(ast, ast[fd].generics, &self.sy) });
                    self.trait_decls.insert(f, (t, idx));
                    pend.fns.push(PendFn { it: sub, f, sc: tsc, self_ty: Some(self_t), il, ig: (1 + n, tcopy | scopy), bounds: bounds.clone(), decl: true });
                }
                ItemKind::TypeAlias(_) => {}
                // G82: its declaration a fn (`T::N` in a generic body calls
                // it, mono picks the impl's), its default a const
                ItemKind::Const(_, body) => {
                    let c = self.new_const(ast, name, body, file, tsc, Some(self_t), si.sp, false);
                    let f = self.const_fn(name, &pre, c, 1 + n, tcopy | scopy, file, tsc, Some(self_t), bounds.clone(), si.sp, false);
                    let idx = self.traits[t as usize].items.len() as u32;
                    self.traits[t as usize].items.push(TraitItem { name, decl: f, has_default: body.is_some(), self_kind: SelfKind::None, sized: false });
                    self.trait_decls.insert(f, (t, idx));
                    pend.consts.push((sub, c, tsc, Some(self_t)));
                    pend.const_fns.push((f, c, None));
                }
                _ => self.unsupported(file, si.sp, "this item in a trait"),
            }
        }
    }

    /// `self`, `&self`, `&mut self` or none (an explicit `self: Ty` is
    /// set by fn_header).
    fn self_kind(&mut self, ast: &Ast, fd: ast::FnId, _file: FileId) -> SelfKind {
        match ast[fd].self_param {
            None => SelfKind::None,
            Some(sp) => match sp.kind {
                AstSelf::Value => SelfKind::Value,
                AstSelf::Ref(_, Mutability::Not) => SelfKind::Ref,
                AstSelf::Ref(_, Mutability::Mut) => SelfKind::RefMut,
                // (fn_header resolves it and sets the kind: `Self`, `&Self`,
                // `&mut Self` or `Box<Self>`, G139)
                AstSelf::Explicit(_) => SelfKind::Value,
            },
        }
    }

    /// G139: the kind of `self: rt` in method `f` of self type `st`, on its
    /// TraitItem or Method: `Self`, `&Self`, `&mut Self` or `Box<Self>`.
    /// Others (`Rc<Self>`, `Pin<&mut Self>`, `&Box<Self>`) are unsupported.
    fn explicit_self(&mut self, f: FnId, rt: TyId, st: TyId, file: FileId, sp: Sp) {
        let k = match *self.tcx.kind(rt) {
            _ if rt == st => SelfKind::Value,
            TyKind::Ref(m, x) if x == st => if m == Mutbl::Not { SelfKind::Ref } else { SelfKind::RefMut },
            TyKind::Adt(b, ref xs) if Some(b) == self.tcx.lang.boxed && xs.first() == Some(&st) => SelfKind::Boxed,
            _ => {
                self.unsupported(file, sp, "this `self` type");
                return;
            }
        };
        if let Some(&(t, i)) = self.trait_decls.get(&f) {
            self.traits[t as usize].items[i as usize].self_kind = k;
        } else if let Some(m) = self.methods.iter_mut().find(|m| m.def == Def::Fn(f)) {
            m.self_kind = k;
        }
    }

    /// `impl<..> Copy for A<..>` over A's parameters (G104), the impl's
    /// Copy bits `icopy`. G129: the arguments that must be Copy are the
    /// ones it bounds so and the hidden ones (`impl<R: Tr> Copy for H<R>` of
    /// an `R::Buf` field: `R::Buf`'s, at each use, not R's), when every
    /// field is Copy so; else all, as derive's (`impl<T> Copy for W<T>` of a
    /// `T` field, rustc's E0204: never a bitwise copy of a String).
    #[inline(never)]
    fn copy_impl(&mut self, a: AdtId, args: &[TyId], icopy: u64) {
        self.tcx.adts[a.0 as usize].is_copy = true;
        let (n, g) = (self.adtinfo[a.0 as usize].params, self.tcx.adts[a.0 as usize].generics.min(64));
        // (only when the impl's parameters are A's, in order: `impl<R> ..
        // for H<R>`, its hidden ones included)
        if args.len() != g as usize || args.iter().enumerate().any(|(j, &t)| !matches!(*self.kind(t), TyKind::Param(q) if q == j as u32)) {
            return;
        }
        let mut m = 0u64;
        for j in 0..g {
            if j >= n || icopy & (1u64 << j) != 0 {
                m |= 1u64 << j;
            }
        }
        if m.count_ones() < g && self.tcx.adt(a).variants.iter().all(|v| v.fields.iter().all(|f| self.tcx.is_copy_in(f.ty, m))) {
            self.tcx.copy_args.push((a, m));
        }
    }

    /// `impl<T: B> Tr<U> for Ty<T> { .. }`: an `ImplInfo`, its methods
    /// checked against the trait's (E0046, E0407, E0201; signatures once
    /// the headers are done), and coherence (E0117, E0119).
    fn trait_impl(&mut self, ast: &Ast, it: ItemId, tr_path: PathId, sc: ScopeId, prefix: &str, pend: &mut Pending) {
        let item = ast[it];
        let file = item.file;
        let ItemKind::Impl(im) = item.kind else { return };
        let im = ast[im];
        if im.negative {
            self.unsupported(file, item.sp, "a negative impl");
            return;
        }
        self.const_ok = true;
        let (mut isc, k, icopy, ibounds) = self.type_params(ast, im.generics, sc, 0, None, true, file);
        let unsized_ok = unsized_params(ast, im.generics);
        self.const_ok = false;
        let self_ty = self.resolve_ty(ast, im.self_ty, isc, None, file, None);
        let Some((tr, mut targs)) = self.trait_ref(ast, tr_path, isc, Some(self_ty), file) else { return };
        // G104: `impl Copy for W {}` (or `impl<T: Copy> Copy for W<T>`) of a
        // crate's ADT, over its parameters: as `#[derive(Copy)]`
        // G241: `unsafe impl Send for P {}` (or Sync): a no-op
        if tr == SIZED {
            return;
        }
        if tr == COPY {
            match *self.kind(self_ty) {
                TyKind::Adt(a, ref args) if !self.is_std_adt(a) && im.items.len == 0 && args.iter().all(|&t| matches!(self.kind(t), TyKind::Param(_))) => {
                    let args = args.clone();
                    self.copy_impl(a, &args, icopy);
                }
                _ => self.unsupported(file, item.sp, "this `impl Copy` (use `#[derive(Clone, Copy)]`)"),
            }
            return;
        }
        if self.fn_kind(tr).is_some() {
            self.error(file, item.sp, Some("E0183"), String::from("manual implementations of `Fn`, `FnMut` and `FnOnce` are experimental"));
            return;
        }
        // `type Name = T;`: the trait's own associated types (the
        // supertraits' come from their impls, below)
        let (d, own) = (self.traits[tr as usize].declared as usize, self.traits[tr as usize].own_assoc as usize);
        if !self.traits[tr as usize].assoc.is_empty() && isc == sc {
            let m = self.module_of(sc);
            isc = self.new_scope(Some(sc), m);
        }
        let mut amissing: Vec<String> = Vec::new();
        for &sub in ast.list(im.items) {
            let si = ast[sub];
            let ItemKind::TypeAlias(ta) = si.kind else { continue };
            let name = si.name.unwrap_or(sym::UNDERSCORE);
            let pos = self.traits[tr as usize].assoc[..own].iter().position(|&a| a == name);
            let (Some(pos), Some(t)) = (pos, ast[ta].ty) else {
                let m = cat(&["type `", self.sy.str(name), "` is not a member of trait `", self.sy.str(self.traits[tr as usize].name), "`"]);
                self.error(file, si.sp, Some("E0437"), m);
                continue;
            };
            let v = self.resolve_ty(ast, t, isc, Some(self_ty), file, None);
            targs[d + pos] = v;
            self.assoc_env.push((isc, self_ty, name, v));
        }
        for p in 0..own {
            if super::traits::has_hole(&self.tcx, targs[d + p]) {
                amissing.push(cat(&["`", self.sy.str(self.traits[tr as usize].assoc[p]), "`"]));
                targs[d + p] = self.p.unit;
            }
        }
        if self.traits[tr as usize].assoc.len() > own {
            pend.inherit.push((self.impls.len(), isc));
        }
        let tname = String::from(self.sy.str(self.traits[tr as usize].name));
        let fmt = self.traits[tr as usize].fmt;
        if fmt.is_some() {
            // (G133: a dyn too, `impl Debug for dyn Shape`)
            let local = matches!(*self.kind(self_ty), TyKind::Adt(a, _) if !self.is_std_adt(a)) || matches!(*self.kind(self_ty), TyKind::Dyn(..));
            if !local {
                let what = if matches!(*self.kind(self_ty), TyKind::Adt(..)) { "types defined outside of the crate" } else { "primitive types" };
                let m = cat(&["only traits defined in the current crate can be implemented for ", what, ": `", &self.ty_str(self_ty), "`"]);
                self.error(file, item.sp, Some("E0117"), m);
                return;
            }
        }
        if tr == self.drop_trait && !self.drop_impl_ok(self_ty, k, icopy, &ibounds, file, item.sp) {
            return;
        }
        let derived = fmt == Some(FmtTrait::Debug) && matches!(*self.kind(self_ty), TyKind::Adt(a, _) if self.adtinfo[a.0 as usize].derive_debug);
        let std = self.is_std_file(file);
        let clash = derived
            || {
                let mine: Vec<TyId> = core::iter::once(self_ty).chain(targs.iter().copied()).collect();
                (0..self.impls.len()).any(|i| {
                    if self.impls.tr(i) != tr {
                        return false;
                    }
                    let o = &self.impls[i];
                    let theirs: Vec<TyId> = core::iter::once(o.self_ty).chain(o.trait_args.iter().copied()).collect();
                    let n = theirs.len().min(mine.len());
                    let (og, ob) = (o.generics, o.bounds.clone());
                    // (G133: `impl Tr for dyn X` beside a blanket over a
                    // bare parameter, Sized in rustc: no overlap)
                    let sized_split = matches!((self.kind(o.self_ty), self.kind(self_ty)), (TyKind::Dyn(..), TyKind::Param(_)) | (TyKind::Param(_), TyKind::Dyn(..)));
                    o.tr == tr && !sized_split && super::traits::overlap(&self.tcx, &theirs, &mine[..n], og, k) && !self.excludes(&theirs, og, &ob, &mine[..n], k, &ibounds, std)
                })
            };
        if clash {
            let m = cat(&["conflicting implementations of trait `", &tname, "` for type `", &self.ty_str(self_ty), "`"]);
            self.error(file, item.sp, Some("E0119"), m);
            return;
        }
        let tyname = match *self.kind(self_ty) {
            TyKind::Adt(a, _) => String::from(self.sy.str(self.tcx.adt(a).name)),
            _ => String::from("impl"),
        };
        let pre = cat(&[prefix, &tyname, ".", &tname, "."]);
        let nitems = self.traits[tr as usize].items.len();
        let mut methods: Vec<Option<FnId>> = alloc::vec![None; nitems];
        let mut own: Vec<(usize, ConstId)> = Vec::new();
        let il = self.impl_lts(ast, im.generics, Some(im.self_ty), self_ty, isc, file, pend);
        if let Some(i) = il {
            for &sub in ast.list(im.items) {
                if let (ItemKind::TypeAlias(ta), Some(n)) = (ast[sub].kind, ast[sub].name) {
                    pend.impl_lts[i as usize].assoc.extend(ast[ta].ty.map(|t| (n, t)));
                }
            }
        }
        let mut dargs = alloc::vec![self_ty];
        dargs.extend_from_slice(&targs);
        for &sub in ast.list(im.items) {
            let si = ast[sub];
            let name = si.name.unwrap_or(sym::UNDERSCORE);
            match si.kind {
                ItemKind::Fn(fd) => {
                    let Some(i) = self.traits[tr as usize].items.iter().position(|x| x.name == name) else {
                        let m = cat(&["method `", self.sy.str(name), "` is not a member of trait `", &tname, "`"]);
                        self.error(file, si.sp, Some("E0407"), m);
                        continue;
                    };
                    if methods[i].is_some() {
                        let m = cat(&["duplicate definitions with name `", self.sy.str(name), "`"]);
                        self.error(file, si.sp, Some("E0201"), m);
                        continue;
                    }
                    let f = self.new_fn(ast, sub, fd, name, &pre, file, isc, Some(self_ty));
                    methods[i] = Some(f);
                    let decl = self.traits[tr as usize].items[i].decl;
                    pend.fns.push(PendFn { it: sub, f, sc: isc, self_ty: Some(self_ty), il, ig: (k, icopy), bounds: ibounds.clone(), decl: false });
                    pend.sig_checks.push((f, decl, dargs.clone(), k));
                }
                ItemKind::TypeAlias(_) => {}
                ItemKind::Const(_, body) if self.trait_const(tr, name).is_some() => {
                    let i = self.trait_const(tr, name).unwrap_or(0);
                    if own.iter().any(|x| x.0 == i) {
                        let m = cat(&["duplicate definitions with name `", self.sy.str(name), "`"]);
                        self.error(file, si.sp, Some("E0201"), m);
                        continue;
                    }
                    let c = self.new_const(ast, name, body, file, isc, Some(self_ty), si.sp, true);
                    pend.consts.push((sub, c, isc, Some(self_ty)));
                    own.push((i, c));
                }
                _ => {
                    let m = cat(&["`", self.sy.str(name), "` is not a member of trait `", &tname, "`"]);
                    self.error(file, si.sp, Some("E0407"), m);
                }
            }
        }
        // G82: each const's fn: the impl's const, or a copy of the trait's
        // default (its `Self` this impl's)
        for i in 0..nitems {
            let it = &self.traits[tr as usize].items[i];
            let (name, has, decl) = (it.name, it.has_default, it.decl);
            let FnSrc::AssocConst(d) = self.fninfo[decl.0 as usize].src else { continue };
            let (c, from) = match own.iter().find(|x| x.0 == i) {
                Some(&(_, c)) => (c, None),
                None if has => {
                    let ci = &self.consts[d.0 as usize];
                    let (body, cfile, csc, csp) = (ci.body, ci.file, ci.scope, ci.sp);
                    let unit = self.p.unit;
                    self.consts.push(ConstInfo { name, ty: unit, body, file: cfile, scope: csc, self_ty: Some(self_ty), val: CState::Todo, sp: csp, is_static: false, mutable: false, data: None, init: None });
                    (ConstId(self.consts.len() as u32 - 1), Some((d, dargs.clone())))
                }
                None => continue,
            };
            let sp = self.consts[c.0 as usize].sp;
            let f = self.const_fn(name, &pre, c, k, icopy, file, isc, Some(self_ty), ibounds.clone(), sp, true);
            methods[i] = Some(f);
            pend.const_fns.push((f, c, from));
        }
        if !amissing.is_empty() {
            // (its methods' signatures mention the missing types)
            pend.sig_checks.retain(|c| !methods.contains(&Some(c.0)));
        }
        let mut missing = amissing;
        missing.extend(self.traits[tr as usize].items.iter().zip(methods.iter()).filter(|(x, m)| m.is_none() && !x.has_default).map(|(x, _)| cat(&["`", self.sy.str(x.name), "`"])));
        if !missing.is_empty() {
            let m = cat(&["not all trait items implemented, missing: ", &missing.join(", ")]);
            self.error(file, item.sp, Some("E0046"), m);
        }
        if tr == self.drop_trait {
            if let (TyKind::Adt(a, _), Some(Some(f))) = (self.kind(self_ty).clone(), methods.first()) {
                let ad = &mut self.tcx.adts[a.0 as usize];
                ad.has_drop = true;
                ad.drop_fn = Some(*f);
            }
        }
        self.impls.push(ImplInfo { tr, trait_args: targs, self_ty, generics: k, copy_params: icopy, unsized_ok, bounds: ibounds, methods, file, sp: item.sp });
    }

    /// `impl Drop` is for a struct or enum of the crate (E0120), for all
    /// of its parameters (`impl<T> Drop for S<T>`, E0366), with no bounds
    /// of its own beyond the ADT's `T: Copy` (E0367), and not for a Copy
    /// type (E0184).
    fn drop_impl_ok(&mut self, self_ty: TyId, k: u32, copy: u64, bounds: &[Bound], file: FileId, sp: Sp) -> bool {
        let TyKind::Adt(a, args) = self.kind(self_ty).clone() else {
            let m = cat(&["the `Drop` trait may only be implemented for local structs, enums, and unions: `", &self.ty_str(self_ty), "`"]);
            self.error(file, sp, Some("E0120"), m);
            return false;
        };
        if self.is_std_adt(a) {
            let m = cat(&["only traits defined in the current crate can be implemented for types defined outside of the crate: `", &self.ty_str(self_ty), "`"]);
            self.error(file, sp, Some("E0117"), m);
            return false;
        }
        // (k counts the bounds' associated types too)
        let generic = args.len() <= k as usize && args.iter().enumerate().all(|(i, &t)| *self.kind(t) == TyKind::Param(i as u32));
        if !generic {
            self.error(file, sp, Some("E0366"), String::from("`Drop` impls cannot be specialized"));
            return false;
        }
        let ab = self.adt_bounds.iter().find(|x| x.0 == a).map_or(&[][..], |x| &x.1[..]);
        // the struct's own bounds (a hole: the impl's associated type)
        let same = |b: &Bound, x: &Bound| b.ty == x.ty && b.tr == x.tr && b.args.iter().zip(x.args.iter()).all(|(&p, &q)| p == q || matches!(self.tcx.kind(q), TyKind::Param(HOLE..)));
        if bounds.iter().any(|b| !ab.iter().any(|x| same(b, x))) || copy & !self.adtinfo[a.0 as usize].copy_params != 0 {
            self.error(file, sp, Some("E0367"), String::from("`Drop` impl requires bounds the struct does not have"));
            return false;
        }
        if self.tcx.adt(a).is_copy {
            let m = String::from("the trait `Copy` cannot be implemented for this type; the type has a destructor");
            self.error(file, sp, Some("E0184"), m);
            return false;
        }
        true
    }

    /// The supertraits' associated types of the impls in `pend.inherit`
    /// (`impl DerefMut for W`'s Target: `W: Deref`'s), from their impls;
    /// then the signature checks waiting on them.
    fn fill_inherited(&mut self, pend: &mut Pending) {
        for (i, isc) in core::mem::take(&mut pend.inherit) {
            let (tr, st) = (self.impls[i].tr, self.impls[i].self_ty);
            let env = self.impls[i].bounds.clone();
            let env = self.bound_closure(&env);
            for s in 0..self.traits[tr as usize].supers.len() {
                let b = self.traits[tr as usize].supers[s].clone();
                if b.tr == COPY {
                    continue;
                }
                let mut sargs = alloc::vec![st];
                sargs.extend_from_slice(&self.impls[i].trait_args);
                let bt = self.tcx.subst(b.ty, &sargs);
                let sd = self.traits[b.tr as usize].declared as usize;
                let pre: Vec<TyId> = b.args[..sd].iter().map(|&t| self.tcx.subst(t, &sargs)).collect();
                for j in sd..b.args.len() {
                    let TyKind::Param(p) = *self.kind(b.args[j]) else { continue };
                    let v = self.project_in(bt, b.tr, &pre, j, &env, self.impls[i].copy_params).unwrap_or(self.p.unit);
                    self.impls[i].trait_args[p as usize - 1] = v;
                    let name = self.traits[b.tr as usize].assoc[j - sd];
                    self.assoc_env.push((isc, bt, name, v));
                }
            }
        }
        for c in pend.sig_checks.iter_mut() {
            if c.2.iter().any(|&t| super::traits::has_hole(&self.tcx, t)) {
                // (c.0 is the crate's: the crate's impls)
                if let Some(im) = (self.impls.lib_len()..self.impls.len()).map(|i| &self.impls[i]).find(|im| im.methods.contains(&Some(c.0))) {
                    c.2.truncate(1);
                    c.2.extend_from_slice(&im.trait_args);
                }
            }
        }
    }

    /// Each impl's supertraits hold for its self type (E0277).
    fn check_impl_supers(&mut self, from: usize) {
        for i in from..self.impls.len() {
            let (tr, st, ta) = (self.impls[i].tr, self.impls[i].self_ty, self.impls[i].trait_args.clone());
            let mut sargs = alloc::vec![st];
            sargs.extend_from_slice(&ta);
            let env = self.impls[i].bounds.clone();
            let env = self.bound_closure(&env);
            let copy = self.impls[i].copy_params;
            for k in 0..self.traits[tr as usize].supers.len() {
                let b = self.traits[tr as usize].supers[k].clone();
                let bt = self.tcx.subst(b.ty, &sargs);
                let ba: Vec<TyId> = b.args.iter().map(|&t| self.tcx.subst(t, &sargs)).collect();
                if !self.implements(bt, b.tr, &ba, &env, copy) {
                    let m = cat(&["the trait bound `", &self.ty_str(bt), ": ", self.trait_name(b.tr), "` is not satisfied"]);
                    let (file, sp) = (self.impls[i].file, self.impls[i].sp);
                    self.error(file, sp, Some("E0277"), m);
                }
            }
        }
    }

    /// Option, Result, fmt::Error and the runtime records: not the crate's.
    fn is_std_adt(&self, a: AdtId) -> bool {
        Some(a) == self.tcx.lang.option || Some(a) == self.tcx.lang.result || Some(a) == self.fmt_error || Some(a) == self.formatter || Some(a) == self.spec_adt
    }

    fn impl_header(&mut self, ast: &Ast, it: ItemId, sc: ScopeId, prefix: &str, pend: &mut Pending) {
        let item = ast[it];
        let file = item.file;
        let ItemKind::Impl(im) = item.kind else { return };
        let im = ast[im];
        if let Some(tr) = im.trait_ref {
            self.trait_impl(ast, it, tr, sc, prefix, pend);
            return;
        }
        // `impl<T> Pair<T>`: the impl's type parameters, Param(0..k)
        self.const_ok = true;
        let (sc, k, icopy, ibounds) = self.type_params(ast, im.generics, sc, 0, None, true, file);
        self.const_ok = false;
        let self_ty = self.resolve_ty(ast, im.self_ty, sc, None, file, None);
        let adt = match *self.kind(self_ty) {
            TyKind::Adt(a, _) => a,
            // (dyn draft 3.4.1: `impl dyn Tr { .. }`)
            TyKind::Dyn(..) => {
                self.unsupported(file, item.sp, "an inherent `impl` for a `dyn`");
                return;
            }
            _ => {
                let m = cat(&["cannot define inherent `impl` for `", &self.ty_str(self_ty), "`"]);
                self.error(file, item.sp, Some("E0116"), m);
                return;
            }
        };
        let tname = String::from(self.sy.str(self.tcx.adt(adt).name));
        let pre = cat(&[prefix, &tname, "."]);
        let il = self.impl_lts(ast, im.generics, Some(im.self_ty), self_ty, sc, file, pend);
        for &sub in ast.list(im.items) {
            let si = ast[sub];
            let name = si.name.unwrap_or(sym::UNDERSCORE);
            // (G105: impls of one ADT whose self types can't be equal, as
            // `W<&'a T>` and `W<&'a mut T>`, may share a name)
            if self.methods.iter().any(|m| m.adt == adt && m.name == name && self.same_impl_ty(m.def, self_ty, k)) {
                let m = cat(&["duplicate definitions with name `", self.sy.str(name), "`"]);
                self.error(file, si.sp, Some("E0592"), m);
                continue;
            }
            match si.kind {
                ItemKind::Fn(fd) => {
                    let f = self.new_fn(ast, sub, fd, name, &pre, file, sc, Some(self_ty));
                    let sk = self.self_kind(ast, fd, file);
                    self.methods.push(Method { adt, name, def: Def::Fn(f), self_kind: sk });
                    pend.fns.push(PendFn { it: sub, f, sc, self_ty: Some(self_ty), il, ig: (k, icopy), bounds: ibounds.clone(), decl: false });
                }
                ItemKind::Const(_, body) => {
                    let c = self.new_const(ast, name, body, file, sc, Some(self_ty), si.sp, true);
                    self.methods.push(Method { adt, name, def: Def::Const(c), self_kind: SelfKind::None });
                    pend.consts.push((sub, c, sc, Some(self_ty)));
                }
                _ => self.unsupported(file, si.sp, "this item in an impl"),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fn_header(&mut self, ast: &Ast, pf: &mut PendFn, il: Option<&ImplLts>) {
        let (it, f, sc, self_ty, ig) = (pf.it, pf.f, pf.sc, pf.self_ty, pf.ig);
        let item = ast[it];
        let file = item.file;
        let ItemKind::Fn(fd) = item.kind else { return };
        let decl = ast[fd];
        // the fn's own type parameters, after its impl's
        self.fn_outer = core::mem::take(&mut pf.bounds);
        // (G209: a fn's `const N: usize` too)
        self.const_ok = true;
        let (mut fsc, mut n, mut copy, mut own) = self.type_params(ast, decl.generics, sc, ig.0, self_ty, true, file);
        self.const_ok = false;
        // `impl Trait` parameters (4.12): anonymous type parameters, after
        // the written ones (not in a turbofish), with their bounds
        let mut found = Vec::new();
        for p in ast.list(decl.params) {
            let mut t = p.ty;
            loop {
                match ast[t].kind {
                    ast::TyKind::Ref(_, _, x) | ast::TyKind::Paren(x) => t = x,
                    ast::TyKind::ImplTrait(bs) => break found.push((t, bs)),
                    _ => break,
                }
            }
        }
        if !found.is_empty() && fsc == sc {
            let m = self.module_of(sc);
            fsc = self.new_scope(Some(sc), m);
        }
        let k0 = own.len();
        for (at, bs) in found {
            let t = self.ty(TyKind::Param(ig.0 + n));
            n += 1;
            copy |= self.param_bounds(ast, bs, t, fsc, self_ty, file, ast[at].sp, &mut own);
            self.impl_params.push((at, t));
        }
        for b in own[k0..].iter_mut() {
            for k in 0..b.args.len() {
                if let TyKind::Param(h) = *self.kind(b.args[k]) {
                    if h >= HOLE {
                        let p = self.ty(TyKind::Param(ig.0 + n));
                        n += 1;
                        b.args[k] = p;
                        let name = self.traits[b.tr as usize].assoc[(h - HOLE) as usize];
                        let owner = self.assoc_owner(b, k);
                        self.assoc_env.push((fsc, owner, name, p));
                    }
                }
            }
        }
        let written = ast.list(ast.generics(decl.generics).params).iter().filter(|g| !matches!(g.kind, ast::GenericParamKind::Lifetime(..))).count() as u32;
        if n > written {
            self.hidden.push((f, n - written));
        }
        let sc = fsc;
        {
            let mut bounds = core::mem::take(&mut self.fn_outer);
            bounds.extend(own);
            let fi = &mut self.fninfo[f.0 as usize];
            fi.scope = sc;
            fi.parent_generics = ig.0;
            fi.bounds = bounds;
            let fdef = &mut self.tcx.fns[f.0 as usize];
            fdef.generics = ig.0 + n;
            fdef.copy_params = ig.1 | copy;
        }
        if decl.quals.is_async {
            self.unsupported(file, item.sp, "an `async fn`");
        }
        if decl.quals.is_unsafe {
            self.unsafe_fns.insert(f);
        }
        if decl.quals.abi.is_some_and(|a| a != sym::C) || decl.variadic {
            self.unsupported(file, item.sp, "an `extern` function");
        }
        if decl.body.is_none() && !pf.decl {
            self.error(file, item.sp, None, String::from("free function without a body"));
        }
        let mut params = Vec::new();
        let mut infos = Vec::new();
        if let Some(sp) = decl.self_param {
            let st = self_ty.unwrap_or(self.p.unit);
            let t = match sp.kind {
                AstSelf::Value => st,
                AstSelf::Ref(_, m) => self.ty(TyKind::Ref(mutbl(m), st)),
                AstSelf::Explicit(t) => {
                    let rt = self.resolve_ty(ast, t, sc, self_ty, file, None);
                    self.explicit_self(f, rt, st, file, sp.sp);
                    rt
                }
            };
            params.push(t);
            infos.push(ParamInfo { name: Some(sym::SELF_LOWER), mutable: sp.mutbl == Mutability::Mut, sp: sp.sp });
        }
        for p in ast.list(decl.params) {
            let t = self.resolve_ty(ast, p.ty, sc, self_ty, file, None);
            params.push(t);
            let pat = ast[p.pat];
            let info = match pat.kind {
                PatKind::Ident { by_ref: false, mutbl, name, sub: None } => {
                    ParamInfo { name: Some(name), mutable: mutbl == Mutability::Mut, sp: pat.sp }
                }
                PatKind::Wild => ParamInfo { name: None, mutable: false, sp: pat.sp },
                // G77: a pattern, parsed and bound with the body
                _ if decl.body.is_some() => {
                    self.param_pats.push((f, infos.len() as u32, pat.sp));
                    ParamInfo { name: None, mutable: false, sp: pat.sp }
                }
                _ => {
                    self.unsupported(file, pat.sp, "a pattern in a parameter");
                    ParamInfo { name: None, mutable: false, sp: pat.sp }
                }
            };
            infos.push(info);
        }
        // G35: `-> impl Tr` (a crate's fn, not a trait's): `Param(OPAQUE + k)`
        // until its body gives its type
        if let Some(mut t) = decl.ret.filter(|_| !pf.decl && !self.is_std_file(file) && !self.trait_decls.contains_key(&f)) {
            while let ast::TyKind::Paren(x) = ast[t].kind {
                t = x;
            }
            if let ast::TyKind::ImplTrait(bs) = ast[t].kind {
                let m = self.ty(TyKind::Param(OPAQUE + self.opaques.len() as u32));
                let mut ob = Vec::new();
                self.param_bounds(ast, bs, m, sc, self_ty, file, ast[t].sp, &mut ob);
                self.opaques.push((f, ob, 0, None));
                self.impl_params.push((t, m));
            }
        }
        let ret = match decl.ret {
            Some(t) => self.resolve_ty(ast, t, sc, self_ty, file, None),
            None => self.p.unit,
        };
        self.impl_params.clear();
        // a `dyn` by value (3.4.1)
        if let Some(&t) = params.iter().chain([&ret]).find(|&&t| matches!(self.kind(t), TyKind::Dyn(..))) {
            let m = cat(&["the size for values of type `", &self.ty_str(t), "` cannot be known at compilation time"]);
            self.error(file, item.sp, Some("E0277"), m);
        }
        let regions = self.sig_regions(ast, &decl, &params, ret, il, if pf.decl { None } else { self_ty }, f, file);
        let fdef = &mut self.tcx.fns[f.0 as usize];
        fdef.regions = regions;
        fdef.params = params;
        fdef.ret = ret;
        fdef.diverges = ret == self.p.never;
        self.fninfo[f.0 as usize].params = infos;
        if self.fninfo[f.0 as usize].body.is_some() {
            if self.is_std_file(file) && !self.opts.all_std {
                // checked once something needs it (`Sema::need`)
                self.lazy.insert(f);
            } else {
                self.queue.push(f);
            }
        }
    }

    // ------------------------------------------------------------ paths and types

    /// Resolves a path to a definition in namespace `ns` (the last segment's;
    /// earlier ones are in the type namespace). Reports E0412/E0425/E0433.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_path(&mut self, ast: &Ast, p: PathId, scope: ScopeId, ns: Ns, self_ty: Option<TyId>, file: FileId, report: bool) -> Option<Def> {
        let path = ast[p];
        if path.qself.is_some() {
            if report {
                self.unsupported(file, ast.path_sp(p), "a qualified path");
            }
            return None;
        }
        let segs = ast.list(path.segs);
        let n = segs.len();
        let mut cur: Option<Def> = None;
        // `std::process::exit` and `core::...`
        // `std::i32::MAX`: the primitive's module
        if n == 3 && matches!(self.lookup(scope, segs[0].name, Ns::Type), Some(Def::Mod(m)) if self.std_mods.first() == Some(&m)) {
            if let Some(Def::Prim(t)) = self.lookup(self.prelude, segs[1].name, Ns::Type) {
                if let Some(c) = self.prim_const(t, segs[2].name) {
                    return Some(Def::Const(c));
                }
            }
        }
        for (i, seg) in segs.iter().enumerate() {
            let last = i + 1 == n;
            let want = if last { ns } else { Ns::Type };
            // an alias of an ADT as the ADT: `fmt::Result::Ok(())` (rustc's
            // type_alias_enum_variants), its type arguments inferred, not
            // taken from the alias (fmt::Result, the one alias rsc has,
            // fixes them all)
            if let Some(Def::TyAlias(t)) = cur {
                if let TyKind::Adt(a, _) = *self.kind(t) {
                    cur = Some(Def::Adt(a));
                }
            }
            let next = match cur {
                None if path.global => self.lookup_in(self.mods[0].scope, seg.name, want),
                None => {
                    if seg.name == sym::CRATE {
                        Some(Def::Mod(ModId(0)))
                    } else if seg.name == sym::SELF_LOWER && !last {
                        Some(Def::Mod(self.module_of(scope)))
                    } else if seg.name == sym::SUPER {
                        self.mods[self.module_of(scope).0 as usize].parent.map(Def::Mod)
                    } else if seg.name == sym::SELF_UPPER {
                        match self_ty {
                            Some(t) => match *self.kind(t) {
                                TyKind::Adt(a, _) if want == Ns::Type => Some(Def::Adt(a)),
                                // `Self(..)` / `Self` as a constructor
                                TyKind::Adt(a, _) if self.tcx.adt(a).kind == AdtKind::Struct => {
                                    match self.adtinfo[a.0 as usize].ctors[0] {
                                        CtorKind::Named => None,
                                        _ => Some(Def::Variant(a, 0)),
                                    }
                                }
                                _ => Some(Def::Prim(t)),
                            },
                            None => {
                                if report {
                                    self.error(file, seg.sp, Some("E0411"), String::from("cannot find type `Self` in this scope"));
                                }
                                return None;
                            }
                        }
                    } else {
                        self.lookup(scope, seg.name, want)
                    }
                }
                Some(Def::Mod(m)) => {
                    if seg.name == sym::SUPER {
                        self.mods[m.0 as usize].parent.map(Def::Mod)
                    } else {
                        self.lookup_in(self.mods[m.0 as usize].scope, seg.name, want)
                    }
                }
                Some(Def::Adt(a)) => {
                    let ad = self.tcx.adt(a);
                    let v = if ad.kind == AdtKind::Enum { ad.variants.iter().position(|v| v.name == seg.name) } else { None };
                    match v {
                        Some(v) => Some(Def::Variant(a, v as u32)),
                        None if want == Ns::Value || !last => {
                            self.methods.iter().find(|m| m.adt == a && m.name == seg.name).map(|m| m.def).or_else(|| self.impl_const(a, seg.name))
                        }
                        None => None,
                    }
                }
                Some(Def::Prim(t)) => self.prim_const(t, seg.name).map(Def::Const),
                // `Tr::method`: the declaration
                Some(Def::Trait(t)) if want == Ns::Value => {
                    self.traits[t as usize].items.iter().find(|x| x.name == seg.name).map(|x| Def::Fn(x.decl))
                }
                Some(_) => None,
            };
            match next {
                Some(d) => cur = Some(d),
                None => {
                    if let Some(Def::Mod(m)) = cur {
                        if self.std_mods.contains(&m) {
                            if report {
                                self.unsupported(file, ast.path_sp(p), "this part of the standard library");
                            }
                            return None;
                        }
                    }
                    if report {
                        let nm = self.sy.str(seg.name);
                        let (code, what) = if !last {
                            ("E0433", "failed to resolve: use of undeclared type or module `")
                        } else if ns == Ns::Type {
                            ("E0412", "cannot find type `")
                        } else if i > 0 {
                            ("E0599", "no function or associated item named `")
                        } else {
                            ("E0425", "cannot find value `")
                        };
                        let m = cat(&[what, nm, if i > 0 && last && ns == Ns::Value { "` found" } else { "` in this scope" }]);
                        self.error(file, seg.sp, Some(code), m);
                    }
                    return None;
                }
            }
        }
        cur
    }

    /// The type an AST type denotes. `_` needs `inf` (inside bodies).
    pub fn resolve_ty(&mut self, ast: &Ast, t: ast::TyId, scope: ScopeId, self_ty: Option<TyId>, file: FileId, mut inf: Option<&mut Infer>) -> TyId {
        let ty = ast[t];
        // an error inside a body is a fresh variable: no follow-on errors
        let err = match (&ty.kind, inf.as_deref_mut()) {
            (ast::TyKind::Path(_) | ast::TyKind::TraitObject(_) | ast::TyKind::ImplTrait(_) | ast::TyKind::Macro(_) | ast::TyKind::Err, Some(i)) => {
                i.new_var(super::infer::VarKind::Gen)
            }
            _ => self.p.unit,
        };
        match ty.kind {
            ast::TyKind::Paren(x) => self.resolve_ty(ast, x, scope, self_ty, file, inf),
            ast::TyKind::Never => self.p.never,
            ast::TyKind::Tuple(l) => {
                let ts: Vec<ast::TyId> = ast.list(l).to_vec();
                let mut out = Vec::new();
                for x in ts {
                    out.push(self.resolve_ty(ast, x, scope, self_ty, file, inf.as_deref_mut()));
                }
                self.ty(TyKind::Tuple(out))
            }
            ast::TyKind::Ref(_, m, x) => {
                let x = self.resolve_ty(ast, x, scope, self_ty, file, inf);
                self.ty(TyKind::Ref(mutbl(m), x))
            }
            ast::TyKind::Ptr(m, x) => {
                let x = self.resolve_ty(ast, x, scope, self_ty, file, inf);
                self.ty(TyKind::RawPtr(mutbl(m), x))
            }
            ast::TyKind::Slice(x) => {
                let x = self.resolve_ty(ast, x, scope, self_ty, file, inf);
                self.ty(TyKind::Slice(x))
            }
            ast::TyKind::Array(x, n) => {
                let x = self.resolve_ty(ast, x, scope, self_ty, file, inf);
                // `[T; N]`, N an impl's const parameter: its marker
                if let Some(i) = self.const_param(ast, n, scope) {
                    return self.ty(TyKind::Array(x, crate::ty::LENP + i));
                }
                let len = match self.eval_in(ast, n, scope, self_ty, file, self.p.usize_) {
                    Some(CVal::Int(v)) if (0..=u32::MAX as i128).contains(&v) => v as u32,
                    _ => 0,
                };
                self.ty(TyKind::Array(x, len))
            }
            ast::TyKind::Infer => match inf {
                Some(i) => i.new_var(super::infer::VarKind::Gen),
                None => {
                    self.error(file, ty.sp, Some("E0121"), String::from("the placeholder `_` is not allowed within types on item signatures"));
                    err
                }
            },
            ast::TyKind::Fn(ft) => {
                let ft = ast[ft];
                if ft.hr.len > 0 {
                    self.unsupported(file, ty.sp, "a higher-ranked `for<'a>` type");
                }
                // (G226: `extern "C" fn(i32)` of scalars: rsc's own fn
                // pointer, the conventions agreeing there)
                if ft.abi.is_some_and(|a| a != sym::C) || ft.variadic {
                    self.unsupported(file, ty.sp, "an `extern` fn pointer type");
                }
                let ps: Vec<ast::TyId> = ast.list(ft.params).to_vec();
                let mut out = Vec::new();
                for x in ps {
                    out.push(self.resolve_ty(ast, x, scope, self_ty, file, inf.as_deref_mut()));
                }
                let r = match ft.ret {
                    Some(r) => self.resolve_ty(ast, r, scope, self_ty, file, inf),
                    None => self.p.unit,
                };
                if ft.abi.is_some() && !out.iter().chain([&r]).all(|&t| self.c_scalar(t)) {
                    self.unsupported(file, ty.sp, "an `extern` fn pointer type whose parameters or result aren't scalars or raw pointers");
                }
                self.ty(TyKind::FnPtr(out, r))
            }
            ast::TyKind::Path(p) => {
                let segs = ast.list(ast[p].segs);
                let last = segs.last().copied();
                // `Self`: the impl's type, its arguments included
                if let (Some(st), [seg]) = (self_ty, segs) {
                    if seg.name == sym::SELF_UPPER && seg.args.is_none() && ast[p].qself.is_none() {
                        return st;
                    }
                }
                // `T::Name`, `Self::Name`, `<T as Tr>::Name`: an associated type
                if let Some(t) = self.assoc_path(ast, p, scope, self_ty, file) {
                    return t.unwrap_or(err);
                }
                match self.resolve_path(ast, p, scope, Ns::Type, self_ty, file, true) {
                    Some(Def::Prim(t)) => t,
                    // an alias, its arguments put in (a generic one's
                    // missing ones inferred, or E0107; extra ones ignored)
                    Some(Def::TyAlias(t)) => {
                        let t = self.alias_ty(ast, t);
                        let n = alias_arity(&self.tcx, t);
                        if n == 0 {
                            return t;
                        }
                        let mut args = Vec::new();
                        if let Some(GenericArgs::Angle(l)) = last.and_then(|s| s.args).map(|g| ast[g]) {
                            for g in ast.list(l).to_vec() {
                                if let GenericArg::Type(x) = g {
                                    args.push(self.resolve_ty(ast, x, scope, self_ty, file, inf.as_deref_mut()));
                                }
                            }
                        }
                        while args.len() < n as usize {
                            let Some(i) = inf.as_deref_mut() else {
                                self.error(file, ty.sp, Some("E0107"), String::from("missing generics for type alias"));
                                return err;
                            };
                            args.push(i.new_var(super::infer::VarKind::Gen));
                        }
                        self.tcx.subst(t, &args)
                    }
                    Some(Def::Adt(a)) => {
                        let want = self.adtinfo[a.0 as usize].params;
                        let mut args = Vec::new();
                        if let Some(ga) = last.and_then(|s| s.args) {
                            if let GenericArgs::Angle(l) = ast[ga] {
                                let l: Vec<GenericArg> = ast.list(l).to_vec();
                                for g in l {
                                    match g {
                                        GenericArg::Type(x) => args.push(self.resolve_ty(ast, x, scope, self_ty, file, inf.as_deref_mut())),
                                        GenericArg::Lifetime(_) => {}
                                        _ => self.unsupported(file, ty.sp, "this generic argument"),
                                    }
                                }
                            }
                        }
                        if args.len() != want as usize {
                            if args.is_empty() && inf.is_some() {
                                for _ in 0..want {
                                    let v = inf.as_deref_mut().map(|i| i.new_var(super::infer::VarKind::Gen)).unwrap_or(err);
                                    args.push(v);
                                }
                            } else {
                                let m = cat(&[
                                    "wrong number of generic arguments: expected ",
                                    &num(want as u64),
                                    ", found ",
                                    &num(args.len() as u64),
                                ]);
                                self.error(file, ty.sp, Some("E0107"), m);
                                return err;
                            }
                        }
                        self.adt_hidden(a, &mut args, scope, inf.as_deref_mut());
                        self.ty(TyKind::Adt(a, args))
                    }
                    Some(_) => {
                        let m = cat(&["expected type, found `", self.sy.str(last.map(|s| s.name).unwrap_or(sym::UNDERSCORE)), "`"]);
                        self.error(file, ty.sp, Some("E0573"), m);
                        err
                    }
                    None => err,
                }
            }
            ast::TyKind::TraitObject(bs) => self.dyn_ty(ast, bs, scope, self_ty, file, ty.sp).unwrap_or(err),
            ast::TyKind::ImplTrait(_) => match self.impl_params.iter().find(|x| x.0 == t) {
                Some(&(_, p)) => p,
                None => {
                    self.unsupported(file, ty.sp, "`impl Trait` outside a parameter's type");
                    err
                }
            },
            ast::TyKind::Macro(_) | ast::TyKind::Err => {
                self.unsupported(file, ty.sp, "a macro in type position");
                err
            }
        }
    }

    /// `dyn Tr<A, Item = B> + Send + 'a` (contract 3.4.1): `Dyn(Tr, [A, B])`;
    /// the auto traits and lifetimes dropped. E0225 for a second trait,
    /// E0191 for an associated type not given, E0038 (3.4.2).
    fn dyn_ty(&mut self, ast: &Ast, bs: ast::List<ast::Bound>, sc: ScopeId, self_ty: Option<TyId>, file: FileId, sp: Sp) -> Option<TyId> {
        let mut main = None;
        for b in ast.list(bs).to_vec() {
            let ast::Bound::Trait(_, _, path) = b else { continue };
            if let [s] = ast.list(ast[path].segs) {
                if matches!(self.sy.get(s.name), b"Send" | b"Sync" | b"Unpin") && self.lookup(sc, s.name, Ns::Type).is_none() {
                    continue;
                }
            }
            let r = self.trait_ref_for(ast, path, sc, self_ty, None, file)?;
            if main.is_some() {
                self.error(file, sp, Some("E0225"), String::from("only auto traits can be used as additional traits in a trait object"));
                return None;
            }
            main = Some(r);
        }
        // (no trait at all, rustc's E0224: a missed error)
        let (tr, args) = main?;
        if tr >= SIZED {
            self.dyn_safe(COPY, file, sp);
            return None;
        }
        match self.dyn_checks.as_mut() {
            Some(l) => l.push((tr, file, sp)),
            None => self.dyn_safe(tr, file, sp),
        }
        let name = String::from(self.trait_name(tr));
        let d = self.traits[tr as usize].declared as usize;
        if let Some(k) = args.iter().position(|&t| super::traits::has_hole(&self.tcx, t)) {
            let m = cat(&["the value of the associated type `", self.sy.str(self.traits[tr as usize].assoc[k - d]), "` in `", &name, "` must be specified"]);
            self.error(file, sp, Some("E0191"), m);
            return None;
        }
        Some(self.ty(TyKind::Dyn(tr, args)))
    }

    // ------------------------------------------------------------ lifetimes

    /// Appends the lifetime parameters of `g` to `names` (those already in
    /// it are an enclosing impl's) and returns their declared bounds, with
    /// those of the where clause, numbered by position in `names`.
    fn lt_params(&mut self, ast: &Ast, g: Option<ast::GenericsId>, names: &mut Vec<Sym>, file: FileId) -> Vec<(u32, u32)> {
        use crate::syntax::ast::{Bound, GenericParamKind, WherePred};
        let g = ast.generics(g);
        let base = names.len();
        let mut bounds = Vec::new();
        for gp in ast.list(g.params) {
            if let GenericParamKind::Lifetime(_) = gp.kind {
                if names[base..].contains(&gp.name) {
                    let m = cat(&["the name `", self.sy.str(gp.name), "` is already used for a generic parameter"]);
                    self.error(file, gp.sp, Some("E0403"), m);
                } else if names[..base].contains(&gp.name) {
                    let m = cat(&["lifetime name `", self.sy.str(gp.name), "` shadows a lifetime name that is already in scope"]);
                    self.error(file, gp.sp, Some("E0496"), m);
                }
                names.push(gp.name);
            }
        }
        let lt_index = |names: &[Sym], n: Sym| -> Option<u32> {
            if n == sym::STATIC_LT {
                return Some(0);
            }
            names.iter().rposition(|&x| x == n).map(|i| i as u32 + 1)
        };
        for gp in ast.list(g.params) {
            if let GenericParamKind::Lifetime(bs) = gp.kind {
                let a = lt_index(names, gp.name).unwrap_or(0);
                for b in ast.list(bs) {
                    if let Bound::Lifetime(l) = *b {
                        match lt_index(names, l) {
                            Some(x) => bounds.push((a, x)),
                            None => self.undeclared_lt(file, gp.sp, l),
                        }
                    }
                }
            }
        }
        for wp in ast.list(g.preds) {
            match *wp {
                WherePred::Lifetime(l, bs, sp) => {
                    let Some(a) = lt_index(names, l) else {
                        self.undeclared_lt(file, sp, l);
                        continue;
                    };
                    for b in ast.list(bs) {
                        if let Bound::Lifetime(x) = *b {
                            match lt_index(names, x) {
                                Some(x) => bounds.push((a, x)),
                                None => self.undeclared_lt(file, sp, x),
                            }
                        }
                    }
                }
                // type bounds: `type_params`
                WherePred::Bound(..) => {}
            }
        }
        bounds
    }

    /// The lifetimes of an impl (`impl<'a> Parser<'a>`, `impl Parser<'_>`),
    /// for its methods' signatures; None if it has none. G154: a trait's
    /// too (`trait FromSlice<'a>`), with no self type (`ast_self` None).
    #[allow(clippy::too_many_arguments)]
    fn impl_lts(&mut self, ast: &Ast, g: Option<ast::GenericsId>, ast_self: Option<ast::TyId>, self_ty: TyId, sc: ScopeId, file: FileId, pend: &mut Pending) -> Option<u32> {
        let mut names = Vec::new();
        let bounds = self.lt_params(ast, g, &mut names, file);
        let tbounds = self.type_outlives(ast, g, &names, sc, file);
        let mut cx = Lts { names: &names, count: names.len() as u32, refs: Vec::new(), inputs: Vec::new(), mode: LtMode::Input, self_slots: &[], assoc: &[], scope: Some(sc) };
        if let Some(a) = ast_self {
            self.lt_walk(ast, a, self_ty, &mut cx, file);
        }
        if cx.count == 0 && cx.refs.is_empty() && tbounds.is_empty() {
            return None;
        }
        let (count, self_slots) = (cx.count, cx.refs);
        names.resize(count as usize, sym::ANON_LT);
        pend.impl_lts.push(ImplLts { names, bounds, tbounds, self_slots, assoc: Vec::new() });
        Some(pend.impl_lts.len() as u32 - 1)
    }

    /// The lifetimes of a signature, with elision resolved (ty::SigRegions):
    /// `params` and `ret` are its resolved types, `il` its impl's lifetimes,
    /// `impl_self` its impl's self type (None for a free fn or a trait's
    /// method).
    /// G35 under 2021: an `impl Tr` return (`r`) captures only the
    /// lifetimes its bounds name: `'a`, and `'_` or a bare `&` for the
    /// elided output's (`out`). Read from its source (its types are
    /// region-erased), into `opaques` as a mask.
    #[inline(never)]
    fn opaque_caps(&mut self, ast: &Ast, r: ast::TyId, f: FnId, file: FileId, names: &[Sym], out: Option<u32>) {
        let Some(o) = self.opaques.last_mut().filter(|o| o.0 == f && matches!(ast[r].kind, ast::TyKind::ImplTrait(_))) else { return };
        let (src, sp) = (&self.srcs[file.0 as usize], ast[r].sp);
        let txt = src.get(sp.lo as usize..sp.hi as usize).unwrap_or(&[]);
        let mut caps = 0u64;
        for (i, &c) in txt.iter().enumerate() {
            let l = if c == b'\'' {
                let j = i + 1 + txt[i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
                let nm = &txt[i..j];
                if nm == b"'_" {
                    out
                } else {
                    names.iter().position(|&x| self.sy.get(x) == nm).map(|p| p as u32 + 1)
                }
            } else if c == b'&' && txt.get(i + 1) != Some(&b'\'') {
                out
            } else {
                None
            };
            caps |= l.map_or(0, |l| 1 << (l & 63));
        }
        o.3 = Some(caps);
    }

    #[allow(clippy::too_many_arguments)]
    fn sig_regions(&mut self, ast: &Ast, decl: &ast::FnDecl, params: &[TyId], ret: TyId, il: Option<&ImplLts>, impl_self: Option<TyId>, f: FnId, file: FileId) -> Option<crate::ty::SigRegions> {
        let mut names: Vec<Sym> = il.map(|i| i.names.clone()).unwrap_or_default();
        let mut bounds = il.map(|i| i.bounds.clone()).unwrap_or_default();
        let own = self.lt_params(ast, decl.generics, &mut names, file);
        bounds.extend(own);
        // `T: 'a`: the impl's, then the fn's own (numbered after the impl's)
        let fsc = self.fninfo[f.0 as usize].scope;
        let mut all = il.map(|i| i.tbounds.clone()).unwrap_or_default();
        all.extend(self.type_outlives(ast, decl.generics, &names, fsc, file));
        // sorted, no duplicates (an insertion: a sort would add ~2 KiB)
        let mut param_bounds: Vec<(u32, u32)> = Vec::new();
        for x in all {
            if let Err(i) = param_bounds.binary_search(&x) {
                param_bounds.insert(i, x);
            }
        }
        let self_slots: &[u32] = il.map(|i| &i.self_slots[..]).unwrap_or(&[]);
        let assoc = il.map_or(&[][..], |i| &i.assoc[..]);
        let mut cx = Lts { names: &names, count: names.len() as u32, refs: Vec::new(), inputs: Vec::new(), mode: LtMode::Input, self_slots, assoc, scope: Some(fsc) };
        // `self` and `Self` carry the impl's lifetimes, which (as in rustc)
        // are not candidates for an elided output lifetime; `&self`'s is
        let mut self_lt: Option<u32> = None;
        let mut pi = 0;
        if let Some(sp) = decl.self_param {
            match sp.kind {
                ast::SelfKind::Ref(lt, _) => {
                    let l = self.lt_slot(&mut cx, lt, file, sp.sp);
                    self_lt = Some(l);
                    cx.refs.extend_from_slice(self_slots);
                }
                ast::SelfKind::Value => cx.refs.extend_from_slice(self_slots),
                ast::SelfKind::Explicit(t) => {
                    let pt = params.first().copied().unwrap_or(self.p.unit);
                    self.lt_walk(ast, t, pt, &mut cx, file);
                }
            }
            pi = 1;
        }
        for (i, p) in ast.list(decl.params).iter().enumerate() {
            let pt = params.get(pi + i).copied().unwrap_or(self.p.unit);
            self.lt_walk(ast, p.ty, pt, &mut cx, file);
        }
        if let Some(r) = decl.ret {
            cx.mode = LtMode::Output(match self_lt {
                Some(l) => Ok(l),
                None if cx.inputs.len() == 1 => Ok(cx.inputs[0]),
                None => Err(cx.inputs.is_empty()),
            });
            self.lt_walk(ast, r, ret, &mut cx, file);
        }
        if let (Some(r), crate::syntax::Edition::E2021) = (decl.ret, self.opts.edition) {
            let out = match cx.mode {
                LtMode::Output(Ok(l)) => Some(l),
                _ => None,
            };
            self.opaque_caps(ast, r, f, file, &names, out);
        }
        // elided: the impl's anonymous lifetimes, and every fresh one
        let named = names.len() as u32;
        let mut elided: Vec<u32> = names.iter().enumerate().filter(|(_, &n)| n == sym::ANON_LT).map(|(i, _)| i as u32 + 1).collect();
        elided.extend(named + 1..=cx.count);
        let (count, refs) = (cx.count, cx.refs);
        // the impl's self type, with its slots in the impl's numbering
        // (which the method's starts with)
        let self_ty = impl_self.filter(|&t| self.slot_count(t) as usize == self_slots.len()).map(|t| (t, self_slots.to_vec()));
        if !names.is_empty() || !self_slots.is_empty() {
            let self_slots = self_slots.to_vec();
            let impl_lts = il.map_or(0, |i| i.names.len() as u32);
            self.fninfo[f.0 as usize].lts = Some(alloc::boxed::Box::new(FnLts { names, self_slots, impl_lts }));
        }
        Some(crate::ty::SigRegions { count, refs, bounds, elided, param_bounds, self_ty })
    }

    /// The `T: 'a` bounds of generics `g` (on the parameters and in `where`
    /// clauses), as (n, a): `n` the parameter's number (`Param(n)`, named
    /// in scope `sc`), `a` the lifetime's index in `lts` (+1; 0 for
    /// `'static`).
    fn type_outlives(&mut self, ast: &Ast, g: Option<ast::GenericsId>, lts: &[Sym], sc: ScopeId, file: FileId) -> Vec<(u32, u32)> {
        use crate::syntax::ast::{Bound, GenericParamKind, WherePred};
        let g = ast.generics(g);
        let param = |s: &Self, n: Sym| match s.lookup(sc, n, Ns::Type) {
            Some(Def::Prim(t)) => match *s.kind(t) {
                TyKind::Param(i) => Some(i),
                _ => None,
            },
            _ => None,
        };
        let tps: Vec<(u32, ast::List<Bound>, Sp)> = ast.list(g.params).iter().filter_map(|gp| match gp.kind {
            GenericParamKind::Type(bs, _) => param(self, gp.name).map(|i| (i, bs, gp.sp)),
            _ => None,
        }).collect();
        let mut out = Vec::new();
        // `hr`: a `for<'a>` binder's lifetimes; `for<'a> T: 'a` is `T: 'static`
        let mut add = |s: &mut Self, n: u32, bs: ast::List<Bound>, hr: ast::List<ast::GenericParam>, sp: Sp| {
            for b in ast.list(bs) {
                if let Bound::Lifetime(l) = *b {
                    let bound = ast.list(hr).iter().any(|gp| gp.name == l);
                    let a = if l == sym::STATIC_LT || bound { Some(0) } else { lts.iter().rposition(|&x| x == l).map(|i| i as u32 + 1) };
                    match a {
                        Some(a) => out.push((n, a)),
                        None => s.undeclared_lt(file, sp, l),
                    }
                }
            }
        };
        for &(i, bs, sp) in tps.iter() {
            add(self, i, bs, ast::List::EMPTY, sp);
        }
        for wp in ast.list(g.preds) {
            if let WherePred::Bound(hr, t, bs, sp) = *wp {
                if let ast::TyKind::Path(p) = ast[t].kind {
                    if let [s] = ast.list(ast[p].segs) {
                        if let Some(i) = param(self, s.name) {
                            add(self, i, bs, hr, sp);
                        }
                    }
                }
            }
        }
        out
    }

    /// The field types of a struct or enum: E0106 for an elided lifetime,
    /// E0261, E0392 for an unused lifetime parameter, and the ADT's
    /// `Tcx::adt_regions` entry if it has lifetime parameters.
    fn adt_regions(&mut self, ast: &Ast, it: ItemId, a: AdtId, fields: &[Vec<(ast::TyId, TyId)>]) {
        let item = ast[it];
        let file = item.file;
        let g = match item.kind {
            ItemKind::Struct(g, _) | ItemKind::Enum(g, _) => g,
            _ => return,
        };
        let mut names = Vec::new();
        let bounds = self.lt_params(ast, g, &mut names, file);
        let count = names.len() as u32;
        let mut slots: Vec<Vec<Vec<u32>>> = Vec::new();
        let d0 = self.diags.len();
        for v in fields {
            let mut vs = Vec::new();
            for &(at, t) in v {
                let mut cx = Lts { names: &names, count, refs: Vec::new(), inputs: Vec::new(), mode: LtMode::Field, self_slots: &[], assoc: &[], scope: None };
                self.lt_walk(ast, at, t, &mut cx, file);
                vs.push(cx.refs);
            }
            slots.push(vs);
        }
        if count == 0 {
            return;
        }
        // (as rustc: no E0392 after an error in a field's lifetimes)
        let checked = !crate::syntax::has_errors(&self.diags[d0..]);
        let gps = ast.list(ast.generics(g).params).iter().filter(|p| matches!(p.kind, ast::GenericParamKind::Lifetime(_)));
        for (i, gp) in gps.enumerate() {
            let l = i as u32 + 1;
            if checked && !slots.iter().flatten().flatten().any(|&x| x == l) {
                let m = cat(&["lifetime parameter `", self.sy.str(gp.name), "` is never used"]);
                self.error(file, gp.sp, Some("E0392"), m);
            }
        }
        let at = self.tcx.adt_regions.partition_point(|r| r.adt.0 < a.0);
        self.tcx.adt_regions.insert(at, crate::ty::AdtRegions { adt: a, count, fields: slots, bounds });
    }

    /// The lifetimes a `let` annotation `t` (resolved to `ty`) in the body
    /// of `f` gives each region slot of its local (ir StmtKind::Ascribe):
    /// None if it gives none.
    pub fn ascribe_slots(&mut self, ast: &Ast, t: ast::TyId, ty: TyId, f: FnId, file: FileId) -> Option<Vec<u32>> {
        if self.slot_count(ty) == 0 {
            return None;
        }
        let lts = self.fninfo[f.0 as usize].lts.take();
        let (names, ss): (&[Sym], &[u32]) = match &lts {
            Some(b) => (&b.names, &b.self_slots),
            None => (&[], &[]),
        };
        let mut cx = Lts { names, count: names.len() as u32, refs: Vec::new(), inputs: Vec::new(), mode: LtMode::Ascribe, self_slots: ss, assoc: &[], scope: None };
        self.lt_walk(ast, t, ty, &mut cx, file);
        let refs = cx.refs;
        self.fninfo[f.0 as usize].lts = lts;
        if refs.iter().all(|&x| x == u32::MAX) {
            None
        } else {
            Some(refs)
        }
    }

    /// As `ascribe_slots`, for the lifetimes written on segment `seg` of
    /// a value or pattern path (`Foo::<'static> { .. }`, `A::<'a>::new`),
    /// `ty` being that segment's ADT type. None if the segment names none.
    pub fn ascribe_path_slots(&mut self, ast: &Ast, path: PathId, seg: usize, ty: TyId, f: FnId, file: FileId) -> Option<Vec<u32>> {
        let s = *ast.list(ast[path].segs).get(seg)?;
        let ga = s.args?;
        let GenericArgs::Angle(l) = ast[ga] else { return None };
        if !ast.list(l).iter().any(|g| matches!(g, GenericArg::Lifetime(_))) {
            return None;
        }
        let TyKind::Adt(a, args) = self.kind(ty).clone() else { return None };
        if self.slot_count(ty) == 0 {
            return None;
        }
        let lts = self.fninfo[f.0 as usize].lts.take();
        let (names, ss): (&[Sym], &[u32]) = match &lts {
            Some(b) => (&b.names, &b.self_slots),
            None => (&[], &[]),
        };
        let mut cx = Lts { names, count: names.len() as u32, refs: Vec::new(), inputs: Vec::new(), mode: LtMode::Ascribe, self_slots: ss, assoc: &[], scope: None };
        self.lt_seg(ast, s, a, args, &mut cx, file, s.sp);
        let refs = cx.refs;
        self.fninfo[f.0 as usize].lts = lts;
        if refs.iter().all(|&x| x == u32::MAX) {
            None
        } else {
            Some(refs)
        }
    }

    /// What a call's generic arguments `ga` (`f::<'a, &'b T>`, `x.m::<T>()`)
    /// name, for `callee` instantiated at `targs` (all its type
    /// parameters, the impl's first): AscribeCall's `lts` (per callee
    /// lifetime up to the last written: the impl's free, then the ones
    /// written, its own) and `targs` (per type parameter, its slots;
    /// u32::MAX where none is written). None if no lifetime is named.
    pub fn ascribe_call(&mut self, ast: &Ast, ga: Option<ast::GenericArgsId>, callee: FnId, targs: &[TyId], f: FnId, file: FileId) -> Option<(Vec<u32>, Vec<Vec<u32>>)> {
        let GenericArgs::Angle(l) = ast[ga?] else { return None };
        // the impl's lifetimes free; borrowck ignores any past its count
        let k = self.fninfo[callee.0 as usize].lts.as_ref().map_or(0, |b| b.impl_lts) as usize;
        let mut n = self.fninfo[callee.0 as usize].parent_generics as usize;
        let mut out = alloc::vec![u32::MAX; k];
        let mut ta: Vec<Vec<u32>> = targs.iter().map(|&t| alloc::vec![u32::MAX; self.slot_count(t) as usize]).collect();
        let mut named = false;
        for g in ast.list(l) {
            match *g {
                GenericArg::Lifetime(x) => {
                    // the caller's lifetime written: 0 `'static`, n its n-th
                    let names = self.fninfo[f.0 as usize].lts.as_ref().map_or(&[][..], |b| &b.names[..]);
                    let v = if x == sym::STATIC_LT { Some(0) } else { names.iter().rposition(|&y| y == x).map(|i| i as u32 + 1) };
                    named |= v.is_some();
                    out.push(v.unwrap_or(u32::MAX));
                }
                GenericArg::Type(x) => {
                    if let Some(&t) = targs.get(n) {
                        if let Some(s) = self.ascribe_slots(ast, x, t, f, file) {
                            ta[n] = s;
                            named = true;
                        }
                    }
                    n += 1;
                }
                _ => {}
            }
        }
        if named { Some((out, ta)) } else { None }
    }

    fn undeclared_lt(&mut self, file: FileId, sp: Sp, l: Sym) {
        let m = cat(&["use of undeclared lifetime name `", self.sy.str(l), "`"]);
        self.error(file, sp, Some("E0261"), m);
    }

    /// One region slot: the lifetime written (`lt`), or the elided one.
    fn lt_slot(&mut self, cx: &mut Lts, lt: Option<Sym>, file: FileId, sp: Sp) -> u32 {
        let l = match lt {
            Some(l) if l == sym::STATIC_LT => 0,
            Some(l) if l != sym::ANON_LT => match cx.names.iter().rposition(|&x| x == l) {
                Some(i) => i as u32 + 1,
                None => {
                    self.undeclared_lt(file, sp, l);
                    if let LtMode::Ascribe = cx.mode {
                        u32::MAX
                    } else {
                        0
                    }
                }
            },
            _ => match cx.mode {
                LtMode::Input => {
                    cx.count += 1;
                    cx.count
                }
                LtMode::Output(Ok(l)) => l,
                LtMode::Output(Err(none)) => {
                    let m = if none {
                        "missing lifetime specifier: this function's return type contains a borrowed value, but there is no value for it to be borrowed from"
                    } else {
                        "missing lifetime specifier: this function's return type contains a borrowed value, but the signature does not say which one of the arguments it is borrowed from"
                    };
                    self.error(file, sp, Some("E0106"), String::from(m));
                    0
                }
                LtMode::Field => {
                    self.error(file, sp, Some("E0106"), String::from("missing lifetime specifier: expected a named lifetime parameter"));
                    0
                }
                LtMode::Ascribe => u32::MAX,
            },
        };
        if let LtMode::Input = cx.mode {
            cx.inputs.push(l);
        }
        cx.refs.push(l);
        l
    }

    /// The region slots of `ty` (resolved from the AST type `t`), in the
    /// order of ty::AdtRegions, with their lifetimes from `t`. Gives
    /// exactly `slot_count(ty)` slots, whatever the AST says.
    fn lt_walk(&mut self, ast: &Ast, t: ast::TyId, ty: TyId, cx: &mut Lts, file: FileId) {
        let at = ast[t];
        let sp = at.sp;
        match at.kind {
            ast::TyKind::Paren(x) => self.lt_walk(ast, x, ty, cx, file),
            ast::TyKind::Ref(lt, _, x) => match *self.kind(ty) {
                TyKind::Ref(_, inner) => {
                    let l = self.lt_slot(cx, lt, file, sp);
                    // `&'a dyn Tr` is `&'a (dyn Tr + 'a)` (3.4.8)
                    let mut y = x;
                    while let ast::TyKind::Paren(z) = ast[y].kind {
                        y = z;
                    }
                    match ast[y].kind {
                        ast::TyKind::TraitObject(bs) if !ast.list(bs).iter().any(|b| matches!(b, ast::Bound::Lifetime(_))) => cx.refs.push(l),
                        _ => self.lt_walk(ast, x, inner, cx, file),
                    }
                }
                _ => self.lt_fill(ty, cx, file, sp),
            },
            // its `+ 'a`, else `'static` (`Box<dyn Tr>`); in a body (G126,
            // 3.4.8): inferred, as rustc's in an expression's type
            ast::TyKind::TraitObject(bs) if matches!(self.kind(ty), TyKind::Dyn(..)) => {
                let lt = ast.list(bs).iter().find_map(|b| match *b {
                    ast::Bound::Lifetime(l) => Some(l),
                    _ => None,
                });
                if lt.is_some() {
                    self.lt_slot(cx, lt, file, sp);
                } else {
                    cx.refs.push(if let LtMode::Ascribe = cx.mode { u32::MAX } else { 0 });
                }
            }
            ast::TyKind::Ptr(_, x) => match *self.kind(ty) {
                TyKind::RawPtr(_, inner) => self.lt_walk(ast, x, inner, cx, file),
                _ => self.lt_fill(ty, cx, file, sp),
            },
            ast::TyKind::Slice(x) => match *self.kind(ty) {
                TyKind::Slice(inner) => self.lt_walk(ast, x, inner, cx, file),
                _ => self.lt_fill(ty, cx, file, sp),
            },
            ast::TyKind::Array(x, _) => match *self.kind(ty) {
                TyKind::Array(inner, _) => self.lt_walk(ast, x, inner, cx, file),
                _ => self.lt_fill(ty, cx, file, sp),
            },
            ast::TyKind::Tuple(l) => {
                let ts = match self.kind(ty) {
                    TyKind::Tuple(ts) if ts.len() == l.len as usize => ts.clone(),
                    _ => return self.lt_fill(ty, cx, file, sp),
                };
                for (i, &x) in ast.list(l).iter().enumerate() {
                    self.lt_walk(ast, x, ts[i], cx, file);
                }
            }
            ast::TyKind::Path(p) => self.lt_path(ast, p, ty, cx, file, sp),
            ast::TyKind::Fn(_) => {}
            _ => self.lt_fill(ty, cx, file, sp),
        }
    }

    fn lt_path(&mut self, ast: &Ast, p: PathId, ty: TyId, cx: &mut Lts, file: FileId, sp: Sp) {
        let segs = ast.list(ast[p].segs);
        let Some(last) = segs.last().copied() else { return };
        // `Self`: the impl's self type's slots, an ADT or not (G44: `impl<'a>
        // D for &'a str`'s `-> Self`)
        if segs.len() == 1 && last.name == sym::SELF_UPPER && last.args.is_none() {
            let ss = cx.self_slots;
            if ss.len() as u32 == self.slot_count(ty) {
                cx.refs.extend_from_slice(ss);
            } else {
                self.lt_fill(ty, cx, file, sp);
            }
            return;
        }
        // G100: `Self::Item`, the impl's `type Item = &'a T`: its lifetimes
        // the impl's, not the elided ones
        if let ([s0, _], Some(&(_, t))) = (segs, cx.assoc.iter().find(|x| x.0 == last.name)) {
            if s0.name == sym::SELF_UPPER {
                return self.lt_walk(ast, t, ty, cx, file);
            }
        }
        if self.lt_alias_path(ast, p, last, ty, cx, file, sp) {
            return;
        }
        let (a, args) = match self.kind(ty) {
            TyKind::Adt(a, args) => (*a, args.clone()),
            _ => return self.lt_fill(ty, cx, file, sp),
        };
        self.lt_seg(ast, last, a, args, cx, file, sp);
    }

    /// G255: path `p` (written `last`) a type alias with arguments
    /// (`io::Result<H<'a, T>>`): the slots of `ty`, its expansion, from
    /// them. False if it is not one.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn lt_alias_path(&mut self, ast: &Ast, p: PathId, last: ast::PathSeg, ty: TyId, cx: &mut Lts, file: FileId, sp: Sp) -> bool {
        let (Some(sc), Some(ga)) = (cx.scope, last.args) else { return false };
        let (GenericArgs::Angle(l), Some(Def::TyAlias(t))) = (ast[ga], self.resolve_path(ast, p, sc, Ns::Type, None, file, false)) else { return false };
        let mut tys = Vec::new();
        for g in ast.list(l) {
            if let GenericArg::Type(x) = *g {
                tys.push(x);
            }
        }
        let t = self.alias_ty(ast, t);
        self.lt_alias(ast, &tys, t, ty, cx, file, sp);
        true
    }

    /// G255: the slots of `ty`, type alias target `t` (its parameters
    /// `Param(i)`) at the arguments written `tys`: theirs where `t` has a
    /// parameter, elided elsewhere.
    #[allow(clippy::too_many_arguments)]
    fn lt_alias(&mut self, ast: &Ast, tys: &[ast::TyId], t: TyId, ty: TyId, cx: &mut Lts, file: FileId, sp: Sp) {
        if let &TyKind::Param(i) = self.kind(t) {
            if let Some(&x) = tys.get(i as usize) {
                return self.lt_walk(ast, x, ty, cx, file);
            }
        }
        // (the same constructor at `ty`: the alias's arguments put in)
        let args = |k: &TyKind| match k {
            TyKind::Adt(_, xs) | TyKind::Tuple(xs) => xs.len(),
            _ => usize::MAX,
        };
        let n = args(self.kind(t));
        if n == usize::MAX || n != args(self.kind(ty)) {
            return self.lt_fill(ty, cx, file, sp);
        }
        if let &TyKind::Adt(a, _) = self.kind(ty) {
            for _ in 0..self.adtinfo[a.0 as usize].lifetimes {
                self.lt_slot(cx, None, file, sp);
            }
        }
        for i in 0..n {
            let at = |k: &TyKind| match k {
                TyKind::Adt(_, xs) | TyKind::Tuple(xs) => xs[i],
                _ => TyId(0),
            };
            let (x, y) = (at(self.kind(t)), at(self.kind(ty)));
            self.lt_alias(ast, tys, x, y, cx, file, sp);
        }
    }

    /// The region slots of ADT `a` at `args`, from the generic arguments
    /// written on path segment `seg`.
    #[allow(clippy::too_many_arguments)]
    fn lt_seg(&mut self, ast: &Ast, last: ast::PathSeg, a: AdtId, args: Vec<TyId>, cx: &mut Lts, file: FileId, sp: Sp) {
        let mut lts: Vec<Sym> = Vec::new();
        let mut tys: Vec<ast::TyId> = Vec::new();
        if let Some(ga) = last.args {
            if let GenericArgs::Angle(l) = ast[ga] {
                for g in ast.list(l) {
                    match *g {
                        GenericArg::Lifetime(x) => lts.push(x),
                        GenericArg::Type(x) => tys.push(x),
                        _ => {}
                    }
                }
            }
        }
        let k = self.adtinfo[a.0 as usize].lifetimes;
        if lts.is_empty() || lts.len() as u32 == k {
            for i in 0..k as usize {
                self.lt_slot(cx, lts.get(i).copied(), file, sp);
            }
        } else {
            if k > 0 || !self.is_std_adt(a) {
                let m = cat(&["wrong number of lifetime arguments: expected ", &num(k as u64), ", found ", &num(lts.len() as u64)]);
                self.error(file, sp, Some("E0107"), m);
            }
            for _ in 0..k {
                cx.refs.push(0);
            }
        }
        // (G113: then G6's hidden arguments, `I::Item`: their slots the
        // written ones' last, `W<Iter<'a, u8>>`'s `&'a u8`)
        let np = (self.adtinfo[a.0 as usize].params as usize).min(args.len());
        if tys.len() == np {
            let from = cx.refs.len();
            for (i, &x) in tys.iter().enumerate() {
                self.lt_walk(ast, x, args[i], cx, file);
            }
            let last = cx.refs[from..].last().copied();
            for &x in &args[np..] {
                match last {
                    Some(l) => cx.refs.extend(core::iter::repeat_n(l, self.slot_count(x) as usize)),
                    None => self.lt_fill(x, cx, file, sp),
                }
            }
        } else {
            for &x in args.iter() {
                self.lt_fill(x, cx, file, sp);
            }
        }
    }

    /// The slots of `ty` with no AST to say their lifetimes: all elided.
    fn lt_fill(&mut self, ty: TyId, cx: &mut Lts, file: FileId, sp: Sp) {
        match self.kind(ty).clone() {
            TyKind::Ref(_, x) => {
                let l = self.lt_slot(cx, None, file, sp);
                match self.kind(x) {
                    TyKind::Dyn(..) => cx.refs.push(l),
                    _ => self.lt_fill(x, cx, file, sp),
                }
            }
            TyKind::Dyn(..) => cx.refs.push(0),
            TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => self.lt_fill(x, cx, file, sp),
            TyKind::Tuple(ts) => {
                for x in ts {
                    self.lt_fill(x, cx, file, sp);
                }
            }
            TyKind::Adt(a, ts) => {
                for _ in 0..self.adtinfo[a.0 as usize].lifetimes {
                    self.lt_slot(cx, None, file, sp);
                }
                for x in ts {
                    self.lt_fill(x, cx, file, sp);
                }
            }
            _ => {}
        }
    }

    /// The number of region slots of `ty` (borrowck's count).
    pub fn slot_count(&self, ty: TyId) -> u32 {
        match self.kind(ty) {
            TyKind::Ref(_, x) => 1 + self.slot_count(*x),
            // (its upvars' in its parent's generics: right at the identity)
            TyKind::Closure(c, _) => self.tcx.closures[c.0 as usize].upvars.iter().map(|u| self.slot_count(u.ty)).sum(),
            TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => self.slot_count(*x),
            TyKind::Tuple(ts) => ts.iter().map(|&x| self.slot_count(x)).sum(),
            TyKind::Adt(a, ts) => self.adtinfo[a.0 as usize].lifetimes + ts.iter().map(|&x| self.slot_count(x)).sum::<u32>(),
            // its object lifetime (3.4.8)
            TyKind::Dyn(..) => 1,
            _ => 0,
        }
    }
}

/// `where Self: Sized` among `g`'s predicates (contract 3.4.2).
fn self_sized(ast: &Ast, g: Option<ast::GenericsId>, sy: &Interner) -> bool {
    ast.list(ast.generics(g).preds).iter().any(|wp| {
        let ast::WherePred::Bound(_, t, bs, _) = *wp else { return false };
        let is = |p: PathId, n: &[u8]| ast[p].qself.is_none() && matches!(ast.list(ast[p].segs), [s] if sy.get(s.name) == n);
        matches!(ast[t].kind, ast::TyKind::Path(p) if is(p, b"Self")) && ast.list(bs).iter().any(|b| matches!(*b, ast::Bound::Trait(_, false, p) if is(p, b"Sized")))
    })
}

/// G208: the type parameters of `g` written `?Sized` in their list (bit
/// k: `Param(k)`, lifetimes not counted; not a `where T: ?Sized`).
#[inline(never)]
fn unsized_params(ast: &Ast, g: Option<ast::GenericsId>) -> u64 {
    let (mut m, mut k) = (0u64, 0u32);
    for p in ast.list(ast.generics(g).params) {
        match p.kind {
            ast::GenericParamKind::Lifetime(_) => continue,
            ast::GenericParamKind::Type(bs, _) if ast.list(bs).iter().any(|b| matches!(b, ast::Bound::Trait(_, true, _))) => m |= 1u64 << (k & 63),
            _ => {}
        }
        k += 1;
    }
    m
}
