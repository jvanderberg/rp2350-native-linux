//! Semantic analysis: name resolution, type checking and IR building
//! (docs/rust-compiler-plan.md 3.1, 3.2). Owner: workstream E.
//!
//! Pass 1 ([`collect`]) parses the item headers of the file into the crate
//! index (`Sema::hdr`) and fills `Tcx` with every ADT, function signature
//! and const type. Pass 2 takes one function at a time from `Sema::queue`:
//! it parses the body into a per-body arena that is cleared afterwards,
//! type-checks it ([`typeck`], which also collects the items declared
//! inside it) and builds its IR (`crate::ir::build`).
//!
//! # Symbols
//!
//! Every function this crate defines gets an ELF symbol that C and the
//! runtime cannot name, because it contains `.`:
//!
//! - `rs.PATH.NAME` for a user function, `PATH` being its modules
//!   (`rs.main`, `rs.geom.area`);
//! - `rs.PATH.TYPE.NAME` for a method or associated function
//!   (`rs.Point.new`);
//! - `rs.OUTER.NAME` for an item declared in the body of `OUTER`
//!   (`rs.main.helper`);
//! - `rs.dbg.N` for the generated `Debug::fmt` of type N (or the thunk to
//!   its `impl fmt::Debug`), `rs.disp.N` for the thunk to its `impl
//!   fmt::Display`, `rs.eq.N` for its `PartialEq::eq`, `rs.str_eq` for
//!   `&str` equality;
//! - `rs.PATH.TYPE.Display.fmt` / `rs.PATH.TYPE.Debug.fmt` for the `fmt` of
//!   those impls;
//! - `.2`, `.3`, ... appended when a name is taken already (two nested
//!   `fn helper` in different blocks of one body).
//!
//! The entry point is `rs_user_main` (rsrt.h); runtime functions keep
//! their C names.

pub mod collect;
pub mod consts;
pub mod fmt;
pub mod infer;
pub mod mono;
pub mod traits;
pub mod rt;
pub mod stdmeta;
pub mod stdsrc;
pub mod typeck;

#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec::Vec;

use crate::diag::{Diag, FileId, Level};
use crate::ir::Body;
use crate::syntax::ast::Sp;
use crate::syntax::intern::{Interner, Sym};
use crate::syntax::Edition;
use crate::ty::{AdtId, DataDef, DataId, FloatTy, FnId, IntTy, Mutbl, Tcx, TyId, TyKind};

pub use consts::CVal;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub edition: Edition,
    pub overflow_checks: bool,
    /// Called at each `Phase` (memory measurement; None normally).
    pub probe: Option<fn(Phase)>,
    /// Check every std-lite fn, used or not (tests: borrowck over all of
    /// std); normally one is checked once something needs it.
    pub all_std: bool,
    /// A library crate (`-Z build-std`, docs/rsc-m5-rmeta.md section 6):
    /// no `fn main` wanted, and no entry point (`rs_user_main`) made.
    pub lib: bool,
}

impl Options {
    /// Overflow checks on, no probe.
    pub fn new(edition: Edition) -> Options {
        Options { edition, overflow_checks: true, probe: None, all_std: false, lib: false }
    }
}

/// Where analysis hands each function's IR as soon as it is built and
/// validated (plan 4: one body at a time). Analysis keeps nothing of a
/// body it has handed over. Bodies come in queue order (the source's
/// functions as they are reached), then `rs_user_main`, then the
/// synthesized functions (`rs.dbg.N`, `rs.eq.N`, `rs.str_eq`).
pub trait BodySink {
    /// `sy`: the names, for printing.
    fn body(&mut self, tcx: &mut Tcx, sy: &Interner, body: Body);
    /// Called once, when analysis reports its first error (bodies with no
    /// errors of their own still come, to be checked).
    fn failed(&mut self) {}
    /// A generic fn's body (`FnDef::generics > 0`), to be borrow-checked
    /// (and printed) but not compiled: analysis keeps it, to instantiate.
    /// Its instances come later through `body`, `instance_of` set.
    fn generic_body(&mut self, _tcx: &mut Tcx, _sy: &Interner, _body: &mut Body) {}
    /// The contents of source file `path` (a `mod NAME;`), None if there
    /// is none.
    fn load_file(&mut self, _path: &str) -> Option<Vec<u8>> {
        None
    }
    /// The crate's source files (`FileId` n is `files[n]`), once analysis
    /// is done, with or without errors: for printing diagnostics.
    fn files(&mut self, _files: &[crate::ty::SourceFile]) {}
}

/// A sink that keeps every body (tests, and tools that want them all).
#[derive(Default)]
pub struct Collect(pub Vec<Body>);

impl BodySink for Collect {
    fn body(&mut self, _tcx: &mut Tcx, _sy: &Interner, body: Body) {
        self.0.push(body);
    }
    fn generic_body(&mut self, _tcx: &mut Tcx, _sy: &Interner, body: &mut Body) {
        self.0.push(body.clone());
    }
}

/// Points in analysis a `probe` sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Pass 1 parsed (the header AST is live).
    Parsed,
    /// Item headers collected and the header AST dropped: what is live now
    /// is the crate index.
    Collected,
    /// Before parsing a body, after parsing it, after type checking it, and
    /// after its IR is handed over.
    BodyStart(FnId),
    BodyParsed(FnId),
    BodyChecked(FnId),
    BodyEnd(FnId),
}

/// The result of analysis: the tables and names (the bodies went to the
/// `BodySink`).
pub struct Crate {
    pub tcx: Tcx,
    pub sy: Interner,
    /// With `Options::lib` (std's build): std.rmeta's sema section.
    pub std_sema: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstId(pub u32);

/// What a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Def {
    Mod(ModId),
    Adt(AdtId),
    Prim(TyId),
    Fn(FnId),
    Const(ConstId),
    /// A struct's constructor (variant 0) or an enum variant.
    Variant(AdtId, u32),
    /// `std::process::exit` and friends.
    Exit,
    /// A type alias (`fmt::Result`).
    TyAlias(TyId),
    /// A trait (`Sema::traits`).
    Trait(u32),
}

/// The formatting traits, std's `Display` and `Debug` (real traits, whose
/// impls for primitives, `str`, tuples, arrays and derived ADTs are
/// compiler-known).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmtTrait {
    Display,
    Debug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ns {
    Type,
    Value,
}

/// Items visible in a module or a block. Lookup goes to `parent` (the
/// enclosing block's items, or nothing for a module), then the prelude.
/// A scope's names: (name, namespace, what it is).
pub type Names = Vec<(Sym, Ns, Def)>;

/// Decodes an imported library's scope names (std.rmeta's sema section).
pub trait LazyScopes {
    /// The names of the `k`th scope of the group at `off`, `len` bytes. A
    /// read error gives none and makes [`failed`](LazyScopes::failed) true.
    fn load(&self, off: u32, len: u32, k: u32) -> Names;
    fn failed(&self) -> bool;
}

/// `Sema::scopes`, by ScopeId: every scope's parent and module, and its
/// names; a library scope's names (std's ~1,350 scopes, most of them its
/// fns' and impls' parameter scopes) decoded on first use (lazy scopes,
/// ~97 KB eager before). A compile reads std's prelude (0), its root (1,
/// the crate's), and the module scopes its paths name.
#[derive(Default)]
pub struct Scopes {
    heads: Vec<(Option<ScopeId>, ModId)>,
    lib: crate::util::LazySlots<Names>,
    /// The offset of every [`INFO_GROUP`]th library scope's record, then
    /// the end
    ix: Vec<u32>,
    own: Vec<Names>,
    src: Option<alloc::rc::Rc<dyn LazyScopes>>,
}

impl Scopes {
    /// The library's scopes: their heads, and their records from `ix`
    /// (one offset per [`INFO_GROUP`]). The table must be empty.
    pub fn set_lib(&mut self, heads: Vec<(Option<ScopeId>, ModId)>, ix: Vec<u32>) {
        assert!(self.heads.is_empty());
        self.lib = crate::util::LazySlots::new(heads.len() as u32);
        self.heads = heads;
        self.ix = ix;
    }
    pub fn attach(&mut self, src: alloc::rc::Rc<dyn LazyScopes>) {
        self.src = Some(src);
    }
    pub fn len(&self) -> usize {
        self.heads.len()
    }
    pub fn is_empty(&self) -> bool {
        self.heads.is_empty()
    }
    /// The library's scopes are `0..lib_len()`.
    pub fn lib_len(&self) -> usize {
        self.lib.len()
    }
    pub fn push(&mut self, parent: Option<ScopeId>, module: ModId) -> ScopeId {
        self.heads.push((parent, module));
        self.own.push(Vec::new());
        ScopeId(self.heads.len() as u32 - 1)
    }
    pub fn parent(&self, s: ScopeId) -> Option<ScopeId> {
        self.heads[s.0 as usize].0
    }
    pub fn module(&self, s: ScopeId) -> ModId {
        self.heads[s.0 as usize].1
    }
    pub fn names(&self, s: ScopeId) -> &Names {
        let i = s.0 as usize;
        if i < self.lib.len() {
            return self.lib.get_or_init(s.0, || {
                let g = i / INFO_GROUP;
                let (o, e) = (self.ix[g], self.ix.get(g + 1).copied().unwrap_or(0));
                self.src.as_ref().expect("std's scopes without their reader").load(o, e.wrapping_sub(o), (i % INFO_GROUP) as u32)
            });
        }
        &self.own[i - self.lib.len()]
    }
    pub fn names_mut(&mut self, s: ScopeId) -> &mut Names {
        let i = s.0 as usize;
        if i < self.lib.len() {
            self.names(s);
            return self.lib.get_mut(s.0).unwrap();
        }
        &mut self.own[i - self.lib.len()]
    }
    /// A read error decoding a library scope.
    pub fn load_failed(&self) -> bool {
        self.src.as_ref().is_some_and(|s| s.failed())
    }
}

pub struct ModInfo {
    pub scope: ScopeId,
    pub parent: Option<ModId>,
    /// For symbols: "" for the crate root, "geom." for `mod geom`.
    pub path: String,
    /// The source file its items are in.
    pub file: FileId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtorKind {
    Unit,
    Tuple,
    Named,
}

pub struct AdtInfo {
    pub derive_debug: bool,
    pub derive_eq: bool,
    /// `#[derive(Clone)]`: Clone is compiler-known (`rs.clone.N`) when
    /// every argument is Clone.
    pub derive_clone: bool,
    /// `#[derive(Eq)]` (with PartialEq's `derive_eq`).
    pub derive_total_eq: bool,
    /// `#[derive(PartialOrd)]`, `#[derive(Ord)]`.
    pub derive_pord: bool,
    pub derive_ord: bool,
    /// `#[derive(Default)]`: the variant built (a struct's 0, an enum's
    /// `#[default]` one); compiler-known (`rs.default.N`).
    pub derive_default: Option<u32>,
    /// `#[derive(Hash)]`: compiler-known (`rs.hash.N`, contract 3.3).
    pub derive_hash: bool,
    pub ctors: Vec<CtorKind>,
    /// Generic parameter count (Option 1, Result 2, user ADTs 0).
    pub params: u32,
    /// Lifetime parameter count (`struct Parser<'a>`: 1); their region
    /// slots are in `Tcx::adt_regions`.
    pub lifetimes: u32,
    /// The parameters declared `T: Copy` (bit n: parameter n).
    pub copy_params: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfKind {
    /// An associated function: no `self`.
    None,
    Value,
    Ref,
    RefMut,
    /// G139: `self: Box<Self>` (found at an autoderef step `Box<X>`,
    /// Self = X; dispatchable through `Box<dyn Tr>`)
    Boxed,
}

/// An inherent associated item: `impl T { fn name ... }` or a const.
pub struct Method {
    pub adt: AdtId,
    pub name: Sym,
    pub def: Def,
    pub self_kind: SelfKind,
}

#[derive(Clone, Copy, Debug)]
pub struct ParamInfo {
    /// None for `_`.
    pub name: Option<Sym>,
    pub mutable: bool,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FnSrc {
    /// A Rust function with a body in the source.
    User,
    /// A runtime or libc function.
    Extern,
    /// The generated Debug::fmt of a type.
    Debug(TyId),
    /// `rs.str_eq`.
    StrEq,
    /// The generated PartialEq::eq of a type (`rs.eq.N`).
    Eq(TyId),
    /// The compiler-known `PartialOrd::partial_cmp` (true: `rs.pcmp.N`)
    /// or `Ord::cmp` (`rs.cmp.N`) of a type.
    Cmp(TyId, bool),
    /// The `rs_fmt_fn` of a type with `impl fmt::Display` (`rs.disp.N`),
    /// calling the user's `fmt`.
    Display(TyId),
    /// `<T as Display>::fmt` (or Debug's, the bool) of a type whose impl
    /// is compiler-known: `fn(&T, &mut Formatter) -> fmt::Result`.
    FmtImpl(TyId, bool),
    /// `rs.drop.N`, the drop glue of a type.
    DropGlue(TyId),
    /// `rs_user_main`.
    Entry,
    /// An instance of a generic fn (`FnDef::instance_of`), its body a
    /// substituted copy of the generic one.
    Instance,
    /// A `std::intrinsics` fn: the builder lowers its calls in place.
    Intrinsic(stdsrc::Intr),
    /// `rs.hash.N`, the derived `Hash::hash::<H>` of a type (the second):
    /// `fn(&T, &mut H)`.
    Hash(TyId, TyId),
    /// `rs.clone.N`, the compiler-known `Clone::clone` of a type:
    /// `fn(&T) -> T`.
    Clone(TyId),
    /// `rs.default.N`, the compiler-known `Default::default`: `fn() -> T`.
    Default(TyId),
    /// `rs.from.N`, a compiler-known `From::from`: `fn(A) -> B`, a cast.
    From(TyId, TyId),
    /// `rs.op`, the compiler-known std::ops impl K (Sema::op_k) of a
    /// primitive: `fn(T, R) -> T`, `fn(T) -> T` or `fn(&mut T, R)`, with a
    /// caller location (its panics are its caller's, as core's
    /// `#[track_caller]` impls). The u32: `R.0 << 5 | K` (R is T but for a
    /// shift).
    Op(TyId, u32),
    /// `rs.call.K.N`, an Fn trait's `call*` (closure kind K as u8) at
    /// arity N: no body (ir::build::closure::fn_call_decl).
    FnCall(u8, u8),
    /// `rs.closure_once.N`, the FnOnce shim of an Fn or FnMut closure type.
    ClosureOnce(TyId),
    /// `rs.arr_iter.N`, the compiler-known `IntoIterator::into_iter` of an
    /// array type, or a reference to one (G3a: Sema::array_iter).
    ArrayIter(TyId),
    /// `rs.ctor.N`, a tuple struct's or variant's constructor as a fn value
    /// (G48): generic over the ADT `Adt(a, Param(0..))`, at variant u32.
    Ctor(TyId, u32),
    /// `rs.closure_fn.N`, a non-capturing closure as a fn pointer (G80):
    /// generic over its parent's parameters, `Closure(c, Param(0..))`.
    ClosureFn(TyId),
    /// G82: an associated const's fn: a trait's declaration, or an impl's
    /// (its body the const's value).
    AssocConst(ConstId),
    /// `rs.str_fn.K`, str's compiler-known `len` (0), `is_empty` (1) or
    /// `as_bytes` (2) as a fn value (G93: `.map(str::len)`).
    StrFn(u8),
}

/// The std::ops trait (Sema::op_trait's `which`) of binary operator `op`
/// (`op=` with `assign`); none for `&&`, `||` and the comparisons.
pub fn bin_which(op: crate::syntax::ast::BinOp, assign: bool) -> Option<usize> {
    let o = op as usize;
    let w = match o {
        0..=4 => 4 + o,
        7..=11 => 9 + o,
        _ => return None,
    };
    Some(w + if !assign { 0 } else if o <= 4 { 7 } else { 5 })
}

/// A set of FnIds: a bitset (a BTreeSet's insert and remove are ~2.5 KiB
/// of the board's text).
#[derive(Default)]
pub struct FnSet {
    bits: Vec<u32>,
    n: u32,
}

impl FnSet {
    pub fn contains(&self, f: &FnId) -> bool {
        self.bits.get(f.0 as usize / 32).is_some_and(|w| w & (1 << (f.0 % 32)) != 0)
    }
    pub fn insert(&mut self, f: FnId) {
        let w = f.0 as usize / 32;
        if self.bits.len() <= w {
            self.bits.resize(w + 1, 0);
        }
        self.n += !self.contains(&f) as u32;
        self.bits[w] |= 1 << (f.0 % 32);
    }
    pub fn remove(&mut self, f: &FnId) -> bool {
        let had = self.contains(f);
        if had {
            self.bits[f.0 as usize / 32] &= !(1 << (f.0 % 32));
            self.n -= 1;
        }
        had
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
}

/// Trait method declarations: FnId to (trait, item). The imported ones
/// as std.rmeta has them, a Vec indexed by FnId (`(u32::MAX, 0)`: none);
/// the crate's in `extra` (FnId to its index in `vals`), as the crate's
/// FnIds come after all of std's (a BTreeMap's insert is ~0.7 KiB of text).
#[derive(Default)]
pub struct DeclMap {
    dense: Vec<(u32, u32)>,
    extra: crate::util::IdMap,
    vals: Vec<(u32, u32)>,
}

impl DeclMap {
    pub fn get(&self, f: &FnId) -> Option<&(u32, u32)> {
        match self.dense.get(f.0 as usize) {
            Some(x) => Some(x).filter(|x| x.0 != u32::MAX),
            None => self.extra.get(f.0).map(|k| &self.vals[k as usize]),
        }
    }
    pub fn contains_key(&self, f: &FnId) -> bool {
        self.get(f).is_some()
    }
    pub fn insert(&mut self, f: FnId, v: (u32, u32)) {
        if let Some(x) = self.dense.get_mut(f.0 as usize) {
            *x = v;
        } else if let Some(k) = self.extra.get(f.0) {
            self.vals[k as usize] = v;
        } else {
            self.extra.insert(f.0, self.vals.len() as u32);
            self.vals.push(v);
        }
    }
    /// The table as std.rmeta stores it: indexed by FnId, up to the last one.
    pub fn dense(&self) -> Vec<(u32, u32)> {
        let n = self.extra.iter().map(|x| x.0 as usize + 1).fold(self.dense.len(), usize::max);
        (0..n).map(|i| self.get(&FnId(i as u32)).copied().unwrap_or((u32::MAX, 0))).collect()
    }
    /// The imported table (std.rmeta's), replacing what this held.
    pub fn set_dense(&mut self, d: Vec<(u32, u32)>) {
        *self = DeclMap { dense: d, ..DeclMap::default() };
    }
}

/// Library FnInfo records per offset kept ([`Infos`]).
pub const INFO_GROUP: usize = 16;

/// Decodes an imported library's FnInfo record (std.rmeta's sema section).
pub trait LazyInfos {
    /// The `k`th record of the group at `off`, `len` bytes: records each
    /// with its length first. A read error gives a placeholder and makes
    /// [`failed`](LazyInfos::failed) true.
    fn load(&self, off: u32, len: u32, k: u32) -> FnInfo;
    fn failed(&self) -> bool;
}

/// `Sema::fninfo`, by fn id: a `Vec<FnInfo>`'s indexing, `get`, `len`,
/// `push` and `iter`, with the library's FnInfos (ids `0..lib`, std's)
/// decoded from their records on first access (a compile uses ~60 of
/// std's ~900). `iter` decodes every one (tests).
#[derive(Default)]
pub struct Infos {
    lib: crate::util::LazySlots<FnInfo>,
    /// The offset in the section of every [`INFO_GROUP`]th library record,
    /// then the end (C5: not one a fn)
    ix: Vec<u32>,
    own: Vec<FnInfo>,
    src: Option<alloc::rc::Rc<dyn LazyInfos>>,
}

impl Infos {
    /// Make ids `0..n` the library's, record `i` the `i % INFO_GROUP`th
    /// from `ix[i / INFO_GROUP]`; they decode once [`attach`](Infos::attach)
    /// gives the reader.
    pub fn set_lib(&mut self, n: u32, ix: Vec<u32>) {
        self.lib = crate::util::LazySlots::new(n);
        self.ix = ix;
    }
    pub fn attach(&mut self, src: alloc::rc::Rc<dyn LazyInfos>) {
        self.src = Some(src);
    }
    pub fn len(&self) -> usize {
        self.lib.len() + self.own.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn push(&mut self, f: FnInfo) {
        self.own.push(f)
    }
    pub fn get(&self, i: usize) -> Option<&FnInfo> {
        if i < self.lib.len() {
            return Some(self.lib.get_or_init(i as u32, || {
                // (the end is there: `set_lib`)
                let g = i / INFO_GROUP;
                let (o, e) = (self.ix[g], self.ix.get(g + 1).copied().unwrap_or(0));
                self.src.as_ref().expect("std's FnInfos without their reader").load(o, e.wrapping_sub(o), (i % INFO_GROUP) as u32)
            }));
        }
        self.own.get(i - self.lib.len())
    }
    pub fn get_mut(&mut self, i: usize) -> Option<&mut FnInfo> {
        if i < self.lib.len() {
            self.get(i);
            return self.lib.get_mut(i as u32);
        }
        self.own.get_mut(i - self.lib.len())
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &FnInfo> + ExactSizeIterator + '_ {
        (0..self.len()).map(|i| &self[i])
    }
    /// A read error decoding a library FnInfo.
    pub fn load_failed(&self) -> bool {
        self.src.as_ref().is_some_and(|s| s.failed())
    }
}

impl core::ops::Index<usize> for Infos {
    type Output = FnInfo;
    fn index(&self, i: usize) -> &FnInfo {
        self.get(i).expect("fn id out of range")
    }
}

impl core::ops::IndexMut<usize> for Infos {
    fn index_mut(&mut self, i: usize) -> &mut FnInfo {
        self.get_mut(i).expect("fn id out of range")
    }
}

/// Decodes an imported library's impl header (std.rmeta's sema section).
pub trait LazyImpls {
    /// The `k`th impl of the group at `off`, `len` bytes. A read error
    /// gives a placeholder and makes [`failed`](LazyImpls::failed) true.
    fn load(&self, off: u32, len: u32, k: u32) -> traits::ImplInfo;
    fn failed(&self) -> bool;
}

/// `Sema::impls`, by impl index: a `Vec<ImplInfo>`'s indexing, `len`,
/// `push` and `iter`, with the library's impls (indices `0..lib`, std's
/// ~800) decoded on first access but for their heads, `(tr, self_ty,
/// generics)`, which are kept for all: the sites that look for an impl
/// filter by them first, so only candidates decode (lazy impls; ~136 KB of
/// eager headers before). Indices are stable: `Sel::Impl(i)`.
#[derive(Default)]
pub struct Impls {
    heads: Vec<(u32, TyId, u32)>,
    lib: crate::util::LazySlots<traits::ImplInfo>,
    /// The offset of every [`INFO_GROUP`]th library impl's record in the
    /// section, then the end
    ix: Vec<u32>,
    own: Vec<traits::ImplInfo>,
    src: Option<alloc::rc::Rc<dyn LazyImpls>>,
}

impl Impls {
    /// The library's impls: their heads, and their records from `ix`
    /// (one offset per [`INFO_GROUP`]), decoded once
    /// [`attach`](Impls::attach) gives the reader. The table must be empty.
    pub fn set_lib(&mut self, heads: Vec<(u32, TyId, u32)>, ix: Vec<u32>) {
        assert!(self.heads.is_empty());
        self.lib = crate::util::LazySlots::new(heads.len() as u32);
        self.heads = heads;
        self.ix = ix;
    }
    pub fn attach(&mut self, src: alloc::rc::Rc<dyn LazyImpls>) {
        self.src = Some(src);
    }
    pub fn len(&self) -> usize {
        self.heads.len()
    }
    pub fn is_empty(&self) -> bool {
        self.heads.is_empty()
    }
    /// The library's impls are `0..lib_len()`; the crate's follow.
    pub fn lib_len(&self) -> usize {
        self.lib.len()
    }
    /// Impl `i`'s trait, without decoding it.
    pub fn tr(&self, i: usize) -> u32 {
        self.heads[i].0
    }
    /// Impl `i`'s self type, without decoding it.
    pub fn self_ty(&self, i: usize) -> TyId {
        self.heads[i].1
    }
    /// Impl `i`'s number of parameters, without decoding it.
    pub fn generics(&self, i: usize) -> u32 {
        self.heads[i].2
    }
    pub fn push(&mut self, im: traits::ImplInfo) {
        self.heads.push((im.tr, im.self_ty, im.generics));
        self.own.push(im)
    }
    pub fn get(&self, i: usize) -> Option<&traits::ImplInfo> {
        if i < self.lib.len() {
            return Some(self.lib.get_or_init(i as u32, || {
                let g = i / INFO_GROUP;
                let (o, e) = (self.ix[g], self.ix.get(g + 1).copied().unwrap_or(0));
                self.src.as_ref().expect("std's impls without their reader").load(o, e.wrapping_sub(o), (i % INFO_GROUP) as u32)
            }));
        }
        self.own.get(i - self.lib.len())
    }
    /// (`heads` stays: a crate impl's tr, self type and generics are
    /// never written after its push)
    pub fn get_mut(&mut self, i: usize) -> Option<&mut traits::ImplInfo> {
        if i < self.lib.len() {
            self.get(i);
            return self.lib.get_mut(i as u32);
        }
        self.own.get_mut(i - self.lib.len())
    }
    /// Every impl, decoding the library's (the std writer and tests).
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &traits::ImplInfo> + ExactSizeIterator + '_ {
        (0..self.len()).map(|i| &self[i])
    }
    /// A read error decoding a library impl.
    pub fn load_failed(&self) -> bool {
        self.src.as_ref().is_some_and(|s| s.failed())
    }
}

impl core::ops::Index<usize> for Impls {
    type Output = traits::ImplInfo;
    fn index(&self, i: usize) -> &traits::ImplInfo {
        self.get(i).expect("impl index out of range")
    }
}

impl core::ops::IndexMut<usize> for Impls {
    fn index_mut(&mut self, i: usize) -> &mut traits::ImplInfo {
        self.get_mut(i).expect("impl index out of range")
    }
}

pub struct FnInfo {
    pub src: FnSrc,
    /// The body's span in `file` (User only).
    pub body: Option<Sp>,
    pub file: FileId,
    pub scope: ScopeId,
    pub params: Vec<ParamInfo>,
    /// `Self` inside an impl.
    pub self_ty: Option<TyId>,
    /// The signature's lifetime names, for `let` annotations in the body
    /// (None: it has none).
    pub lts: Option<alloc::boxed::Box<FnLts>>,
    /// The type parameters of the impl a method is in (`Param(0..n)`; its
    /// own come after).
    pub parent_generics: u32,
    /// The trait bounds in force in the body (the impl's, then its own;
    /// a trait method's start with `Self: Trait`). Copy bounds are in
    /// `FnDef::copy_params`.
    pub bounds: Vec<traits::Bound>,
}

/// The lifetimes a body's types can name: the signature's lifetime
/// parameters, numbered as in its SigRegions (1..; an impl's anonymous
/// ones are `ANON_LT`), and the region slots of `Self`.
#[derive(Clone, Debug, Default)]
pub struct FnLts {
    pub names: Vec<Sym>,
    pub self_slots: Vec<u32>,
    /// How many of `names` are the impl's (they come first).
    pub impl_lts: u32,
}

#[derive(Clone, Debug)]
pub enum CState {
    Todo,
    Busy,
    Done(CVal),
    Failed,
}

pub struct ConstInfo {
    pub name: Sym,
    pub ty: TyId,
    /// The initializer's span (a lazy body), or None for built-in ones.
    pub body: Option<Sp>,
    pub file: FileId,
    pub scope: ScopeId,
    pub self_ty: Option<TyId>,
    pub val: CState,
    pub sp: Sp,
    /// A `static`: used as the place `*_t`, `_t` its DataDef::Static's
    /// address (`data`, made on first use).
    pub is_static: bool,
    /// G169: a `static mut` (a use needs `unsafe`; its data is `.data`)
    pub mutable: bool,
    pub data: Option<DataId>,
    /// G242: the fn computing its value at run time, when that needs a
    /// call (`const_init`).
    pub init: Option<FnId>,
}

/// Interned primitive types, for quick comparisons.
#[derive(Clone, Copy, Debug)]
pub struct Prims {
    pub bool_: TyId,
    pub char_: TyId,
    pub str_: TyId,
    pub unit: TyId,
    pub never: TyId,
    pub i8_: TyId,
    pub i16_: TyId,
    pub i32_: TyId,
    pub i64_: TyId,
    pub isize_: TyId,
    pub u8_: TyId,
    pub u16_: TyId,
    pub u32_: TyId,
    pub u64_: TyId,
    pub usize_: TyId,
    pub f32_: TyId,
    pub f64_: TyId,
    /// `&'static str`
    pub str_ref: TyId,
    /// `*const u8`, `*mut u8`: runtime struct pointers.
    pub ptr_c: TyId,
    pub ptr_m: TyId,
    /// `&[u8]`
    pub bytes_ref: TyId,
}

pub struct Sema {
    pub tcx: Tcx,
    pub sy: Interner,
    pub opts: Options,
    /// Source bytes per file.
    pub srcs: Vec<Vec<u8>>,
    pub diags: Vec<Diag>,
    pub scopes: Scopes,
    pub mods: Vec<ModInfo>,
    /// Parallel to `tcx.fns`.
    pub fninfo: Infos,
    /// Parallel to `tcx.adts`.
    pub adtinfo: Vec<AdtInfo>,
    pub consts: Vec<ConstInfo>,
    pub methods: Vec<Method>,
    /// Functions whose bodies pass 2 has still to check, in order.
    pub queue: Vec<FnId>,
    /// How much of `queue` is checked.
    pub queue_done: usize,
    /// std-lite's fns with bodies that nothing has needed yet (checked
    /// only once something calls, instantiates or takes the address of one).
    pub lazy: FnSet,
    /// std-lite's files, as parsed: (items, file), in `STD_FILES` order.
    pub std_src: Vec<(&'static str, crate::syntax::ast::List<crate::syntax::ast::ItemId>, FileId)>,
    pub prelude: ScopeId,
    pub p: Prims,
    pub rt: rt::Rt,
    /// String literal data by the interned symbol of its bytes.
    strs: crate::util::IdMap,
    /// Symbols taken, by the interned symbol of the name.
    syms_used: crate::util::IdMap,
    pub str_eq: Option<FnId>,
    /// `std::clone::Clone`.
    pub clone_trait: Option<u32>,
    pub default_trait: Option<u32>,
    pub from_trait: Option<u32>,
    pub into_trait: Option<u32>,
    /// Evaluating the consts no one used yet: 1, and 2 once one of them
    /// reached a form rsc doesn't support (reported only on a use).
    pub const_defer: u8,
    /// G181: a selection went deeper than select_depth's limit (E0275 at
    /// the body, never a silent "not implemented"); G199: and whether that
    /// E0275 was reported (it stands for the E0277s and failed calls after)
    pub sel_overflow: bool,
    pub overflow_said: bool,
    /// The literal const evaluation is at is under a unary `-`.
    pub const_neg: bool,
    /// `#![allow(overflowing_literals)]`
    pub allow_lit_overflow: bool,
    /// `std::cmp::PartialEq` and `Eq`.
    pub peq_trait: Option<u32>,
    pub eq_trait: Option<u32>,
    /// Associated types by name: (scope, type, name, value), found along
    /// a scope's parents (`T::Target` in a body of a fn with `T: Deref`,
    /// `Self::Target` in a trait or an impl).
    pub assoc_env: Vec<(ScopeId, TyId, Sym, TyId)>,
    /// G189: while a fn's own bounds are named, its trait's or impl's
    /// (`Self: Base`'s Item, for a method's `where Self: Sub`)
    pub fn_outer: Vec<traits::Bound>,
    /// Fns with parameters their bounds' associated types added (after
    /// the written ones; not in a turbofish): (fn, how many).
    pub hidden: Vec<(FnId, u32)>,
    /// `std::ops::{Deref, DerefMut, Index, IndexMut}`; the operators' are
    /// `op_trait`'s.
    pub ops_traits: [Option<u32>; 4],
    /// `std::ops::Add`, the first of the operator traits std declares one
    /// after another (`op_trait`)
    pub arith_base: Option<u32>,
    /// `std::ops::FnOnce`; FnMut and Fn are the next two (`fn_kind`).
    pub fn_traits: Option<u32>,
    /// The `dyn` types whose E0038 check waits for the trait's method
    /// signatures (None once they're known): (trait, file, span)
    pub dyn_checks: Option<Vec<(u32, FileId, Sp)>>,
    /// The vtables made: (type, dyn type, its data)
    pub vtables: Vec<(TyId, TyId, crate::ty::DataId)>,
    /// The `call*` of the Fn traits (`rs.call.K.N`), by (kind, arity).
    pub fn_calls: Vec<(u8, u8, FnId)>,
    /// Contract 3.2.1: Iterator, `Iterator::next`, IntoIterator,
    /// `IntoIterator::into_iter` (FnIds) and Range (an AdtId).
    pub iter_lang: [Option<u32>; 5],
    /// Contract 3.3: std::hash's Hash and `Hash::hash` (a FnId).
    pub hash_lang: [Option<u32>; 2],
    /// Contract 3.5.3: std::io's Write (a trait) and FmtAdapter (an ADT),
    /// and std::rt::sink_write (a fn).
    pub io_lang: [Option<u32>; 3],
    /// The crate's (and std's) `type` aliases (G21): each item, its scope,
    /// its type once resolved (over `Param(0..)`, its own parameters);
    /// until then its Def is `TyAlias(Param(ALIAS + k))`.
    pub aliases: Vec<(crate::syntax::ast::ItemId, ScopeId, Option<TyId>)>,
    /// A struct's or enum's parameter bounds (G22), over its parameters
    /// (an associated type a hole): obligations where one is built.
    pub adt_bounds: Vec<(AdtId, Vec<traits::Bound>)>,
    /// Collecting structs' and enums' fields: `T::Item` is unsupported.
    pub in_adt: bool,
    /// Collecting an impl's parameters: `const N: usize` is one (plan 3.9).
    pub const_ok: bool,
    /// The `impl Trait` parameter types of the fn header being collected.
    pub impl_params: Vec<(crate::syntax::ast::TyId, TyId)>,
    /// The body's obligations on closures not analyzed yet (typeck's
    /// check_obligations), checked once its IR is built.
    pub closure_obligs: Vec<(FileId, Sp, TyId, u32, Vec<TyId>)>,
    /// G35: each fn returning `impl Tr`, its bounds (on `Param(OPAQUE +
    /// k)`), its body's state (0 not checked, 1 checking, 2 done) and the
    /// lifetimes its hidden type may capture, a mask by number (2021's
    /// rule: those its bounds name; None: all, 2024's).
    pub opaques: Vec<(FnId, Vec<traits::Bound>, u8, Option<u64>)>,
    /// The fn whose body is being checked: its parameters' names in
    /// diagnostics (G59).
    pub cur_fn: Option<FnId>,
    /// G77: each fn parameter that is a pattern: (fn, its index among the
    /// params (`self` counted), the pattern's span).
    pub param_pats: Vec<(FnId, u32, Sp)>,
    /// `std::cmp::PartialOrd`, `Ord` and `Ordering`.
    pub pord_trait: Option<u32>,
    pub ord_trait: Option<u32>,
    pub ordering: Option<AdtId>,
    /// `std::prelude`'s scope, once std-lite's items are defined.
    pub std_prelude: Option<ScopeId>,
    /// The synthetic `Formatter` struct (rsrt.h's rs_formatter): `{out, spec}`.
    pub formatter: Option<AdtId>,
    /// std-lite's Box, Vec and String: their compiler-known Deref (to `T`,
    /// `[T]` and `str`) until step 5's Deref trait.
    pub lang_box: Option<AdtId>,
    pub lang_vec: Option<AdtId>,
    pub lang_string: Option<AdtId>,
    /// The virtual `std` (also `core`) module and its `fmt`; `fmt::Error`
    /// and `fmt::Result`.
    pub std_mods: Vec<ModId>,
    /// Each `mod NAME;` item with its file's items and file.
    /// The `#[track_caller]` fns (free fns and inherent methods): their
    /// last parameter, hidden from the source, is the caller's location.
    pub track_caller: FnSet,
    /// std's HashSet, HashMap, VecDeque, BTreeSet, BinaryHeap and
    /// BTreeMap (from_array_elem's), once looked up.
    pub coll_adts: Option<[u32; 6]>,
    /// `unsafe fn`s: their bodies are unsafe contexts (E0133).
    pub unsafe_fns: FnSet,
    pub mod_files: Vec<(crate::syntax::ast::ItemId, crate::syntax::ast::List<crate::syntax::ast::ItemId>, FileId)>,
    pub fmt_error: Option<AdtId>,
    pub fmt_result: TyId,
    /// The synthetic `rs_spec` struct, for specs filled in at run time.
    pub spec_adt: Option<AdtId>,
    /// Primitive associated consts made so far (`i32::MAX`).
    prim_consts: Vec<(TyId, Sym, ConstId)>,
    /// Errors so far: bodies with errors build no IR.
    pub errors: u32,
    /// The IR, one body per local function, in no particular order.
    /// Built and validated, not yet handed to the sink (one at a time).
    pub bodies: Vec<Body>,
    /// Whether the sink has been told about the first error.
    pub told_failed: bool,
    /// The IR builder's buffers, reused from body to body.
    pub ir_scratch: crate::ir::build::Scratch,
    /// The type checker's tables and inference variables, likewise.
    pub tables_scratch: typeck::Tables,
    pub infer_scratch: infer::Infer,
    /// Per symbol, the newest local of that name in scope in the body being
    /// checked (its VarId + 1; 0 or absent: none). All 0 between bodies.
    pub local_head: crate::util::IdMap,
    /// Synthesized functions, built up to `synth_done`.
    pub synth: Vec<FnId>,
    pub synth_done: usize,
    /// Instances made, by (generic fn, type arguments).
    /// (sorted by (generic, arguments): binary search, no BTreeMap)
    pub instances: Vec<(FnId, Vec<TyId>, FnId)>,
    /// The IR of each generic fn, borrow-checked, kept (encoded) to
    /// instantiate.
    pub generic_store: crate::meta::BodyStore,
    /// std, imported from `std.rmeta` (its generic bodies on demand), if
    /// not collected from embedded source.
    pub std_lib: Option<crate::meta::StdLib>,
    /// Instances whose bodies are still to be built, with their depth.
    pub inst_queue: Vec<(FnId, u32)>,
    /// The depth of the instance being built (0: none).
    pub inst_depth: u32,
    pub inst_overflow: bool,
    /// An instance's constant call (mono's `const_call`) waits on a std
    /// body not checked yet: the instance is built once it is.
    pub inst_wait: bool,
    /// Instance bodies built.
    pub instances_built: u32,
    pub traits: Vec<traits::TraitInfo>,
    pub impls: Impls,
    /// Trait method declarations: (trait, item).
    pub trait_decls: DeclMap,
    /// std's `Display`, `Debug` and `Drop`; `mem::drop`.
    pub display_trait: u32,
    pub debug_trait: u32,
    pub drop_trait: u32,
    pub mem_drop: Option<FnId>,
    /// std's `boxed::box_free<T>`: the callee of `Body.box_frees`.
    pub box_free: Option<FnId>,
    /// The generic stand-ins for `display_fn(T)` / `debug_fn(T)` in generic
    /// bodies (`Callee::Generic(marker, [T])`), resolved at instantiation.
    pub fmt_markers: Option<(FnId, FnId)>,
}

/// String building without core::fmt.
pub fn cat(parts: &[&str]) -> String {
    let mut s = String::new();
    for p in parts {
        s.push_str(p);
    }
    s
}

pub fn num(v: u64) -> String {
    let mut b = [0u8; 20];
    let mut i = b.len();
    let mut v = v;
    loop {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    String::from(core::str::from_utf8(&b[i..]).unwrap_or("0"))
}

impl Sema {
    pub fn new(opts: Options, sy: Interner) -> Sema {
        let mut s = Sema {
            tcx: Tcx::new(),
            sy,
            opts,
            srcs: Vec::new(),
            diags: Vec::new(),
            scopes: Scopes::default(),
            mods: Vec::new(),
            fninfo: Infos::default(),
            adtinfo: Vec::new(),
            consts: Vec::new(),
            methods: Vec::new(),
            queue: Vec::new(),
            queue_done: 0,
            lazy: FnSet::default(),
            std_src: Vec::new(),
            prelude: ScopeId(0),
            p: Prims {
                bool_: TyId(0), char_: TyId(0), str_: TyId(0), unit: TyId(0), never: TyId(0), i8_: TyId(0),
                i16_: TyId(0), i32_: TyId(0), i64_: TyId(0), isize_: TyId(0), u8_: TyId(0), u16_: TyId(0),
                u32_: TyId(0), u64_: TyId(0), usize_: TyId(0), f32_: TyId(0), f64_: TyId(0), str_ref: TyId(0),
                ptr_c: TyId(0), ptr_m: TyId(0), bytes_ref: TyId(0),
            },
            rt: rt::Rt::default(),
            strs: Default::default(),
            syms_used: Default::default(),
            str_eq: None,
            clone_trait: None,
            default_trait: None,
            from_trait: None,
            into_trait: None,
            const_defer: 0,
            sel_overflow: false,
            overflow_said: false,
            const_neg: false,
            allow_lit_overflow: false,
            peq_trait: None,
            eq_trait: None,
            assoc_env: Vec::new(),
            fn_outer: Vec::new(),
            ops_traits: [None; 4],
            arith_base: None,
            fn_traits: None,
            dyn_checks: Some(Vec::new()),
            vtables: Vec::new(),
            fn_calls: Vec::new(),
            closure_obligs: Vec::new(),
            opaques: Vec::new(),
            cur_fn: None,
            param_pats: Vec::new(),
            impl_params: Vec::new(),
            aliases: Vec::new(),
            adt_bounds: Vec::new(),
            in_adt: false,
            const_ok: false,
            iter_lang: [None; 5],
            hash_lang: [None; 2],
            io_lang: [None; 3],
            hidden: Vec::new(),
            pord_trait: None,
            ord_trait: None,
            ordering: None,
            std_prelude: None,
            formatter: None,
            lang_box: None,
            lang_vec: None,
            lang_string: None,
            std_mods: Vec::new(),
            mod_files: Vec::new(),
            track_caller: FnSet::default(),
            unsafe_fns: FnSet::default(),
            coll_adts: None,
            fmt_error: None,
            fmt_result: TyId(0),
            spec_adt: None,
            prim_consts: Vec::new(),
            errors: 0,
            bodies: Vec::new(),
            told_failed: false,
            ir_scratch: Default::default(),
            tables_scratch: Default::default(),
            infer_scratch: Default::default(),
            local_head: Default::default(),
            synth: Vec::new(),
            synth_done: 0,
            instances: Default::default(),
            generic_store: crate::meta::BodyStore::new(),
            std_lib: None,
            inst_queue: Vec::new(),
            inst_depth: 0,
            inst_overflow: false,
            inst_wait: false,
            instances_built: 0,
            traits: Vec::new(),
            impls: Impls::default(),
            trait_decls: Default::default(),
            display_trait: 0,
            debug_trait: 0,
            drop_trait: 0,
            mem_drop: None,
            box_free: None,
            fmt_markers: None,
        };
        s.init_prims();
        s
    }

    fn init_prims(&mut self) {
        let t = &mut self.tcx;
        let z = TyId(0);
        let mut p = Prims {
            bool_: z, char_: z, str_: z, unit: z, never: z, i8_: z, i16_: z, i32_: z, i64_: z, isize_: z,
            u8_: z, u16_: z, u32_: z, u64_: z, usize_: z, f32_: z, f64_: z, str_ref: z, ptr_c: z, ptr_m: z, bytes_ref: z,
        };
        p.bool_ = t.intern(TyKind::Bool);
        p.char_ = t.intern(TyKind::Char);
        p.str_ = t.intern(TyKind::Str);
        p.unit = t.unit();
        p.never = t.intern(TyKind::Never);
        p.i8_ = t.intern(TyKind::Int(IntTy::I8));
        p.i16_ = t.intern(TyKind::Int(IntTy::I16));
        p.i32_ = t.intern(TyKind::Int(IntTy::I32));
        p.i64_ = t.intern(TyKind::Int(IntTy::I64));
        p.isize_ = t.intern(TyKind::Int(IntTy::Isize));
        p.u8_ = t.intern(TyKind::Int(IntTy::U8));
        p.u16_ = t.intern(TyKind::Int(IntTy::U16));
        p.u32_ = t.intern(TyKind::Int(IntTy::U32));
        p.u64_ = t.intern(TyKind::Int(IntTy::U64));
        p.usize_ = t.intern(TyKind::Int(IntTy::Usize));
        p.f32_ = t.intern(TyKind::Float(FloatTy::F32));
        p.f64_ = t.intern(TyKind::Float(FloatTy::F64));
        p.str_ref = t.intern(TyKind::Ref(Mutbl::Not, p.str_));
        p.ptr_c = t.intern(TyKind::RawPtr(Mutbl::Not, p.u8_));
        p.ptr_m = t.intern(TyKind::RawPtr(Mutbl::Mut, p.u8_));
        let sl = t.intern(TyKind::Slice(p.u8_));
        p.bytes_ref = t.intern(TyKind::Ref(Mutbl::Not, sl));
        self.p = p;
    }

    // ------------------------------------------------------------ diagnostics

    /// std::ops trait `which`: Deref, DerefMut, Index, IndexMut (0-3), the
    /// operators Add, Sub, Mul, Div, Rem (4-8, `AB::Add as usize + 4`), Neg,
    /// Not (9, 10) and AddAssign .. RemAssign (11-15).
    /// The std::ops operator trait `tr`'s index from Add: Add..Rem 0-4, Neg
    /// 5, Not 6, AddAssign..RemAssign 7-11, BitXor BitAnd BitOr Shl Shr
    /// 12-16, their Assigns 17-21 (op_trait's `which` - 4).
    pub fn op_k(&self, tr: u32) -> Option<u32> {
        let k = tr.wrapping_sub(self.arith_base?);
        (k < 22).then_some(k)
    }

    /// The closure kind trait `tr` is (Fn, FnMut or FnOnce), if one.
    pub fn fn_kind(&self, tr: u32) -> Option<crate::ty::ClosureKind> {
        use crate::ty::ClosureKind::*;
        match tr.wrapping_sub(self.fn_traits?) {
            0 => Some(FnOnce),
            1 => Some(FnMut),
            2 => Some(Fn),
            _ => None,
        }
    }

    /// Whether `t` mentions a closure whose capture analysis is still to
    /// come (its Copy, its kind unknown).
    pub fn mentions_pending(&self, t: TyId) -> bool {
        match self.tcx.kind(t) {
            TyKind::Closure(c, xs) => self.tcx.closures[c.0 as usize].pending || xs.iter().any(|&x| self.mentions_pending(x)),
            TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => self.mentions_pending(*x),
            TyKind::Tuple(xs) | TyKind::Adt(_, xs) | TyKind::FnDef(_, xs) => xs.iter().any(|&x| self.mentions_pending(x)),
            _ => false,
        }
    }

    /// The trait of closure kind `k`.
    pub fn fn_trait(&self, k: crate::ty::ClosureKind) -> u32 {
        self.fn_traits.unwrap_or(0) + 2 - k as u32
    }

    pub fn op_trait(&self, which: usize) -> Option<u32> {
        match self.ops_traits.get(which) {
            Some(&t) => t,
            None => self.arith_base.map(|b| b + which as u32 - 4),
        }
    }

    pub fn error(&mut self, file: FileId, sp: Sp, code: Option<&'static str>, msg: String) {
        self.errors += 1;
        self.diags.push(Diag { level: Level::Error, code, msg, span: sp.with_file(file) });
    }

    /// A generic store failure (a bug): an error at the fn.
    pub fn store_error(&mut self, f: FnId, er: crate::meta::Error) {
        let fd = self.tcx.func(f);
        let (file, sp) = (fd.file, fd.span);
        let m = cat(&["internal error: the generic store of `", &fd.symbol.clone(), "`: ", er.msg()]);
        self.error(file, sp, None, m);
    }

    /// G199: after a selection past select_depth's limit, E0275 (once) in
    /// place of the error it causes: true if so.
    pub fn overflow_err(&mut self, file: FileId, sp: Sp) -> bool {
        if self.sel_overflow && !core::mem::replace(&mut self.overflow_said, true) {
            self.error(file, sp, Some("E0275"), String::from("overflow evaluating a trait requirement: rsc's limit is 64 nested levels"));
        }
        self.sel_overflow
    }

    pub fn unsupported(&mut self, file: FileId, sp: Sp, what: &str) {
        if self.const_defer != 0 {
            self.const_defer = 2;
            return;
        }
        self.error(file, sp, None, cat(&[what, " is not supported in rsc"]));
    }

    pub fn name(&self, s: Sym) -> &str {
        self.sy.str(s)
    }

    // ------------------------------------------------------------ scopes

    pub fn new_scope(&mut self, parent: Option<ScopeId>, module: ModId) -> ScopeId {
        self.scopes.push(parent, module)
    }

    /// Defines `name` in `scope`; E0428 if the namespace has it already.
    pub fn define(&mut self, scope: ScopeId, name: Sym, ns: Ns, def: Def, file: FileId, sp: Sp) {
        if self.scopes.names(scope).iter().any(|&(n, s, _)| n == name && s == ns) {
            let m = cat(&["the name `", self.sy.str(name), "` is defined multiple times"]);
            self.error(file, sp, Some("E0428"), m);
            return;
        }
        self.scopes.names_mut(scope).push((name, ns, def));
    }

    pub fn lookup_in(&self, scope: ScopeId, name: Sym, ns: Ns) -> Option<Def> {
        self.scopes.names(scope).iter().rev().find(|&&(n, s, _)| n == name && s == ns).map(|&(_, _, d)| d)
    }

    /// Looks `name` up through the scope chain, then the prelude.
    pub fn lookup(&self, scope: ScopeId, name: Sym, ns: Ns) -> Option<Def> {
        let mut s = Some(scope);
        while let Some(id) = s {
            if let Some(d) = self.lookup_in(id, name, ns) {
                return Some(d);
            }
            s = self.scopes.parent(id);
        }
        self.lookup_in(self.prelude, name, ns).or_else(|| {
            // std's prelude before it is copied into the crate's: std-lite's
            // own signatures (finished first) see it too, as rustc's
            // implicit prelude in core
            let sc = self.std_prelude?;
            self.lookup_in(sc, name, ns)
        })
    }

    pub fn module_of(&self, scope: ScopeId) -> ModId {
        self.scopes.module(scope)
    }

    /// The scope a path's module prefix names, from `sc`: `crate::`,
    /// `self::`, `super::`, `m::n::` (G31's walk; an empty prefix is `sc`).
    pub fn mod_scope(&self, mut sc: ScopeId, segs: &[crate::syntax::ast::PathSeg]) -> Option<ScopeId> {
        for (i, seg) in segs.iter().enumerate() {
            let m = match seg.name {
                crate::syntax::intern::sym::CRATE if i == 0 => ModId(0),
                crate::syntax::intern::sym::SELF_LOWER if i == 0 => self.module_of(sc),
                crate::syntax::intern::sym::SUPER => self.mods[self.module_of(sc).0 as usize].parent?,
                x => match if i == 0 { self.lookup(sc, x, Ns::Type) } else { self.lookup_in(sc, x, Ns::Type) }? {
                    Def::Mod(m) => m,
                    _ => return None,
                },
            };
            sc = self.mods[m.0 as usize].scope;
        }
        Some(sc)
    }

    /// G177: the trait a qualified path's `as` part names, `segs`: `Tr`,
    /// `fmt::Display`, `std::str::FromStr`.
    pub fn trait_at(&self, sc: ScopeId, segs: &[crate::syntax::ast::PathSeg]) -> Option<u32> {
        let (last, pre) = segs.split_last()?;
        let sc2 = self.mod_scope(sc, pre)?;
        match if pre.is_empty() { self.lookup(sc2, last.name, Ns::Type) } else { self.lookup_in(sc2, last.name, Ns::Type) }? {
            Def::Trait(t) => Some(t),
            _ => None,
        }
    }

    /// Whether `f` (or the generic fn it is an instance of) is
    /// `#[track_caller]`: it takes its caller's location, last.
    pub fn is_track_caller(&self, f: FnId) -> bool {
        if self.track_caller.is_empty() {
            return false;
        }
        let base = match &self.tcx.func(f).instance_of {
            Some((g, _)) => *g,
            None => f,
        };
        self.track_caller.contains(&base)
    }

    /// `f`'s parameter types as the source has them (without a
    /// `#[track_caller]` fn's location).
    /// The source signature of `f` (its params and result) under `args`.
    pub fn sig_of(&mut self, f: FnId, args: &[TyId]) -> (Vec<TyId>, TyId) {
        let (ps, mut r) = (self.src_params(f).to_vec(), self.tcx.func(f).ret);
        if let TyKind::Param(k @ traits::OPAQUE..traits::ALIAS) = *self.tcx.kind(r) {
            r = self.reveal(f, (k - traits::OPAQUE) as usize);
        }
        if args.is_empty() {
            return (ps, r);
        }
        let ps = ps.iter().map(|&p| self.tcx.subst(p, args)).collect();
        (ps, self.tcx.subst(r, args))
    }

    /// G35: `f`'s hidden type (it returns `impl Tr`): its body checked
    /// now if it isn't yet, for a caller.
    #[inline(never)]
    fn reveal(&mut self, f: FnId, k: usize) -> TyId {
        match self.opaques[k].2 {
            0 => {
                let saved = (core::mem::take(&mut self.closure_obligs), core::mem::take(&mut self.local_head));
                self.check_fn(f, &mut crate::syntax::ast::Ast::new());
                (self.closure_obligs, self.local_head) = saved;
            }
            1 => {
                let fi = &self.fninfo[f.0 as usize];
                let (file, sp) = (fi.file, fi.body.unwrap_or_default());
                self.unsupported(file, sp, "a recursive fn returning `impl Trait`");
                self.opaques[k].2 = 3;
            }
            _ => {}
        }
        let r = self.tcx.func(f).ret;
        if matches!(self.tcx.kind(r), TyKind::Param(traits::OPAQUE..)) { self.p.unit } else { r }
    }

    /// G35: `-> impl Tr`'s type is `h`.
    pub fn set_hidden(&mut self, f: FnId, k: usize, h: TyId) {
        self.opaques[k].2 = 2;
        self.tcx.fns[f.0 as usize].ret = h;
    }

    /// G35: the hidden type's region slots (its closures' captures known
    /// once its body's IR is built): a lifetime of its own that every
    /// captured one outlives (2024: all of them; 2021: those its bounds
    /// name, `opaques`).
    pub fn hidden_regions(&mut self, f: FnId) {
        let n = self.slot_count(self.tcx.func(f).ret) as usize;
        let caps = self.opaques.iter().find(|o| o.0 == f).and_then(|o| o.3);
        if let Some(r) = self.tcx.fns[f.0 as usize].regions.as_mut().filter(|_| n > 0) {
            r.count += 1;
            let c = r.count;
            r.bounds.extend((1..c).filter(|&i| caps.is_none_or(|m| m >> (i & 63) & 1 != 0)).map(|i| (i, c)));
            r.refs.extend(core::iter::repeat_n(c, n));
        }
    }

    pub fn src_params(&self, f: FnId) -> &[TyId] {
        let ps = &self.tcx.func(f).params;
        if self.is_track_caller(f) {
            &ps[..ps.len() - 1]
        } else {
            ps
        }
    }

    /// The source file of the items in `scope`.
    pub fn scope_file(&self, scope: ScopeId) -> FileId {
        self.mods[self.module_of(scope).0 as usize].file
    }

    /// Loads and parses the file of each `mod NAME;` in `items` (and in
    /// their inline modules and files, recursively), into `ast`. `path`
    /// is the file the items are in; `own_dir`: its modules' files are
    /// in a directory named after it (`a.rs`'s `mod b;` is `a/b.rs`; the
    /// crate root's and `mod.rs`'s are beside them). E0583 if missing.
    pub fn load_mod_files(&mut self, ast: &mut crate::syntax::ast::Ast, items: &[crate::syntax::ast::ItemId], path: &str, file: FileId, own_dir: bool, sink: &mut dyn BodySink) {
        let dir = match path.rfind('/') {
            Some(i) => &path[..i + 1],
            None => "",
        };
        let base = if own_dir { cat(&[dir, path[dir.len()..].strip_suffix(".rs").unwrap_or(&path[dir.len()..]), "/"]) } else { String::from(dir) };
        self.load_mods_in(ast, items, &base, file, sink);
    }

    fn load_mods_in(&mut self, ast: &mut crate::syntax::ast::Ast, items: &[crate::syntax::ast::ItemId], base: &str, file: FileId, sink: &mut dyn BodySink) {
        use crate::syntax::ast::ItemKind;
        for &it in items {
            let item = ast[it];
            let Some(name) = item.name else { continue };
            let n = String::from(self.sy.str(name));
            match item.kind {
                ItemKind::Mod(Some(list)) => {
                    let sub: Vec<_> = ast.list(list).to_vec();
                    let b = cat(&[base, &n, "/"]);
                    self.load_mods_in(ast, &sub, &b, file, sink);
                }
                ItemKind::Mod(None) => {
                    let flat = cat(&[base, &n, ".rs"]);
                    let nested = cat(&[base, &n, "/mod.rs"]);
                    let (p, src, own) = match sink.load_file(&flat) {
                        Some(s) => (flat, s, true),
                        None => match sink.load_file(&nested) {
                            Some(s) => (nested, s, false),
                            None => {
                                let m = cat(&["file not found for module `", &n, "`"]);
                                self.error(file, item.sp, Some("E0583"), m);
                                continue;
                            }
                        },
                    };
                    let f = FileId(self.srcs.len() as u32);
                    let (pf, src) = crate::syntax::parse_items(src, f, self.opts.edition, ast, &mut self.sy, &mut self.diags);
                    self.tcx.files.push(crate::ty::SourceFile::new(p.clone(), &src));
                    self.srcs.push(src);
                    self.mod_files.push((it, pf.items, f));
                    let sub: Vec<_> = ast.list(pf.items).to_vec();
                    self.load_mod_files(ast, &sub, &p, f, own, sink);
                }
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------ tables

    pub fn ty(&mut self, k: TyKind) -> TyId {
        self.tcx.intern(k)
    }

    pub fn kind(&self, t: TyId) -> &TyKind {
        self.tcx.kind(t)
    }

    pub fn int_of(&self, it: IntTy) -> TyId {
        match it {
            IntTy::I8 => self.p.i8_,
            IntTy::I16 => self.p.i16_,
            IntTy::I32 => self.p.i32_,
            IntTy::I64 => self.p.i64_,
            IntTy::Isize => self.p.isize_,
            IntTy::U8 => self.p.u8_,
            IntTy::U16 => self.p.u16_,
            IntTy::U32 => self.p.u32_,
            IntTy::U64 => self.p.u64_,
            IntTy::Usize => self.p.usize_,
        }
    }

    /// A string literal's data, shared between identical literals.
    pub fn str_data(&mut self, bytes: &[u8]) -> DataId {
        let s = self.sy.intern(bytes).index() as u32;
        if let Some(d) = self.strs.get(s) {
            return DataId(d);
        }
        let d = self.tcx.add_data(DataDef::Bytes(bytes.to_vec()));
        self.strs.insert(s, d.0);
        d
    }

    /// `base`, or `base.N` if `base` is taken.
    pub fn unique_symbol(&mut self, base: &str) -> String {
        let mut name = String::from(base);
        let mut n = 2u64;
        loop {
            let s = self.sy.intern(name.as_bytes()).index() as u32;
            // (a library's symbols are taken too)
            if self.syms_used.get(s).is_none() && self.tcx.fns.lib_find(&name).is_none() {
                self.syms_used.insert(s, 1);
                return name;
            }
            name = cat(&[base, ".", &num(n)]);
            n += 1;
        }
    }

    /// The built-in const `T::NAME` for a primitive type (`i32::MAX`).
    pub fn prim_const(&mut self, t: TyId, name: Sym) -> Option<ConstId> {
        if let Some(&(_, _, c)) = self.prim_consts.iter().find(|&&(a, b, _)| a == t && b == name) {
            return Some(c);
        }
        let n = self.sy.str(name);
        let (ty, v) = match *self.tcx.kind(t) {
            TyKind::Int(it) => {
                let bits = it.size() * 8;
                let (min, max): (i128, i128) = if it.signed() {
                    (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                } else {
                    (0, (1i128 << bits) - 1)
                };
                match n {
                    "MAX" => (t, CVal::Int(max)),
                    "MIN" => (t, CVal::Int(min)),
                    "BITS" => (self.p.u32_, CVal::Int(bits as i128)),
                    _ => return None,
                }
            }
            TyKind::Float(ft) => {
                let v = match (ft, n) {
                    (FloatTy::F32, "MAX") => f32::MAX as f64,
                    (FloatTy::F32, "MIN") => f32::MIN as f64,
                    (FloatTy::F32, "EPSILON") => f32::EPSILON as f64,
                    (FloatTy::F32, "MIN_POSITIVE") => f32::MIN_POSITIVE as f64,
                    (FloatTy::F64, "MAX") => f64::MAX,
                    (FloatTy::F64, "MIN") => f64::MIN,
                    (FloatTy::F64, "EPSILON") => f64::EPSILON,
                    (FloatTy::F64, "MIN_POSITIVE") => f64::MIN_POSITIVE,
                    (_, "INFINITY") => f64::INFINITY,
                    (_, "NEG_INFINITY") => f64::NEG_INFINITY,
                    (_, "NAN") => f64::NAN,
                    _ => return None,
                };
                (t, CVal::Float(v))
            }
            TyKind::Char => match n {
                "MAX" => (t, CVal::Char(0x10ffff)),
                _ => return None,
            },
            _ => return None,
        };
        self.consts.push(ConstInfo {
            name,
            ty,
            body: None,
            file: FileId(0),
            scope: self.prelude,
            self_ty: None,
            val: CState::Done(v),
            sp: Sp::default(),
            is_static: false,
            mutable: false,
            data: None,
            init: None,
        });
        let c = ConstId(self.consts.len() as u32 - 1);
        self.prim_consts.push((t, name, c));
        Some(c)
    }

    /// The name of a type as rustc prints it in diagnostics.
    pub fn ty_str(&self, t: TyId) -> String {
        let mut s = String::new();
        self.ty_str_into(t, &mut s);
        s
    }

    pub fn ty_str_into(&self, t: TyId, out: &mut String) {
        if infer::is_var(t) {
            out.push('_');
            return;
        }
        match self.tcx.kind(t) {
            TyKind::Bool => out.push_str("bool"),
            TyKind::Char => out.push_str("char"),
            TyKind::Int(i) => out.push_str(int_name(*i)),
            TyKind::Float(FloatTy::F32) => out.push_str("f32"),
            TyKind::Float(FloatTy::F64) => out.push_str("f64"),
            TyKind::Str => out.push_str("str"),
            TyKind::Never => out.push('!'),
            TyKind::Closure(..) => out.push_str("{closure}"),
            // (without its arguments: board text)
            TyKind::Dyn(tr, _) => {
                out.push_str("dyn ");
                out.push_str(self.trait_name(*tr));
            }
            TyKind::Tuple(ts) => {
                out.push('(');
                for (i, &x) in ts.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    self.ty_str_into(x, out);
                }
                if ts.len() == 1 {
                    out.push(',');
                }
                out.push(')');
            }
            TyKind::Ref(m, x) => {
                out.push_str(if *m == Mutbl::Mut { "&mut " } else { "&" });
                self.ty_str_into(*x, out);
            }
            TyKind::RawPtr(m, x) => {
                out.push_str(if *m == Mutbl::Mut { "*mut " } else { "*const " });
                self.ty_str_into(*x, out);
            }
            TyKind::Array(x, n) => {
                out.push('[');
                self.ty_str_into(*x, out);
                out.push_str("; ");
                // (a const parameter's: plan 3.9)
                // (G209: a length variable's, `_`)
                out.push_str(if *n >= crate::ty::LENP { "N" } else if *n >= crate::ty::LENV { "_" } else { "" });
                if *n < crate::ty::LENV {
                    out.push_str(&num(*n as u64));
                }
                out.push(']');
            }
            TyKind::Slice(x) => {
                out.push('[');
                self.ty_str_into(*x, out);
                out.push(']');
            }
            TyKind::Adt(a, args) => {
                out.push_str(self.sy.str(self.tcx.adt(*a).name));
                // (as written: not the hidden parameters, G6)
                let args = &args[..args.len().min(self.adtinfo.get(a.0 as usize).map_or(args.len(), |i| i.params as usize))];
                if !args.is_empty() {
                    out.push('<');
                    for (i, &x) in args.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        self.ty_str_into(x, out);
                    }
                    out.push('>');
                }
            }
            TyKind::FnDef(f, _) => {
                out.push_str("fn item {");
                out.push_str(self.sy.str(self.tcx.func(*f).name));
                out.push('}');
            }
            TyKind::FnPtr(ps, r) => {
                out.push_str("fn(");
                for (i, &x) in ps.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    self.ty_str_into(x, out);
                }
                out.push(')');
                if *r != self.p.unit {
                    out.push_str(" -> ");
                    self.ty_str_into(*r, out);
                }
            }
            TyKind::Param(n) => {
                // its name in the checked fn's scopes (G59), or a bound's
                // associated type there (`T::Item`), else a stand-in
                let mut sc = self.cur_fn.map(|f| self.fninfo[f.0 as usize].scope);
                while let Some(s) = sc {
                    if let Some(&(name, ..)) = self.scopes.names(s).iter().find(|x| matches!(x.2, Def::Prim(p) if p == t)) {
                        return out.push_str(self.sy.str(name));
                    }
                    if let Some(&(_, owner, name, _)) = self.assoc_env.iter().find(|x| x.0 == s && x.3 == t && x.1 != t) {
                        self.ty_str_into(owner, out);
                        out.push_str("::");
                        return out.push_str(self.sy.str(name));
                    }
                    sc = self.scopes.parent(s);
                }
                out.push_str(["T", "E", "U", "V"][(*n as usize).min(3)]);
            }
        }
    }
}

pub fn int_name(i: IntTy) -> &'static str {
    match i {
        IntTy::I8 => "i8",
        IntTy::I16 => "i16",
        IntTy::I32 => "i32",
        IntTy::I64 => "i64",
        IntTy::Isize => "isize",
        IntTy::U8 => "u8",
        IntTy::U16 => "u16",
        IntTy::U32 => "u32",
        IntTy::U64 => "u64",
        IntTy::Usize => "usize",
    }
}

/// Analyzes one file: pass 1, then every body, each handed to `sink`.
/// `diags` gets every diagnostic (parse errors included), sorted. None if
/// there were errors.
pub fn analyze(name: &str, src: Vec<u8>, opts: Options, diags: &mut Vec<Diag>, sink: &mut dyn BodySink) -> Option<Crate> {
    analyze_with_std(name, src, opts, None, diags, sink)
}

/// As `analyze`, with std imported from `std.rmeta` (`std`) instead of
/// collected from the embedded source.
pub fn analyze_with_std(name: &str, src: Vec<u8>, opts: Options, std: Option<crate::meta::StdLib>, diags: &mut Vec<Diag>, sink: &mut dyn BodySink) -> Option<Crate> {
    let mut s = Sema::new(opts, Interner::new());
    s.std_lib = std;
    let ok = s.run(name, src, sink);
    // (a library build's consts by value, for `encode_std`: G14)
    #[cfg(not(feature = "board"))]
    let ok = ok && (!s.opts.lib || s.force_consts(sink));
    sink.files(&s.tcx.files);
    let mut d = core::mem::take(&mut s.diags);
    crate::syntax::sort_diags(&mut d);
    diags.extend(d);
    if !ok {
        return None;
    }
    #[cfg(not(feature = "board"))]
    let std_sema = if s.opts.lib { s.encode_std() } else { Vec::new() };
    #[cfg(feature = "board")]
    let std_sema = Vec::new();
    Some(Crate { tcx: s.tcx, sy: s.sy, std_sema })
}

impl Sema {
    /// Both passes. False if anything failed.
    pub fn probe(&self, p: Phase) {
        if let Some(f) = self.opts.probe {
            f(p);
        }
    }

    /// Hands the bodies built so far to `sink`, and tells it about the
    /// first error.
    pub fn flush(&mut self, sink: &mut dyn BodySink) {
        if self.errors > 0 && !self.told_failed {
            self.told_failed = true;
            sink.failed();
        }
        for mut b in core::mem::take(&mut self.bodies) {
            if self.tcx.func(b.func).generics > 0 {
                sink.generic_body(&mut self.tcx, &self.sy, &mut b);
                if let Err(er) = self.generic_store.insert(b.func, &b) {
                    self.store_error(b.func, er);
                }
            } else {
                sink.body(&mut self.tcx, &self.sy, b);
            }
        }
    }

    /// Checks the bodies queued and not checked yet.
    pub fn check_queued(&mut self, sink: &mut dyn BodySink) {
        let mut body_ast = crate::syntax::ast::Ast::new();
        while self.queue_done < self.queue.len() {
            let f = self.queue[self.queue_done];
            self.queue_done += 1;
            body_ast.clear();
            self.probe(Phase::BodyStart(f));
            self.check_fn(f, &mut body_ast);
            self.flush_all(sink);
            self.probe(Phase::BodyEnd(f));
        }
    }

    /// `f` is used: if it is a std-lite fn not checked yet, queue it (an
    /// imported std generic only leaves `lazy`: mono may instantiate it).
    pub fn need(&mut self, f: FnId) {
        if !self.lazy.is_empty() && self.lazy.remove(&f) && self.std_lib.is_none() {
            self.queue.push(f);
        }
    }

    /// io::FmtAdapter's inherent fn `name` (`new`, `finish`), contract 3.5.3.
    /// G3a: the type whose IntoIterator a `[T; N]`, `&[T; N]` or `&mut [T;
    /// N]` has, at any N (compiler-known): `Vec<T>`'s (through
    /// `vec::__from_array`), `&[T]`'s, `&mut [T]`'s.
    pub fn array_iter(&mut self, ty: TyId) -> Option<TyId> {
        let (m, a) = match *self.tcx.kind(ty) {
            TyKind::Ref(m, a) => (Some(m), a),
            _ => (None, ty),
        };
        let TyKind::Array(t, _) = *self.tcx.kind(a) else { return None };
        let k = match m {
            Some(m) => TyKind::Ref(m, self.tcx.intern(TyKind::Slice(t))),
            None => TyKind::Adt(self.lang_vec?, alloc::vec![t]),
        };
        Some(self.tcx.intern(k))
    }

    /// The element type of a compiler-known `From<[T; N]>` for `ty`:
    /// Vec<T>'s, HashSet<T>'s, VecDeque<T>'s, BTreeSet<T>'s and
    /// BinaryHeap<T>'s T, HashMap<K, V>'s and BTreeMap<K, V>'s `(K, V)`
    /// (G36: each as its FromIterator, which is what core's From does,
    /// or gives the same: VecDeque's capacity N, BTreeMap's last of
    /// equal keys).
    pub fn from_array_elem(&mut self, ty: TyId) -> Option<TyId> {
        let TyKind::Adt(a, xs) = self.tcx.kind(ty) else { return None };
        let (a, xs) = (*a, xs.clone());
        // std's collections, looked up once
        if self.coll_adts.is_none() {
            let mut f = |n: &[u8]| match self.std_item(b"collections", n, Ns::Type) {
                Some(Def::Adt(x)) => x.0,
                _ => u32::MAX,
            };
            self.coll_adts = Some([f(b"HashSet"), f(b"HashMap"), f(b"VecDeque"), f(b"BTreeSet"), f(b"BinaryHeap"), f(b"BTreeMap")]);
        }
        let [set, map, deque, bset, heap, bmap] = self.coll_adts.unwrap_or([u32::MAX; 6]);
        match xs[..] {
            [t] if Some(a) == self.lang_vec || [set, deque, bset, heap].contains(&a.0) => Some(t),
            [_, _] if a.0 == map || a.0 == bmap => Some(self.tcx.intern(TyKind::Tuple(xs))),
            _ => None,
        }
    }

    /// std's item `m::n`, looked up when it is needed.
    pub fn std_item(&mut self, m: &[u8], n: &[u8], ns: Ns) -> Option<Def> {
        let root = self.mods[self.std_mods.first()?.0 as usize].scope;
        let (m, n) = (self.sy.intern(m), self.sy.intern(n));
        match self.lookup_in(root, m, Ns::Type)? {
            Def::Mod(x) => self.lookup_in(self.mods[x.0 as usize].scope, n, ns),
            _ => None,
        }
    }

    pub fn adapter_fn(&self, name: &[u8]) -> Option<FnId> {
        let a = AdtId(self.io_lang[1]?);
        self.methods.iter().find(|m| m.adt == a && self.sy.get(m.name) == name).and_then(|m| match m.def {
            Def::Fn(f) => Some(f),
            _ => None,
        })
    }

    /// Whether `file` is one of std-lite's.
    pub fn is_std_file(&self, file: FileId) -> bool {
        self.std_src.iter().any(|x| x.2 == file)
    }

    /// `flush`, then the instances that can be built now.
    pub fn flush_all(&mut self, sink: &mut dyn BodySink) {
        self.flush(sink);
        if self.errors == 0 && !self.inst_queue.is_empty() {
            self.instantiate_ready(sink);
        }
    }

    pub fn run(&mut self, name: &str, src: Vec<u8>, sink: &mut dyn BodySink) -> bool {
        use crate::syntax::ast::Ast;
        let file = FileId(self.srcs.len() as u32);
        let mut hdr = Ast::new();
        let (pf, src) = crate::syntax::parse_items(src, file, self.opts.edition, &mut hdr, &mut self.sy, &mut self.diags);
        self.tcx.files.push(crate::ty::SourceFile::new(String::from(name), &src));
        self.srcs.push(src);
        if crate::syntax::has_errors(&self.diags) {
            self.errors += 1;
            self.flush(sink);
            return false;
        }
        let items: Vec<crate::syntax::ast::ItemId> = hdr.list(pf.items).to_vec();
        self.load_mod_files(&mut hdr, &items, name, file, false, sink);
        // std-lite: imported (before anything is declared), or its
        // embedded source, after the crate's own files
        if let Some(mut lib) = self.std_lib.take() {
            // the sema section a window at a time (F3a)
            let recs = lib.sema_records();
            let r = lib.import(&mut self.tcx, &mut self.sy).and_then(|_| {
                // std's FnInfos, impls and scopes decode from the file, on
                // demand (the import itself reads some scopes)
                self.fninfo.attach(alloc::rc::Rc::new(stdmeta::StdInfos::new(recs.clone(), lib.remap.clone())));
                self.impls.attach(alloc::rc::Rc::new(stdmeta::StdInfos::new(recs.clone(), lib.remap.clone())));
                self.scopes.attach(alloc::rc::Rc::new(stdmeta::StdInfos::new(recs.clone(), lib.remap.clone())));
                self.import_std_from(crate::meta::leb::Win::over(&recs, recs.len()), &lib.remap)
            });
            self.std_lib = Some(lib);
            if let Err(e) = r {
                self.error(file, crate::syntax::ast::Sp::default(), None, cat(&["std.rmeta: ", e.msg()]));
                self.flush(sink);
                return false;
            }
            self.srcs.resize(self.tcx.files.len(), Vec::new());
        }
        for &(n, text) in stdsrc::STD_FILES.iter().chain(stdsrc::COMPILER_MODS.iter()) {
            if self.std_lib.is_some() {
                break;
            }
            let f = FileId(self.srcs.len() as u32);
            let (spf, src) = crate::syntax::parse_items(text.to_vec(), f, self.opts.edition, &mut hdr, &mut self.sy, &mut self.diags);
            self.tcx.files.push(crate::ty::SourceFile::new(cat(&["std/", n, ".rs"]), &src));
            self.srcs.push(src);
            self.std_src.push((n, spf.items, f));
        }
        if crate::syntax::has_errors(&self.diags) || self.errors > 0 {
            self.errors += 1;
            self.flush(sink);
            return false;
        }
        self.probe(Phase::Parsed);
        self.collect_crate(&hdr, &pf);
        drop(hdr);
        self.probe(Phase::Collected);
        if self.errors > 0 {
            self.flush(sink);
            return false;
        }
        self.check_queued(sink);
        if self.errors == 0 {
            crate::ir::build::finish_synthesized_fns(self, sink);
        }
        self.flush_all(sink);
        // (std bodies that instances built last wait on)
        self.check_queued(sink);
        // a std FnInfo decoded on demand that could not be read: a
        // placeholder was used
        if self.fninfo.load_failed() || self.impls.load_failed() || self.scopes.load_failed() {
            self.error(file, crate::syntax::ast::Sp::default(), None, String::from("std.rmeta: a read failed during the compile"));
        }
        self.errors == 0
    }
}
