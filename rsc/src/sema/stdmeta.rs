//! std on `.rmeta`, sema's side (docs/rsc-m5-rmeta.md, H): the sema
//! section of `std.rmeta`, sema's tables for std as collected and checked
//! by `-Z build-std` (`Sema::encode_std`, host only), and their import
//! into a user crate (`Sema::import_std`), before its own items.
//!
//! The import comes right after the user's root file (FileId 0) and
//! before anything is declared, so std's fns, ADTs and data land at the
//! writer's ids (`meta::Remap`'s ranges start at 0), and sema's own ids
//! (scopes, mods, traits, impls) are the writer's too: the section holds
//! them raw. Types, symbols and files go through the Remap. Spans of
//! std's params, traits and impls are not kept (no body of std's is
//! checked again), nor std's source: a note pointing at a std item (an
//! E0277's "required by this bound") has no location. std's consts and
//! statics are kept by value (G14), evaluated when std is built.

use alloc::string::String;
use alloc::vec::Vec;

use super::traits::{Bound, ImplInfo, TraitInfo, TraitItem};
use super::*;
use crate::meta::leb::{bad, Win};
use crate::meta::{Error, Remap, R};

/// std's FnInfos (`Infos`): each record read from std.rmeta and decoded
/// when first used.
pub struct StdInfos {
    recs: crate::meta::stdlib::SemaRecords,
    m: alloc::rc::Rc<Remap>,
    failed: core::cell::Cell<bool>,
}

impl StdInfos {
    pub fn new(recs: crate::meta::stdlib::SemaRecords, m: alloc::rc::Rc<Remap>) -> StdInfos {
        StdInfos { recs, m, failed: core::cell::Cell::new(false) }
    }
}

impl LazyScopes for StdInfos {
    fn load(&self, off: u32, len: u32, k: u32) -> Names {
        // the group's scopes: each a head, then its names with the length first
        let rec = self.recs.read(off, len).unwrap_or_default();
        let n = rec.len() as u32;
        let mut d = De { rd: Win::of(rec), m: &self.m, err: None };
        for _ in 0..k {
            let _ = (d.opt(), d.u());
            let l = d.u();
            d.rd.skip(l as usize);
        }
        let _ = (d.opt(), d.u());
        let l = d.u();
        let at = d.rd.at();
        let k = d.n();
        let names = (0..k).map(|_| (d.sym(), if d.b() { Ns::Value } else { Ns::Type }, d.def())).collect();
        if d.err.is_some() || n != len || at.checked_add(l) != Some(d.rd.at()) || d.rd.at() > n {
            self.failed.set(true);
        }
        names
    }
    fn failed(&self) -> bool {
        self.failed.get()
    }
}

impl LazyImpls for StdInfos {
    fn load(&self, off: u32, len: u32, k: u32) -> ImplInfo {
        // the group's impls: each a head, then its rest with the length first
        let rec = self.recs.read(off, len).unwrap_or_default();
        let n = rec.len() as u32;
        let mut d = De { rd: Win::of(rec), m: &self.m, err: None };
        for _ in 0..k {
            let _ = (d.u(), d.u(), d.u());
            let l = d.u();
            d.rd.skip(l as usize);
        }
        let (tr, self_ty, generics) = (d.u(), d.ty(), d.u());
        let l = d.u();
        let at = d.rd.at();
        let (trait_args, copy_params, unsized_ok, bounds) = (d.tys(), d.u64(), d.u64(), d.bounds());
        let k = d.n();
        let methods = (0..k).map(|_| d.opt().map(FnId)).collect();
        let file = d.file();
        if d.err.is_some() || n != len || at.checked_add(l) != Some(d.rd.at()) || d.rd.at() > n {
            self.failed.set(true);
        }
        ImplInfo { tr, trait_args, self_ty, generics, copy_params, unsized_ok, bounds, methods, file, sp: Sp::default() }
    }
    fn failed(&self) -> bool {
        self.failed.get()
    }
}

impl LazyInfos for StdInfos {
    fn load(&self, off: u32, len: u32, k: u32) -> FnInfo {
        // the group's records, each with its length first: past k of them
        let rec = self.recs.read(off, len).unwrap_or_default();
        let n = rec.len() as u32;
        let mut d = De { rd: Win::of(rec), m: &self.m, err: None };
        for _ in 0..k {
            let l = d.u();
            d.rd.skip(l as usize);
        }
        let l = d.u();
        let at = d.rd.at();
        let f = d.fninfo();
        if d.err.is_some() || n != len || at.checked_add(l).is_none_or(|e| e > n) {
            // the placeholder: sema reports the failure (`Infos::load_failed`)
            self.failed.set(true);
        }
        f
    }
    fn failed(&self) -> bool {
        self.failed.get()
    }
}

// ----------------------------------------------------------------------
// writing (host only: `-Z build-std`)

#[cfg(not(feature = "board"))]
impl Sema {
    /// The types the readers of std.rmeta (`bytes`) ask for, by the
    /// writer's id: the file imported as a crate's compile imports it, its
    /// Remap recording, then every fn record, FnInfo, data item and body
    /// decoded. `-Z build-std` writes the others dead (T1).
    pub fn std_tys_used(bytes: Vec<u8>) -> R<Vec<bool>> {
        let mut lib = crate::meta::StdLib::open(bytes)?;
        lib.record();
        let mut s = Sema::new(Options::new(crate::syntax::token::Edition::E2021), crate::syntax::intern::Interner::new());
        let recs = lib.sema_records();
        lib.import(&mut s.tcx, &mut s.sy)?;
        s.fninfo.attach(alloc::rc::Rc::new(StdInfos::new(recs.clone(), lib.remap.clone())));
        s.impls.attach(alloc::rc::Rc::new(StdInfos::new(recs.clone(), lib.remap.clone())));
        s.scopes.attach(alloc::rc::Rc::new(StdInfos::new(recs.clone(), lib.remap.clone())));
        s.import_std_from(Win::over(&recs, recs.len()), &lib.remap)?;
        for i in 0..s.impls.len() {
            let _ = &s.impls[i];
        }
        for i in 0..s.scopes.len() {
            let _ = s.scopes.names(ScopeId(i as u32));
        }
        for i in 0..s.tcx.fns.len() {
            let _ = &s.tcx.fns[i];
            let _ = s.fninfo.get(i);
            lib.body(FnId(i as u32))?;
        }
        for i in 0..s.tcx.data.len() {
            let _ = &s.tcx.data[i];
        }
        if s.tcx.fns.load_failed() || s.tcx.data.load_failed() || s.fninfo.load_failed() || s.impls.load_failed() || s.scopes.load_failed() {
            return Err(Error::Corrupt);
        }
        Ok(lib.remap.touched.as_ref().map(|t| t.borrow().clone()).unwrap_or_default())
    }
}

#[cfg(not(feature = "board"))]
struct En(Vec<u8>);

#[cfg(not(feature = "board"))]
impl En {
    fn u(&mut self, v: u64) {
        crate::meta::leb::u(&mut self.0, v);
    }
    fn n(&mut self, v: usize) {
        self.u(v as u64);
    }
    fn opt(&mut self, v: Option<u32>) {
        self.u(v.map_or(0, |x| x as u64 + 1));
    }
    fn tys(&mut self, v: &[TyId]) {
        self.n(v.len());
        for t in v {
            self.u(t.0 as u64);
        }
    }
    fn bounds(&mut self, v: &[Bound]) {
        self.n(v.len());
        for b in v {
            self.u(b.ty.0 as u64);
            self.u(b.tr as u64);
            self.tys(&b.args);
        }
    }
    fn def(&mut self, d: Def) {
        let (k, a, b) = match d {
            Def::Mod(m) => (0, m.0, 0),
            Def::Adt(a) => (1, a.0, 0),
            Def::Prim(t) => (2, t.0, 0),
            Def::Fn(f) => (3, f.0, 0),
            Def::Const(c) => (4, c.0, 0),
            Def::Variant(a, v) => (5, a.0, v),
            Def::Exit => (6, 0, 0),
            Def::TyAlias(t) => (7, t.0, 0),
            Def::Trait(t) => (8, t, 0),
        };
        self.u(k);
        self.u(a as u64);
        self.u(b as u64);
    }
    fn cval(&mut self, v: &CVal) {
        match v {
            CVal::Int(i) => {
                self.u(0);
                self.u(*i as u64);
                self.u((*i >> 64) as u64);
            }
            CVal::Float(f) => {
                self.u(1);
                self.u(f.to_bits());
            }
            CVal::Bool(b) => {
                self.u(2);
                self.u(*b as u64);
            }
            CVal::Char(c) => {
                self.u(3);
                self.u(*c as u64);
            }
            CVal::Str(d) => {
                self.u(4);
                self.u(d.0 as u64);
            }
            CVal::Agg(xs) | CVal::Variant(_, xs) => {
                // (6 an aggregate, 7 + k variant k)
                let k = if let CVal::Variant(k, _) = v { 7 + *k as u64 } else { 6 };
                self.u(k);
                self.n(xs.len());
                for x in xs {
                    self.cval(x);
                }
            }
            CVal::Ref(d, n) => {
                self.u(5);
                self.u(d.0 as u64);
                self.opt(*n);
            }
        }
    }
}

#[cfg(not(feature = "board"))]
fn self_kind(k: SelfKind) -> u64 {
    match k {
        SelfKind::None => 0,
        SelfKind::Value => 1,
        SelfKind::Ref => 2,
        SelfKind::RefMut => 3,
        SelfKind::Boxed => 4,
    }
}

#[cfg(not(feature = "board"))]
impl Sema {
    /// The sema section of `std.rmeta`: this crate's tables, for a library
    /// build of std (`Options::lib`, `all_std`).
    pub fn encode_std(&self) -> Vec<u8> {
        let mut e = En(Vec::new());
        // each scope's parent and module (eager: `Scopes`), then its
        // names with their length first (decoded on demand)
        e.n(self.scopes.len());
        for i in 0..self.scopes.len() {
            let s = ScopeId(i as u32);
            e.opt(self.scopes.parent(s).map(|p| p.0));
            e.u(self.scopes.module(s).0 as u64);
            let mut r = En(Vec::new());
            let names = self.scopes.names(s);
            r.n(names.len());
            for &(n, ns, d) in names {
                r.u(n.index() as u64);
                r.u((ns == Ns::Value) as u64);
                r.def(d);
            }
            e.n(r.0.len());
            e.0.extend_from_slice(&r.0);
        }
        e.n(self.mods.len());
        for m in &self.mods {
            e.u(m.scope.0 as u64);
            e.opt(m.parent.map(|p| p.0));
            crate::meta::leb::bytes(&mut e.0, m.path.as_bytes());
            e.u(m.file.0 as u64);
        }
        // each FnInfo a length-prefixed record, so that a reader can
        // decode one by its offset (on demand)
        e.n(self.fninfo.len());
        for fi in self.fninfo.iter() {
            let mut r = En(Vec::new());
            let (k, a, b): (u64, u32, u32) = match fi.src {
                FnSrc::User => (0, 0, 0),
                FnSrc::Extern => (1, 0, 0),
                FnSrc::Debug(t) => (2, t.0, 0),
                FnSrc::StrEq => (3, 0, 0),
                FnSrc::Eq(t) => (4, t.0, 0),
                FnSrc::Cmp(t, x) => (5, t.0, x as u32),
                FnSrc::Display(t) => (6, t.0, 0),
                FnSrc::FmtImpl(t, x) => (7, t.0, x as u32),
                FnSrc::DropGlue(t) => (8, t.0, 0),
                FnSrc::Entry => (9, 0, 0),
                FnSrc::Instance => (10, 0, 0),
                FnSrc::Intrinsic(k) => (11, 0, k as u32),
                FnSrc::Clone(t) => (12, t.0, 0),
                FnSrc::Hash(t, h) => (18, t.0, h.0),
                FnSrc::Default(t) => (13, t.0, 0),
                FnSrc::From(t, u) => (14, t.0, u.0),
                FnSrc::Op(t, k) => (15, t.0, k),
                FnSrc::FnCall(k, n) => (16, 0, (k as u32) << 8 | n as u32),
                FnSrc::ClosureOnce(t) => (17, t.0, 0),
                FnSrc::ArrayIter(t) => (19, t.0, 0),
                FnSrc::Ctor(t, v) => (20, t.0, v),
                FnSrc::ClosureFn(t) => (21, t.0, 0),
                FnSrc::AssocConst(c) => (23, 0, c.0),
                FnSrc::StrFn(k) => (22, 0, k as u32),
            };
            r.u(k);
            r.u(a as u64);
            r.u(b as u64);
            r.u(fi.file.0 as u64);
            r.u(fi.scope.0 as u64);
            r.n(fi.params.len());
            for p in &fi.params {
                r.opt(p.name.map(|n| n.index() as u32));
                r.u(p.mutable as u64);
            }
            r.opt(fi.self_ty.map(|t| t.0));
            match &fi.lts {
                Some(l) => {
                    r.u(1);
                    r.n(l.names.len());
                    for n in &l.names {
                        r.u(n.index() as u64);
                    }
                    r.n(l.self_slots.len());
                    for &x in &l.self_slots {
                        r.u(x as u64);
                    }
                    r.u(l.impl_lts as u64);
                }
                None => r.u(0),
            }
            r.u(fi.parent_generics as u64);
            r.bounds(&fi.bounds);
            crate::meta::leb::bytes(&mut e.0, &r.0);
        }
        e.n(self.adtinfo.len());
        for a in &self.adtinfo {
            let bits = a.derive_debug as u64 | (a.derive_eq as u64) << 1 | (a.derive_clone as u64) << 2 | (a.derive_total_eq as u64) << 3 | (a.derive_pord as u64) << 4 | (a.derive_ord as u64) << 5 | (a.derive_hash as u64) << 6;
            e.u(bits);
            e.opt(a.derive_default);
            e.n(a.ctors.len());
            for c in &a.ctors {
                e.u(*c as u64);
            }
            e.u(a.params as u64);
            e.u(a.lifetimes as u64);
            e.u(a.copy_params);
        }
        // G196: G129's per-ADT Copy masks (`impl<T> Copy for X<T>`)
        e.n(self.tcx.copy_args.len());
        for &(a, m) in &self.tcx.copy_args {
            e.u(a.0 as u64);
            e.u(m);
        }
        e.n(self.methods.len());
        for m in &self.methods {
            e.u(m.adt.0 as u64);
            e.u(m.name.index() as u64);
            e.def(m.def);
            e.u(self_kind(m.self_kind));
        }
        e.n(self.traits.len());
        for t in &self.traits {
            e.u(t.name.index() as u64);
            e.u(t.generics as u64);
            e.n(t.items.len());
            for it in &t.items {
                e.u(it.name.index() as u64);
                e.u(it.decl.0 as u64);
                e.u(it.has_default as u64 | (it.sized as u64) << 1);
                e.u(self_kind(it.self_kind));
            }
            e.bounds(&t.supers);
            e.opt(t.fmt.map(|f| f as u32));
            e.u(t.self_defaults);
            e.u(t.declared as u64);
            e.n(t.assoc.len());
            for a in &t.assoc {
                e.u(a.index() as u64);
            }
            e.u(t.own_assoc as u64);
            e.u(t.file.0 as u64);
        }
        // each impl's head (eager: `Impls`), then the rest with its length
        // first (decoded on demand: `StdInfos` as `LazyImpls`)
        e.n(self.impls.len());
        for im in self.impls.iter() {
            e.u(im.tr as u64);
            e.u(im.self_ty.0 as u64);
            e.u(im.generics as u64);
            let mut r = En(Vec::new());
            r.tys(&im.trait_args);
            r.u(im.copy_params);
            r.u(im.unsized_ok);
            r.bounds(&im.bounds);
            r.n(im.methods.len());
            for m in &im.methods {
                r.opt(m.map(|f| f.0));
            }
            r.u(im.file.0 as u64);
            e.n(r.0.len());
            e.0.extend_from_slice(&r.0);
        }
        let decls = self.trait_decls.dense();
        e.n(decls.len());
        for &(t, i) in &decls {
            e.u(t as u64);
            e.u(i as u64);
        }
        for x in self.lang_ids() {
            e.opt(x);
        }
        e.u(self.prelude.0 as u64);
        e.u(self.fmt_result.0 as u64);
        e.n(self.assoc_env.len());
        for &(s, t, n, v) in &self.assoc_env {
            e.u(s.0 as u64);
            e.u(t.0 as u64);
            e.u(n.index() as u64);
            e.u(v.0 as u64);
        }
        e.n(self.hidden.len());
        for &(f, n) in &self.hidden {
            e.u(f.0 as u64);
            e.u(n as u64);
        }
        // the ADTs' bounds (G22), their hidden parameters' (G6)
        e.n(self.adt_bounds.len());
        for (a, bs) in &self.adt_bounds {
            e.u(a.0 as u64);
            e.bounds(bs);
        }
        e.n(self.std_mods.len());
        for m in &self.std_mods {
            e.u(m.0 as u64);
        }
        // (a FnSet since the plan's sema audit: written as its members)
        let tc: Vec<u32> = (0..self.tcx.fns.len() as u32).filter(|&i| self.track_caller.contains(&FnId(i))).collect();
        e.n(tc.len());
        for f in tc {
            e.u(f as u64);
        }
        // std's own instances (in libstd.a): a user crate calls them
        e.n(self.instances.len());
        for (g, args, f) in &self.instances {
            e.u(g.0 as u64);
            e.tys(args);
            e.u(f.0 as u64);
        }
        // G14: the consts and statics, by value (`force_consts`)
        e.n(self.consts.len());
        for c in &self.consts {
            e.u(c.name.index() as u64);
            e.u(c.ty.0 as u64);
            e.u(c.file.0 as u64);
            e.u(c.scope.0 as u64);
            e.opt(c.self_ty.map(|t| t.0));
            e.u(c.is_static as u64);
            e.opt(c.data.map(|d| d.0));
            e.opt(c.init.map(|f| f.0));
            match &c.val {
                CState::Done(v) => {
                    e.u(1);
                    e.cval(v);
                }
                _ => e.u(0),
            }
        }
        e.0
    }

    /// Evaluates std's consts (and makes its statics' data) for
    /// `encode_std`, but not a generic one (a trait's default). False if
    /// that reported an error.
    pub fn force_consts(&mut self, sink: &mut dyn crate::sema::BodySink) -> bool {
        let n = self.errors;
        for i in 0..self.consts.len() {
            let ci = &self.consts[i];
            if ci.self_ty.is_some_and(|t| crate::sema::mono::has_param(&self.tcx, t)) {
                continue;
            }
            let c = ConstId(i as u32);
            if ci.is_static {
                self.static_data(c);
            } else if self.const_init(c).is_none() {
                self.const_value(c);
            }
        }
        // (G242: and the run-time initializers that made; G257: each
        // static's run from `.init_array`)
        crate::ir::build::build_static_inits(self, sink);
        crate::ir::build::finish_synthesized_fns(self, sink);
        self.errors == n
    }
}

/// How many of std's ids sema keeps by name (`Sema::lang_ids`).
pub const LANG_IDS: usize = 40;

impl Sema {
    /// std's ids that sema keeps by name, in the section's order: a new
    /// one goes here and in `set_lang_ids`, at the same place.
    #[cfg(not(feature = "board"))]
    pub fn lang_ids(&self) -> [Option<u32>; LANG_IDS] {
        let (a, f) = (|x: Option<AdtId>| x.map(|a| a.0), |x: Option<FnId>| x.map(|f| f.0));
        let [o0, o1, o2, o3, ..] = self.ops_traits;
        let ids = [
            f(self.str_eq),
            self.clone_trait,
            self.default_trait,
            self.from_trait,
            self.into_trait,
            self.peq_trait,
            self.eq_trait,
            o0,
            o1,
            o2,
            o3,
            self.pord_trait,
            self.ord_trait,
            a(self.ordering),
            self.std_prelude.map(|s| s.0),
            a(self.formatter),
            a(self.lang_box),
            a(self.lang_vec),
            a(self.lang_string),
            a(self.fmt_error),
            a(self.spec_adt),
            Some(self.display_trait),
            Some(self.debug_trait),
            Some(self.drop_trait),
            f(self.mem_drop),
            self.fmt_markers.map(|m| m.0 .0),
            self.fmt_markers.map(|m| m.1 .0),
            f(self.box_free),
            self.arith_base,
            self.fn_traits,
            self.iter_lang[0],
            self.iter_lang[1],
            self.iter_lang[2],
            self.iter_lang[3],
            self.iter_lang[4],
            self.hash_lang[0],
            self.hash_lang[1],
            self.io_lang[0],
            self.io_lang[1],
            self.io_lang[2],
        ];
        ids
    }

    /// Sets the ids `lang_ids` gives.
    pub fn set_lang_ids(&mut self, ids: [Option<u32>; LANG_IDS]) {
        let fnid = |x: Option<u32>| x.map(FnId);
        let adt = |x: Option<u32>| x.map(AdtId);
        self.str_eq = fnid(ids[0]);
        [self.clone_trait, self.default_trait, self.from_trait, self.into_trait, self.peq_trait, self.eq_trait] = [ids[1], ids[2], ids[3], ids[4], ids[5], ids[6]];
        self.ops_traits = [ids[7], ids[8], ids[9], ids[10]];
        self.arith_base = ids[28];
        self.fn_traits = ids[29];
        self.iter_lang = [ids[30], ids[31], ids[32], ids[33], ids[34]];
        self.hash_lang = [ids[35], ids[36]];
        self.io_lang = [ids[37], ids[38], ids[39]];
        (self.pord_trait, self.ord_trait, self.ordering) = (ids[11], ids[12], adt(ids[13]));
        (self.std_prelude, self.formatter) = (ids[14].map(ScopeId), adt(ids[15]));
        [self.lang_box, self.lang_vec, self.lang_string, self.fmt_error, self.spec_adt] = [adt(ids[16]), adt(ids[17]), adt(ids[18]), adt(ids[19]), adt(ids[20])];
        (self.display_trait, self.debug_trait, self.drop_trait) = (ids[21].unwrap_or(0), ids[22].unwrap_or(0), ids[23].unwrap_or(0));
        self.mem_drop = fnid(ids[24]);
        self.fmt_markers = ids[25].zip(ids[26]).map(|(a, b)| (FnId(a), FnId(b)));
        self.box_free = fnid(ids[27]);
    }
}

// ----------------------------------------------------------------------
// reading

struct De<'a, 'm> {
    rd: Win<'a>,
    m: &'m Remap,
    /// The first error: reads after it give 0s (counts 0, so the tables
    /// end), and the import fails with it.
    err: Option<Error>,
}

impl De<'_, '_> {
    fn ok<T>(&mut self, r: R<T>, z: T) -> T {
        r.unwrap_or_else(|e| {
            self.err.get_or_insert(e);
            z
        })
    }
    fn fail(&mut self) {
        self.err.get_or_insert(bad(Error::Corrupt));
    }
    fn u(&mut self) -> u32 {
        let r = self.rd.u32();
        self.ok(r, 0)
    }
    fn u64(&mut self) -> u64 {
        let r = self.rd.u();
        self.ok(r, 0)
    }
    fn n(&mut self) -> usize {
        let r = self.rd.count();
        self.ok(r, 0)
    }
    fn b(&mut self) -> bool {
        self.u() != 0
    }
    fn opt(&mut self) -> Option<u32> {
        self.u().checked_sub(1)
    }
    fn ty_of(&mut self, i: u32) -> TyId {
        let r = self.m.ty(i);
        self.ok(r, TyId(0))
    }
    fn ty(&mut self) -> TyId {
        let i = self.u();
        self.ty_of(i)
    }
    fn opt_ty(&mut self) -> Option<TyId> {
        self.opt().map(|i| self.ty_of(i))
    }
    fn sym_of(&mut self, i: u32) -> Sym {
        let r = self.m.sym(i);
        self.ok(r, Sym::from_index(0))
    }
    fn sym(&mut self) -> Sym {
        let i = self.u();
        self.sym_of(i)
    }
    fn syms(&mut self) -> Vec<Sym> {
        let n = self.n();
        (0..n).map(|_| self.sym()).collect()
    }
    fn file(&mut self) -> FileId {
        let i = self.u();
        let r = self.m.file(i);
        self.ok(r, FileId(0))
    }
    fn us(&mut self) -> Vec<u32> {
        let n = self.n();
        (0..n).map(|_| self.u()).collect()
    }
    fn tys(&mut self) -> Vec<TyId> {
        let n = self.n();
        (0..n).map(|_| self.ty()).collect()
    }
    fn bounds(&mut self) -> Vec<Bound> {
        let n = self.n();
        (0..n).map(|_| Bound { ty: self.ty(), tr: self.u(), args: self.tys() }).collect()
    }
    fn def(&mut self) -> Def {
        let (k, a, b) = (self.u(), self.u(), self.u());
        match k {
            0 => Def::Mod(ModId(a)),
            1 => Def::Adt(AdtId(a)),
            2 => Def::Prim(self.ty_of(a)),
            3 => Def::Fn(FnId(a)),
            4 => Def::Const(ConstId(a)),
            5 => Def::Variant(AdtId(a), b),
            7 => Def::TyAlias(self.ty_of(a)),
            8 => Def::Trait(a),
            k => {
                if k != 6 {
                    self.fail();
                }
                Def::Exit
            }
        }
    }
    /// A FnInfo record's head: the fn's source.
    fn src(&mut self) -> FnSrc {
        let (k, a, b) = (self.u(), self.u(), self.u());
        let ta = self.ty_of(a);
        match k {
            0 => FnSrc::User,
            1 => FnSrc::Extern,
            2 => FnSrc::Debug(ta),
            3 => FnSrc::StrEq,
            4 => FnSrc::Eq(ta),
            5 => FnSrc::Cmp(ta, b != 0),
            6 => FnSrc::Display(ta),
            7 => FnSrc::FmtImpl(ta, b != 0),
            8 => FnSrc::DropGlue(ta),
            9 => FnSrc::Entry,
            10 => FnSrc::Instance,
            11 => match stdsrc::INTRS.get(b as usize) {
                Some(&k) => FnSrc::Intrinsic(k),
                None => {
                    self.fail();
                    FnSrc::User
                }
            },
            12 => FnSrc::Clone(ta),
            18 => FnSrc::Hash(ta, self.ty_of(b)),
            13 => FnSrc::Default(ta),
            14 => FnSrc::From(ta, self.ty_of(b)),
            15 => FnSrc::Op(ta, b),
            16 => FnSrc::FnCall((b >> 8) as u8, b as u8),
            17 => FnSrc::ClosureOnce(ta),
            19 => FnSrc::ArrayIter(ta),
            20 => FnSrc::Ctor(ta, b),
            21 => FnSrc::ClosureFn(ta),
            22 => FnSrc::StrFn(b as u8),
            23 => FnSrc::AssocConst(ConstId(b)),
            _ => {
                self.fail();
                FnSrc::User
            }
        }
    }
    /// A whole FnInfo record.
    fn fninfo(&mut self) -> FnInfo {
        let src = self.src();
        let file = self.file();
        let scope = ScopeId(self.u());
        let k = self.n();
        let params = (0..k).map(|_| ParamInfo { name: self.opt().map(|s| self.sym_of(s)), mutable: self.b(), sp: Sp::default() }).collect();
        let self_ty = self.opt_ty();
        let lts = self.b().then(|| alloc::boxed::Box::new(FnLts { names: self.syms(), self_slots: self.us(), impl_lts: self.u() }));
        let parent_generics = self.u();
        let bounds = self.bounds();
        FnInfo { src, body: None, file, scope, params, self_ty, lts, parent_generics, bounds }
    }
    fn data(&mut self) -> DataId {
        let i = self.u();
        let r = self.m.data(i);
        self.ok(r, DataId(0))
    }
    /// A const's value (`En::cval`), `depth` deep in aggregates.
    fn cval(&mut self, depth: u32) -> CVal {
        let k = self.u64();
        if depth > 64 {
            self.fail();
        }
        match k {
            0 => {
                let (lo, hi) = (self.u64(), self.u64());
                CVal::Int((lo as u128 | (hi as u128) << 64) as i128)
            }
            1 => CVal::Float(f64::from_bits(self.u64())),
            2 => CVal::Bool(self.b()),
            3 => CVal::Char(self.u()),
            4 => CVal::Str(self.data()),
            5 => CVal::Ref(self.data(), self.opt()),
            _ if self.err.is_some() => CVal::Agg(Vec::new()),
            _ => {
                let n = self.n();
                let xs = (0..n).map(|_| self.cval(depth + 1)).collect();
                if k == 6 { CVal::Agg(xs) } else { CVal::Variant((k - 7) as u32, xs) }
            }
        }
    }
    fn self_kind(&mut self) -> SelfKind {
        [SelfKind::None, SelfKind::Value, SelfKind::Ref, SelfKind::RefMut, SelfKind::Boxed][(self.u() as usize).min(4)]
    }
}

impl Sema {
    /// [`import_std_from`](Sema::import_std_from) over the whole section
    /// `sec` (tests).
    #[cfg(test)]
    pub fn import_std(&mut self, sec: &[u8], m: &Remap) -> R<()> {
        self.import_std_from(Win::of(sec.to_vec()), m)
    }

    /// Imports std's tables (the sema section, read through `w`, its ids
    /// through `m`) into a crate that has its root file and nothing
    /// declared yet. `w` reads a window at a time (F3a); the FnInfo
    /// records stay in the file (`StdInfos`).
    pub fn import_std_from(&mut self, w: Win, m: &Remap) -> R<()> {
        if m.fns.lo != 0 || m.adts.lo != 0 {
            return Err(Error::Corrupt);
        }
        let mut d = De { rd: w, m, err: None };
        let n = d.n();
        let (mut heads, mut ix) = (Vec::with_capacity(n), Vec::with_capacity(n / INFO_GROUP + 2));
        for i in 0..n {
            if i % INFO_GROUP == 0 {
                ix.push(d.rd.at());
            }
            heads.push((d.opt().map(ScopeId), ModId(d.u())));
            let len = d.u();
            d.rd.skip(len as usize);
        }
        ix.push(d.rd.at());
        self.scopes.set_lib(heads, ix);
        let n = d.n();
        for _ in 0..n {
            let scope = ScopeId(d.u());
            let parent = d.opt().map(ModId);
            let path = match d.rd.bytes() {
                Ok(r) => String::from(core::str::from_utf8(r).unwrap_or("")),
                Err(e) => {
                    d.err.get_or_insert(e);
                    String::new()
                }
            };
            let file = d.file();
            self.mods.push(ModInfo { scope, parent, path, file });
        }
        let n = d.n();
        // each record's start (its length's), then the end: 4 B a fn
        let mut ix = Vec::with_capacity(n / INFO_GROUP + 2);
        // std's synthesized fns (built, in libstd.a) are found, not
        // rebuilt (drop glue: through `tcx.drop_glue`, F's), and its
        // FnCall impls: from each record's head
        for i in 0..n {
            // the record's head (its source), then past the rest
            if i % INFO_GROUP == 0 {
                ix.push(d.rd.at());
            }
            let len = d.u();
            let at = d.rd.at();
            let src = d.src();
            let used = d.rd.at() - at;
            if used > len {
                d.fail();
            }
            d.rd.skip(len.saturating_sub(used) as usize);
            use FnSrc::*;
            match src {
                Debug(_) | Eq(_) | Cmp(..) | Display(_) | FmtImpl(..) | Clone(_) | Default(_) | From(..) | ClosureOnce(_) | Hash(..) => self.synth.push(FnId(i as u32)),
                FnCall(k, n) => self.fn_calls.push((k, n, FnId(i as u32))),
                _ => {}
            }
        }
        ix.push(d.rd.at());
        self.fninfo.set_lib(n as u32, ix);
        let n = d.n();
        for _ in 0..n {
            let bits = d.u();
            let derive_default = d.opt();
            let k = d.n();
            let ctors = (0..k).map(|_| [CtorKind::Unit, CtorKind::Tuple, CtorKind::Named][d.u() as usize % 3]).collect();
            let (params, lifetimes, copy_params) = (d.u(), d.u(), d.u64());
            let bit = |k: u32| bits >> k & 1 != 0;
            self.adtinfo.push(AdtInfo {
                derive_debug: bit(0),
                derive_eq: bit(1),
                derive_clone: bit(2),
                derive_total_eq: bit(3),
                derive_pord: bit(4),
                derive_ord: bit(5),
                derive_default,
                derive_hash: bit(6),
                ctors,
                params,
                lifetimes,
                copy_params,
            });
        }
        let n = d.n();
        for _ in 0..n {
            let (a, m) = (AdtId(d.u()), d.u64());
            self.tcx.copy_args.push((a, m));
        }
        let n = d.n();
        for _ in 0..n {
            let (adt, name, def, self_kind) = (AdtId(d.u()), d.sym(), d.def(), d.self_kind());
            self.methods.push(Method { adt, name, def, self_kind });
        }
        let n = d.n();
        for _ in 0..n {
            let (name, generics, k) = (d.sym(), d.u(), d.n());
            let items = (0..k).map(|_| {
                let (name, decl, v) = (d.sym(), FnId(d.u()), d.u());
                TraitItem { name, decl, has_default: v & 1 != 0, self_kind: d.self_kind(), sized: v & 2 != 0 }
            }).collect();
            let supers = d.bounds();
            let fmt = d.opt().map(|f| if f == 0 { FmtTrait::Display } else { FmtTrait::Debug });
            let (self_defaults, declared, assoc, own_assoc, file) = (d.u64(), d.u(), d.syms(), d.u(), d.file());
            self.traits.push(TraitInfo { name, generics, items, supers, fmt, self_defaults, declared, assoc, own_assoc, file, sp: Sp::default() });
        }
        let n = d.n();
        let (mut heads, mut ix) = (Vec::with_capacity(n), Vec::with_capacity(n / INFO_GROUP + 2));
        for i in 0..n {
            if i % INFO_GROUP == 0 {
                ix.push(d.rd.at());
            }
            heads.push((d.u(), d.ty(), d.u()));
            let len = d.u();
            d.rd.skip(len as usize);
        }
        ix.push(d.rd.at());
        self.impls.set_lib(heads, ix);
        let n = d.n();
        self.trait_decls.set_dense((0..n).map(|_| (d.u(), d.u())).collect());
        self.set_lang_ids(core::array::from_fn(|_| d.opt()));
        self.prelude = ScopeId(d.u());
        self.fmt_result = d.ty();
        let n = d.n();
        for _ in 0..n {
            let x = (ScopeId(d.u()), d.ty(), d.sym(), d.ty());
            self.assoc_env.push(x);
        }
        let n = d.n();
        for _ in 0..n {
            let x = (FnId(d.u()), d.u());
            self.hidden.push(x);
        }
        let n = d.n();
        for _ in 0..n {
            let a = AdtId(d.u());
            let bs = d.bounds();
            self.adt_bounds.push((a, bs));
        }
        self.std_mods = d.us().into_iter().map(ModId).collect();
        for f in d.us() {
            self.track_caller.insert(FnId(f));
        }
        let n = d.n();
        for _ in 0..n {
            let (g, args, f) = (FnId(d.u()), d.tys(), FnId(d.u()));
            // sorted by (generic, args), as `instance` searches it (the
            // args' type ids are the crate's now, so in another order)
            if let Err(k) = self.instances.binary_search_by(|x| (x.0, &x.1).cmp(&(g, &args))) {
                self.instances.insert(k, (g, args, f));
            }
        }
        // G14: the consts, at the writer's ids (the crate has none yet)
        let n = d.n();
        for _ in 0..n {
            let (name, ty, file, scope, self_ty, is_static, data) = (d.sym(), d.ty(), d.file(), ScopeId(d.u()), d.opt_ty(), d.b(), d.opt());
            let data = data.map(|i| d.ok(m.data(i), DataId(0)));
            let init = d.opt().map(FnId);
            let val = if d.b() { CState::Done(d.cval(0)) } else { CState::Failed };
            self.consts.push(ConstInfo { name, ty, body: None, file, scope, self_ty, val, sp: Sp::default(), is_static, mutable: false, data, init });
        }
        // std's symbols are taken (its fns are global in libstd.a:
        // `unique_symbol` asks `Fns::lib_find`); its generic fns are
        // instantiated once needed (as embedded: `need`). None is decoded
        // here.
        for i in 0..self.tcx.fns.len() {
            if self.tcx.fns.generic(i) {
                self.lazy.insert(FnId(i as u32));
            }
        }
        self.synth_done = self.synth.len();
        match d.err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

/// G14: a const's value is written and read back the same (its data ids
/// go through the Remap; none here), and a cut one is an error.
#[cfg(test)]
#[test]
fn cval_round_trip() {
    let v = CVal::Agg(alloc::vec![
        CVal::Int(-5),
        CVal::Int(i128::MAX),
        CVal::Float(-0.5),
        CVal::Bool(true),
        CVal::Char(0x10ffff),
        CVal::Variant(3, alloc::vec![CVal::Agg(Vec::new()), CVal::Variant(0, Vec::new())]),
    ]);
    let mut e = En(Vec::new());
    e.cval(&v);
    let m = Remap::default();
    let mut d = De { rd: Win::of(e.0.clone()), m: &m, err: None };
    assert_eq!(d.cval(0), v);
    assert!(d.err.is_none());
    let mut d = De { rd: Win::of(e.0[..e.0.len() - 1].to_vec()), m: &m, err: None };
    d.cval(0);
    assert!(d.err.is_some());
}
