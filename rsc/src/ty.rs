//! Types and the crate's definition tables: the contract between semantic
//! analysis (which fills them), the IR passes and borrowck (which read
//! them) and code generation (which lays them out). Owner: the coordinator;
//! change by agreement (rsc/README.md). docs/rust-compiler-plan.md 3.2–3.4.
//!
//! Types are interned: a `TyId` is an index into `Tcx::tys`, and two equal
//! types have the same id. IR types carry no regions: borrowck gives each
//! reference in a body's locals a fresh region variable of its own (as
//! rustc's NLL renumbering does), so nothing here changes for M3.
//! `TyKind::Param(n)` is the n-th generic parameter of the enclosing item.
//! Before M5 it appears only in the field types of generic ADTs (Option's
//! and Result's); `Tcx::subst` gives the field types of `Option<i32>`.
//!
//! Semantic analysis also interns types holding its inference variables
//! (`TyId`s with bit 31 set) while it checks a body. Nothing in the IR or
//! the tables refers to them afterwards, so passes must not walk
//! `Tcx::tys` as if every entry were a real type.

use alloc::string::String;
use alloc::vec::Vec;

use crate::diag::FileId;
use crate::syntax::ast::Sp;
use crate::syntax::intern::Sym;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TyId(pub u32);
/// A struct or enum: an index into `Tcx::adts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct AdtId(pub u32);
/// A function with a body in this crate, or an extern one: `Tcx::fns`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FnId(pub u32);
/// A closure: an index into `Tcx::closures` (M6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClosureId(pub u32);
/// A constant object in .rodata (or .data): `Tcx::data`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DataId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntTy {
    I8,
    I16,
    I32,
    I64,
    Isize,
    U8,
    U16,
    U32,
    U64,
    Usize,
}

impl IntTy {
    pub fn signed(self) -> bool {
        matches!(self, IntTy::I8 | IntTy::I16 | IntTy::I32 | IntTy::I64 | IntTy::Isize)
    }
    /// Size in bytes on the target (usize and isize are 32 bits).
    pub fn size(self) -> u32 {
        match self {
            IntTy::I8 | IntTy::U8 => 1,
            IntTy::I16 | IntTy::U16 => 2,
            IntTy::I32 | IntTy::U32 | IntTy::Isize | IntTy::Usize => 4,
            IntTy::I64 | IntTy::U64 => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatTy {
    F32,
    F64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mutbl {
    Not,
    Mut,
}

/// An array length at or above this is const parameter `n - LENP`'s
/// (plan 3.9): bound as a carrier `[_; n]` in that parameter's slot.
pub const LENP: u32 = 0xFFFF_0000;
/// G209: a length at or above this (below LENP) is typeck's: the length of
/// variable `n - LENV` once bound (to an array), only while a body is
/// checked (a fn's const parameter at a call).
pub const LENV: u32 = 0xFFFE_0000;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TyKind {
    Bool,
    Char,
    Int(IntTy),
    Float(FloatTy),
    /// `str`: unsized; appears behind `Ref`/`RawPtr`.
    Str,
    /// `!`
    Never,
    /// `()` is the empty tuple.
    Tuple(Vec<TyId>),
    Ref(Mutbl, TyId),
    RawPtr(Mutbl, TyId),
    /// `[T; n]`; n `LENP + i` in a generic signature or body: const
    /// parameter i's length (plan 3.9), never seen by layout or codegen
    Array(TyId, u32),
    /// `[T]`: unsized; appears behind `Ref`/`RawPtr`.
    Slice(TyId),
    /// A struct or enum with its generic arguments (empty before M5).
    /// Option and Result are ordinary enums here (`Tcx::lang`).
    Adt(AdtId, Vec<TyId>),
    /// The zero-sized type of a function item.
    FnDef(FnId, Vec<TyId>),
    /// A function pointer.
    FnPtr(Vec<TyId>, TyId),
    /// The n-th generic parameter of the enclosing ADT (or, from M5, fn).
    Param(u32),
    /// A closure's type (M6), with its parent fn's generic arguments (the
    /// closure's upvar types substitute through them, as an ADT's fields
    /// do). Its value is its environment: a tuple of its upvars
    /// (`ClosureDef::upvars`, in order), so a capture-free closure is a
    /// ZST. Its region slots are its upvar types' slots, in order, as a
    /// tuple's. No `Drop` impl: its drop glue is the tuple's.
    Closure(ClosureId, Vec<TyId>),
    /// `dyn Trait` (contract 3.4.1): the principal trait's id and its full
    /// argument list in that trait's own layout (the declared parameters,
    /// then its associated types, its supertraits' inherited ones
    /// included). Unsized, like `str`: it appears behind `&`, `&mut`,
    /// `*const`, `*mut` and Box, which are then (data, vtable) pairs.
    Dyn(u32, Vec<TyId>),
}

/// How a closure may be called, from its body (rustc's closure kind
/// inference): FnOnce if it moves a by-value capture out, FnMut if it
/// mutates or mutably borrows a capture, else Fn. `move` changes the
/// capture kinds, not this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClosureKind {
    Fn,
    FnMut,
    FnOnce,
}

/// How one place is captured (docs/rsc-m6-closures-borrowck.md 1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaptureKind {
    /// Moved (or copied) into the environment: the upvar's type is the
    /// place's, `T`.
    ByValue,
    /// `&'r T`.
    Shared,
    /// `&'r mut T`.
    Mut,
    /// rustc's unique immutable borrow (`*r = ..` with `r` an immutable
    /// binding of a `&mut`): `&'r mut T` to code generation, a `&mut`
    /// that needs no mutable place to borrowck (`BorrowKind::Unique`).
    Unique,
}

/// One capture: a field of the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upvar {
    /// The environment field's type: the captured place's type for
    /// ByValue, a reference to it otherwise (with `Param`s of the parent).
    pub ty: TyId,
    pub kind: CaptureKind,
    /// The captured place, for messages ("value moved into closure here").
    pub span: Sp,
}

/// A closure (M6): sema's capture analysis, after the parent's typeck.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosureDef {
    /// The fn whose body the closure expression is in (its generics are
    /// the closure's: `TyKind::Closure`'s arguments are the parent's).
    pub parent: FnId,
    /// The closure's body: an ordinary FnDef with the parent's generic
    /// count, whose first parameter `_1` is the environment, `&Env` (Fn),
    /// `&mut Env` (FnMut) or `Env` (FnOnce), the rest the closure's own
    /// parameters, untupled. Its SigRegions name the environment type's
    /// slots as lifetime parameters, then `_1`'s reference, then the
    /// parameters'. Created and called as `Callee::Generic(body,
    /// parent_args)`.
    pub body: FnId,
    pub kind: ClosureKind,
    pub upvars: Vec<Upvar>,
    /// Set from the closure expression until the parent's capture
    /// analysis fills `upvars` (and `body`, `kind`): is_copy and
    /// needs_drop of the closure type assert it is clear (debug builds),
    /// instead of answering from an empty capture list. A `F: Copy` or
    /// `Clone` bound on a closure is a deferred obligation (rustc's).
    /// Never set in `.rmeta`.
    pub pending: bool,
}

/// One field of a struct or enum variant.
#[derive(Clone, Debug)]
pub struct FieldDef {
    /// `None` for tuple fields (named by index).
    pub name: Option<Sym>,
    pub ty: TyId,
}

#[derive(Clone, Debug)]
pub struct VariantDef {
    pub name: Sym,
    pub fields: Vec<FieldDef>,
    /// The discriminant value (enums; 0 for structs).
    pub discr: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdtKind {
    Struct,
    Enum,
    /// G176: one variant, every field at offset 0, all Copy.
    Union,
}

#[derive(Clone, Debug)]
pub struct AdtDef {
    pub name: Sym,
    pub kind: AdtKind,
    /// A struct has exactly one.
    pub variants: Vec<VariantDef>,
    /// `#[derive(Clone, Copy)]` (or built in, as for Option and Result).
    /// For a generic ADT this means "Copy when every argument is Copy", as
    /// derive's bounds have it; ask `Tcx::is_copy` for a concrete type.
    pub is_copy: bool,
    /// The type has a user `impl Drop` (E0509; drop-liveness).
    pub has_drop: bool,
    /// That impl's `drop(&mut self)`, generic over the ADT's parameters
    /// (instances of it are what drop glue calls). Some for every source
    /// `impl Drop` (test ADTs may set `has_drop` alone).
    pub drop_fn: Option<FnId>,
    pub span: Sp,
    pub file: FileId,
    /// Type parameters: `Adt(a, args)` has this many args, and the field
    /// types hold `Param(0..generics)` (`Tcx::field_ty` substitutes).
    pub generics: u32,
    /// G235: an enum's `#[repr(C)]` or `#[repr(u16)]`-like tag size in
    /// bytes (1, 2 or 4), 0 for none: always tagged, never a niche layout.
    pub repr: u8,
}

/// The lifetime parameters of a struct or enum (`struct Parser<'a>`),
/// in [`Tcx::adt_regions`]; an ADT without lifetime parameters has no
/// entry. Types (`TyId`) are region-erased: `Parser<'a>` and `Parser<'b>`
/// are one type, and borrowck gives each region slot of a local's type its
/// own region variable.
///
/// **Region slots** of a type, in depth-first pre-order (the rule for
/// [`SigRegions::refs`] too): a `&` or `&mut` is one slot, then the slots
/// of its pointee; an ADT with lifetime parameters gives one slot per
/// parameter, in declaration order, then the slots of its type arguments in
/// order (an ADT without them: only its type arguments'); tuples, arrays
/// and slices give their elements' in order; a raw pointer has no slot of
/// its own but its pointee's slots count; fn pointer types give none.
///
/// All lifetime parameters are treated as covariant (no variance
/// inference, plan 5.2): this may miss an error through a `&'a mut`
/// field, never reject valid code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdtRegions {
    pub adt: AdtId,
    /// Lifetime parameters: 1..=count.
    pub count: u32,
    /// For each variant, for each field: the lifetime of each region slot
    /// of the field's type (1..=count, or 0 for `'static`).
    pub fields: Vec<Vec<Vec<u32>>>,
    /// Declared bounds `'a: 'b` on the ADT, as (a, b).
    pub bounds: Vec<(u32, u32)>,
}

/// The lifetimes of a signature (plan 5.2 items 1 and 7), filled by
/// semantic analysis, which resolves elision: each elided input lifetime is
/// a fresh parameter, and an elided output takes `&self`'s lifetime or the
/// single input lifetime.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SigRegions {
    /// Lifetime parameters, named and elided: 1..=count.
    pub count: u32,
    /// For each region slot in the params, then in the return type, in
    /// depth-first pre-order (see [`AdtRegions`] for the slot rule): its
    /// lifetime, 0 for `'static`. A method of `impl<'a> S<'a>` numbers the
    /// impl's lifetimes first (1..=k), then its own.
    pub refs: Vec<u32>,
    /// Declared bounds `'a: 'b` (generics and where clauses), as (a, b).
    pub bounds: Vec<(u32, u32)>,
    /// The lifetimes (1..=count) that come from elision (fresh input
    /// lifetimes: `&T`, `'_`, an elided ADT lifetime), sorted. For
    /// E0621; empty means none known to be elided.
    pub elided: Vec<u32>,
    /// Declared type-outlives bounds `T: 'a` (generics and where clauses,
    /// the impl's too), as (n, a): `Param(n): 'a`, with `n` the fn's
    /// parameter numbering (the impl's parameters first, as
    /// `FnDef::generics`) and `a` as in `bounds` (0 for `'static`). Sorted,
    /// no duplicates; declared bounds only (nothing implied by the
    /// signature's types). At a call, borrowck makes every region of
    /// `Param(n)`'s instantiation outlive the instantiated `'a`.
    pub param_bounds: Vec<(u32, u32)>,
    /// A method's enclosing impl's self type, region-erased (it may hold
    /// the impl's `Param`s), with its region slots in this signature's
    /// lifetime numbering under Ascribe's slot rule (0 for `'static`):
    /// `impl<'a, 'b> Foo<'a, 'b>` gives `(Foo, [1, 2])`. None for a free
    /// fn or a trait's default method. Borrowck takes the self type's
    /// implied bounds (its ADTs' declared bounds, the outlives of each
    /// `&'x T` in it) as known in the method's body, as for a parameter's
    /// type, and proves them at a call for the instantiated lifetimes.
    pub self_ty: Option<(TyId, Vec<u32>)>,
}

/// How a function is called and named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FnKind {
    /// A Rust function with an IR body in this crate.
    Local,
    /// A runtime or C function (runtime/rsrt.h), called with AAPCS exactly.
    Extern,
    /// A Rust-ABI function defined in another object (an imported
    /// library's non-generic fn): called exactly like Local, declared as
    /// an undefined global symbol, no body here.
    Foreign,
}

#[derive(Clone, Debug)]
pub struct FnDef {
    pub name: Sym,
    /// The ELF symbol, chosen by semantic analysis (unique in the crate).
    pub symbol: String,
    pub kind: FnKind,
    pub params: Vec<TyId>,
    pub ret: TyId,
    /// The function never returns (`-> !`, the runtime's panics).
    pub diverges: bool,
    /// The signature's lifetimes; `None` when unknown (extern functions
    /// that take or return no references can leave it `None`). Borrowck
    /// is permissive about calls to functions without it.
    pub regions: Option<SigRegions>,
    pub span: Sp,
    pub file: FileId,
    /// Type parameters (`Param(0..generics)`, an impl's first, then the
    /// fn's own); 0: not generic. A generic fn's body is checked and
    /// borrow-checked once, on its generic IR; code generation sees only
    /// its instances.
    pub generics: u32,
    /// Bit n: `Param(n)` is bounded by `Copy` (for moves in the generic
    /// body: [`Tcx::is_copy_in`]).
    pub copy_params: u64,
    /// An instance: `(the generic fn, its type arguments)`. Its params and
    /// ret are concrete, its body a substituted copy of the generic one;
    /// borrowck skips it, codegen treats it as any `Local` fn.
    pub instance_of: Option<(FnId, Vec<TyId>)>,
}

/// A constant object that code refers to by address. Code generation gives
/// each its own local symbol (rsc/README.md, "Interface decisions").
#[derive(Clone, Debug)]
pub enum DataDef {
    /// String bytes (a `&str` literal's contents; no terminator).
    Bytes(Vec<u8>),
    /// A runtime `rs_loc` record (rsrt.h) for a panic location.
    Loc { file: FileId, line: u32, col: u32 },
    /// A runtime `rs_spec` record (rsrt.h): format spec fields as rsrt.h
    /// lays them out.
    Spec { fill: u32, width: u32, precision: u32, flags: u8, align: u8, ty: u8 },
    /// A data symbol defined elsewhere (`rs_stdout`, `rs_spec_display`).
    Extern(String),
    /// A `static`'s value, laid out by code generation at `ty` (the same
    /// field offsets and enum encoding as an aggregate of that type).
    /// Read-only: the subset has no interior mutability, and `static mut`
    /// is not supported. Code refers to it as `ConstKind::DataAddr`, typed
    /// `&'static ty`; a use of the static is the place `*_t` (rustc's
    /// `*&STATIC`).
    Static { ty: TyId, val: DataVal },
    /// The vtable of `ty` as a `dyn` (contract 3.4.5): `{drop, size,
    /// align, methods…}` in `.rodata`, local to each object. `methods`
    /// are the concrete fns in 3.4.3's order; None (a method a vtable
    /// can't call) is emitted as 0.
    Vtable { ty: TyId, methods: Vec<Option<FnId>> },
}

/// The value of a `static` (DataDef::Static), by its type's structure.
#[derive(Clone, Debug, PartialEq)]
pub enum DataVal {
    /// An integer, bool (0/1) or char, as the bits of its type.
    Int(u64),
    /// The bits of an f32 (low 32) or f64.
    Float(u64),
    /// A zero-sized value.
    Zst,
    /// A `&str` (or `&[u8]`): a fat pointer to `DataDef::Bytes`.
    Str(DataId),
    /// A reference: the address of another data item (`static A: &u32 =
    /// &B;`). A reference to a slice (`static S: &[u8] = &[1, 2];`) is
    /// `Agg([Ref(d), Int(len)])`, `d` being the array's own `Static`.
    Ref(DataId),
    /// A tuple, array or struct, by field (or element).
    Agg(Vec<DataVal>),
    /// An enum variant and its fields; its discriminant, niche and layout
    /// are code generation's.
    Variant(u32, Vec<DataVal>),
}

/// A source file, for panic locations and diagnostics.
#[derive(Clone, Debug)]
pub struct SourceFile {
    /// The path as given on the command line (rustc prints it that way).
    pub name: String,
    /// Byte offset of the start of each line (empty for a library file
    /// whose table stays in its .rmeta: `lib`).
    pub line_starts: Vec<u32>,
    /// Byte offset of each continuation byte of a multi-byte char, so
    /// that a column (in chars) needn't count its line (empty for a
    /// file without its source, an imported one).
    pub cont: Vec<u32>,
    /// A library file's line starts, read when asked ([`Self::line_of`]):
    /// std's 29 files' tables are ~38 KiB, and a compile asks for a few
    /// panic locations in them.
    pub lib: Option<LibLines>,
}

/// Reads a library file's line table (its record (offset, length) in the
/// library's files section): [`SourceFile::line_of`] (line 0 at 0 if the
/// read fails).
pub trait LazyLines {
    fn line_of(&self, off: u32, len: u32, at: u32) -> (u32, u32);
}

#[derive(Clone)]
pub struct LibLines {
    pub src: alloc::rc::Rc<dyn LazyLines>,
    pub off: u32,
    pub len: u32,
}

impl core::fmt::Debug for LibLines {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "LibLines({}, {})", self.off, self.len)
    }
}

impl SourceFile {
    pub fn new(name: String, src: &[u8]) -> SourceFile {
        let (mut line_starts, mut cont) = (Vec::new(), Vec::new());
        line_starts.push(0);
        for (i, &b) in src.iter().enumerate() {
            if b == b'\n' {
                line_starts.push(i as u32 + 1);
            } else if b & 0xc0 == 0x80 {
                cont.push(i as u32);
            }
        }
        SourceFile { name, line_starts, cont, lib: None }
    }

    /// The 0-based line holding byte `at`, and the offset it starts at.
    pub fn line_of(&self, at: u32) -> (u32, u32) {
        let ls = &self.line_starts;
        if let (Some(l), true) = (&self.lib, ls.is_empty()) {
            return l.src.line_of(l.off, l.len, at);
        }
        let i = match ls.binary_search(&at) {
            Ok(i) => i,
            Err(i) => i.max(1) - 1,
        };
        (i as u32, ls.get(i).copied().unwrap_or(0))
    }
    /// 1-based line and column (columns count chars, as rustc's do;
    /// `src` is the file's source, which `new` was given).
    pub fn line_col(&self, src: &[u8], at: u32) -> (u32, u32) {
        let line = match self.line_starts.binary_search(&at) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let start = self.line_starts[line];
        let at = at.min(src.len() as u32);
        let before = |x: u32| self.cont.partition_point(|&p| p < x) as u32;
        (line as u32 + 1, at - start - (before(at) - before(start)) + 1)
    }
}

/// Types and items the compiler knows by name.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lang {
    pub option: Option<AdtId>,
    pub result: Option<AdtId>,
    /// std's `Box<T>` (M5 5b): a `Proj::Deref` on a place of this type is
    /// its owned contents, `*(place.ptr)` to code generation; borrowck's
    /// move paths, loans and drop elaboration see through it. Set by sema
    /// when it collects std's Box; None before (and in a crate without
    /// std).
    pub boxed: Option<AdtId>,
    /// std's `Vec<T>` and `Rc<T>` (G57): their field 0, a raw pointer, is
    /// never null. std-lite keeps that invariant: rs_alloc/rs_realloc never
    /// return null (a zero-sized block is `align`; OOM aborts), and nothing
    /// writes a null into either field. So layout uses it as a niche, as it
    /// does Box's. Set by sema when it collects std (with `boxed`); a
    /// library's come from its .rmeta lang section. None without std.
    pub vec: Option<AdtId>,
    pub rc: Option<AdtId>,
    /// The user's `fn main`.
    pub main: Option<FnId>,
    /// `rs_user_main`, the entry point the runtime calls (rsrt.h): a
    /// synthesized body that calls `main` and returns the exit status.
    pub entry: Option<FnId>,
}

/// A library's fns, decoded one at a time, on first use (contract 3.x:
/// std's 901 FnDefs would be ~360 KiB in memory, and a compile uses ~60).
pub trait LazyFns {
    /// Library fn `i`'s def. A read error (the file went away) gives a
    /// placeholder and makes [`failed`](LazyFns::failed) true.
    fn load(&self, i: u32) -> FnDef;
    fn failed(&self) -> bool;
    /// The library fns whose symbol hashes to `h` ([`sym_hash`]).
    fn by_hash(&self, h: u32) -> Vec<u32>;
    /// Whether library fn `i` is generic, without decoding it.
    fn generic(&self, i: u32) -> bool;
}

/// FNV-1a of a symbol (`LazyFns::by_hash`; .rmeta's fn summary).
pub fn sym_hash(s: &[u8]) -> u32 {
    s.iter().fold(0x811c_9dc5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// The fn table (`Tcx::fns`): `Vec<FnDef>`'s indexing, `get`, `len`,
/// `push` and `iter`, with a library's fns (ids `0..lib_len`) decoded on
/// first access. `iter` decodes every one: tests and the library writer.
#[derive(Clone, Default)]
pub struct Fns {
    lib: crate::util::LazySlots<FnDef>,
    /// In pages of 28: 4032 B on the board (an FnDef is 144), one page of
    /// its allocator's. A doubling Vec held both copies while it grew
    /// (std_btree: 72 -> 144 KB, mapped above the block's top).
    own: crate::util::Paged<FnDef, 28>,
    src: Option<alloc::rc::Rc<dyn LazyFns>>,
}

impl core::fmt::Debug for Fns {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl Fns {
    /// Make ids `0..n` the library's, decoded through `src`; the table
    /// must be empty.
    pub fn set_lib(&mut self, n: u32, src: alloc::rc::Rc<dyn LazyFns>) {
        assert!(self.len() == 0);
        self.lib = crate::util::LazySlots::new(n);
        self.src = Some(src);
    }
    pub fn len(&self) -> usize {
        self.lib.len() + self.own.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn push(&mut self, f: FnDef) {
        self.own.push(f)
    }
    pub fn get(&self, i: usize) -> Option<&FnDef> {
        if i < self.lib.len() {
            return Some(self.lib.get_or_init(i as u32, || self.src.as_ref().unwrap().load(i as u32)));
        }
        self.own.get(i - self.lib.len())
    }
    pub fn get_mut(&mut self, i: usize) -> Option<&mut FnDef> {
        if i < self.lib.len() {
            self.get(i);
            return self.lib.get_mut(i as u32);
        }
        self.own.get_mut(i - self.lib.len())
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &FnDef> + ExactSizeIterator + '_ {
        (0..self.len()).map(|i| &self[i])
    }
    /// A read error decoding a library fn (the driver reports it).
    pub fn load_failed(&self) -> bool {
        self.src.as_ref().is_some_and(|s| s.failed())
    }
    /// The library fn with symbol `s` (decoding only those whose symbol
    /// hashes the same).
    pub fn lib_find(&self, s: &str) -> Option<FnId> {
        let src = self.src.as_ref()?;
        src.by_hash(sym_hash(s.as_bytes())).into_iter().find(|&i| self[i as usize].symbol == s).map(FnId)
    }
    /// Whether fn `i` is generic; a library fn's without decoding it.
    pub fn generic(&self, i: usize) -> bool {
        match (&self.src, i < self.lib.len()) {
            (Some(s), true) => s.generic(i as u32),
            _ => self.own[i - self.lib.len()].generics > 0,
        }
    }
}

impl core::ops::Index<usize> for Fns {
    type Output = FnDef;
    fn index(&self, i: usize) -> &FnDef {
        self.get(i).expect("fn id out of range")
    }
}

impl core::ops::IndexMut<usize> for Fns {
    fn index_mut(&mut self, i: usize) -> &mut FnDef {
        self.get_mut(i).expect("fn id out of range")
    }
}

/// A library's data items for [`Datas`], each decoded on first use.
pub trait LazyData {
    /// Library item `i`. A read error gives a placeholder and makes
    /// [`failed`](LazyData::failed) true.
    fn load(&self, i: u32) -> DataDef;
    fn failed(&self) -> bool;
}

/// The data table (`Tcx::data`), as [`Fns`] is the fn table: a library's
/// items (ids `0..lib_len`) are decoded on first access.
#[derive(Clone, Default)]
pub struct Datas {
    lib: crate::util::LazySlots<DataDef>,
    own: Vec<DataDef>,
    src: Option<alloc::rc::Rc<dyn LazyData>>,
}

impl core::fmt::Debug for Datas {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl Datas {
    /// Make ids `0..n` the library's, decoded through `src`; the table
    /// must be empty.
    pub fn set_lib(&mut self, n: u32, src: alloc::rc::Rc<dyn LazyData>) {
        assert!(self.len() == 0);
        self.lib = crate::util::LazySlots::new(n);
        self.src = Some(src);
    }
    pub fn len(&self) -> usize {
        self.lib.len() + self.own.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// How many are the library's (`set_lib`): ids below are.
    pub fn lib_len(&self) -> usize {
        self.lib.len()
    }
    pub fn push(&mut self, d: DataDef) {
        self.own.push(d)
    }
    pub fn get(&self, i: usize) -> Option<&DataDef> {
        if i < self.lib.len() {
            return Some(self.lib.get_or_init(i as u32, || self.src.as_ref().unwrap().load(i as u32)));
        }
        self.own.get(i - self.lib.len())
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &DataDef> + ExactSizeIterator + '_ {
        (0..self.len()).map(|i| &self[i])
    }
    /// A read error decoding a library item (the driver reports it).
    pub fn load_failed(&self) -> bool {
        self.src.as_ref().is_some_and(|s| s.failed())
    }
}

impl core::ops::Index<usize> for Datas {
    type Output = DataDef;
    fn index(&self, i: usize) -> &DataDef {
        self.get(i).expect("data id out of range")
    }
}

/// `Tcx::tys`: the kinds by TyId, in pages of 64 (T1 cut 4b: 1280 B on
/// the board, one of its allocator's small blocks): no doubling slack, and
/// growing never copies (one Vec had 4096 slots for real_traits_math's
/// types, 80 KB on the board, and held both copies while it grew).
pub type TyStore = crate::util::Paged<TyKind, 64>;

/// The crate's tables. Built by semantic analysis; read by everything after.
#[derive(Clone, Debug, Default)]
pub struct Tcx {
    pub tys: TyStore,
    pub adts: Vec<AdtDef>,
    /// The fns, by `FnId`: a library's (std's, imported first, decoded
    /// from its .rmeta when first used), then the crate's.
    pub fns: Fns,
    /// The data items, by `DataId`: a library's (decoded when first used),
    /// then the crate's.
    pub data: Datas,
    pub files: Vec<SourceFile>,
    pub lang: Lang,
    /// The ADTs with lifetime parameters, in `AdtId` order (look up with
    /// [`Tcx::adt_regions`]).
    pub adt_regions: Vec<AdtRegions>,
    /// Drop glue: for **every** concrete type that needs a drop, its
    /// `rs.drop.N`, a synthesized `fn(&mut T)` that runs the type's `impl
    /// Drop` (if any), then drops its fields (or variant fields, or
    /// elements). Sorted by type; look up with [`Tcx::drop_glue_of`]. A
    /// miss means the type needs no drop. Filled by semantic analysis
    /// before any body with a `Drop` of the type reaches the sink.
    pub drop_glue: Vec<(TyId, FnId)>,
    /// The closures (M6), by `ClosureId`. Carried in `.rmeta` with the
    /// generic fns that contain them, so a user instance can be built.
    pub closures: Vec<ClosureDef>,
    /// G129: a Copy ADT whose `impl Copy` needs only some of its
    /// arguments Copy (`impl<R: Tr> Copy for H<R>`: none): bit j set,
    /// argument j must be. An ADT not here needs all of them (derive's).
    pub copy_args: Vec<(AdtId, u64)>,
    /// `intern`'s hash table: open addressing, 0 = empty, else index + 1.
    /// Private to `intern`.
    #[doc(hidden)]
    pub ty_table: Vec<u32>,
    /// G169: the DataDef::Statics of `static mut`s, written to `.data`
    /// (the crate's only: std has none, and `.rmeta` doesn't carry it)
    pub mut_data: Vec<DataId>,
    /// G257 (`-Z build-std`): std's statics with run-time initializers,
    /// and each one's `rs.sinit.N`, run from `.init_array`.
    #[cfg(not(feature = "board"))]
    pub static_inits: Vec<(DataId, FnId)>,
}

/// FNV-1a over the bytes `Hash` feeds it (no_std has no default hasher).
struct Fnv(u32);

impl core::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0 as u64
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u32;
            self.0 = self.0.wrapping_mul(0x0100_0193);
        }
    }
}

fn ty_hash(k: &TyKind) -> u32 {
    use core::hash::{Hash, Hasher};
    let mut h = Fnv(0x811c_9dc5);
    k.hash(&mut h);
    h.finish() as u32
}

impl Tcx {
    pub fn new() -> Tcx {
        Tcx::default()
    }
    /// The id of `k`, interning it if new (a hash table over `tys`, linear
    /// probing, grown at 3/4 load: T1, −8 KB at std's size).
    pub fn intern(&mut self, k: TyKind) -> TyId {
        if self.tys.len() * 4 >= self.ty_table.len() * 3 {
            let n = if self.ty_table.is_empty() { 256 } else { self.ty_table.len() * 2 };
            let mut t = Vec::new();
            t.resize(n, 0u32);
            for (i, x) in self.tys.iter().enumerate() {
                let mut slot = ty_hash(x) as usize & (n - 1);
                while t[slot] != 0 {
                    slot = (slot + 1) & (n - 1);
                }
                t[slot] = i as u32 + 1;
            }
            self.ty_table = t;
        }
        let mask = self.ty_table.len() - 1;
        let mut slot = ty_hash(&k) as usize & mask;
        loop {
            let e = self.ty_table[slot];
            if e == 0 {
                break;
            }
            if self.tys[e as usize - 1] == k {
                return TyId(e - 1);
            }
            slot = (slot + 1) & mask;
        }
        self.tys.push(k);
        self.ty_table[slot] = self.tys.len() as u32;
        TyId(self.tys.len() as u32 - 1)
    }
    /// The id of `k` if it is interned already; None if no `intern` has
    /// made it (then nothing of that type exists in the crate's tables).
    /// Read-only: for passes that hold `&Tcx` (borrowck) and give up on a
    /// type they can't name.
    pub fn lookup(&self, k: &TyKind) -> Option<TyId> {
        if self.ty_table.is_empty() {
            return None;
        }
        let mask = self.ty_table.len() - 1;
        let mut slot = ty_hash(k) as usize & mask;
        loop {
            let e = self.ty_table[slot];
            if e == 0 {
                return None;
            }
            if self.tys[e as usize - 1] == *k {
                return Some(TyId(e - 1));
            }
            slot = (slot + 1) & mask;
        }
    }
    pub fn kind(&self, t: TyId) -> &TyKind {
        &self.tys[t.0 as usize]
    }
    pub fn unit(&mut self) -> TyId {
        self.intern(TyKind::Tuple(Vec::new()))
    }
    pub fn adt(&self, a: AdtId) -> &AdtDef {
        &self.adts[a.0 as usize]
    }
    /// The lifetime parameters of `a`, if it has any.
    pub fn adt_regions(&self, a: AdtId) -> Option<&AdtRegions> {
        self.adt_regions.binary_search_by_key(&a.0, |r| r.adt.0).ok().map(|i| &self.adt_regions[i])
    }
    pub fn func(&self, f: FnId) -> &FnDef {
        &self.fns[f.0 as usize]
    }
    /// A closure type's environment field types (its upvars'), with its
    /// parent's arguments substituted: its layout and drop glue are those
    /// of the tuple of them.
    pub fn upvar_tys(&mut self, c: ClosureId, args: &[TyId]) -> Vec<TyId> {
        let n = self.closures[c.0 as usize].upvars.len();
        (0..n).map(|i| {
            let t = self.closures[c.0 as usize].upvars[i].ty;
            self.subst(t, args)
        }).collect()
    }
    /// `t` with `Param(n)` replaced by `args[n]`.
    pub fn subst(&mut self, t: TyId, args: &[TyId]) -> TyId {
        if args.is_empty() {
            return t;
        }
        let k = self.kind(t).clone();
        let k = match k {
            TyKind::Param(n) => return args[n as usize],
            TyKind::Tuple(ts) => TyKind::Tuple(self.subst_all(&ts, args)),
            TyKind::Ref(m, x) => TyKind::Ref(m, self.subst(x, args)),
            TyKind::RawPtr(m, x) => TyKind::RawPtr(m, self.subst(x, args)),
            TyKind::Array(x, n) => {
                let n = match (n.checked_sub(LENP).and_then(|i| args.get(i as usize)).filter(|c| (c.0 as usize) < self.tys.len()).map(|&c| self.kind(c)), n) {
                    // a const parameter's carrier, `[_; n]` (n a marker
                    // in a generic caller), or a parameter of its own; a
                    // typeck variable (its array not yet known) keeps n
                    (Some(&TyKind::Array(_, m)), _) => m,
                    (Some(&TyKind::Param(j)), _) => LENP + j,
                    (c, n) => {
                        debug_assert!(c.is_none(), "a const parameter's argument is no carrier");
                        n
                    }
                };
                TyKind::Array(self.subst(x, args), n)
            }
            TyKind::Slice(x) => TyKind::Slice(self.subst(x, args)),
            TyKind::Adt(a, ts) => TyKind::Adt(a, self.subst_all(&ts, args)),
            // (G208: a generic dyn impl's `dyn It<Item = T>`)
            TyKind::Dyn(tr, ts) => TyKind::Dyn(tr, self.subst_all(&ts, args)),
            TyKind::FnDef(f, ts) => TyKind::FnDef(f, self.subst_all(&ts, args)),
            TyKind::FnPtr(ps, r) => {
                let ps = self.subst_all(&ps, args);
                TyKind::FnPtr(ps, self.subst(r, args))
            }
            TyKind::Closure(c, ts) => TyKind::Closure(c, self.subst_all(&ts, args)),
            _ => return t,
        };
        self.intern(k)
    }
    fn subst_all(&mut self, ts: &[TyId], args: &[TyId]) -> Vec<TyId> {
        ts.iter().map(|&t| self.subst(t, args)).collect()
    }
    /// The type of field `field` of variant `variant` of `Adt(a, args)`.
    pub fn field_ty(&mut self, a: AdtId, args: &[TyId], variant: u32, field: u32) -> TyId {
        let t = self.adts[a.0 as usize].variants[variant as usize].fields[field as usize].ty;
        self.subst(t, args)
    }
    /// The unsized type `t` ends in, if it is unsized: `t` itself for str, a
    /// slice or a dyn; a struct's last field's, recursively (G234:
    /// `struct Path { inner: OsStr }`, and `&Path` a fat pointer). None for
    /// an inference variable.
    pub fn unsized_tail(&mut self, t: TyId) -> Option<TyId> {
        if crate::sema::infer::is_var(t) {
            return None;
        }
        match *self.kind(t) {
            TyKind::Str | TyKind::Slice(_) | TyKind::Dyn(..) => Some(t),
            TyKind::Adt(a, _) if self.adt(a).kind == AdtKind::Struct => {
                let f = self.adt(a).variants.first()?.fields.last()?.ty;
                if !matches!(self.kind(f), TyKind::Str | TyKind::Slice(_) | TyKind::Dyn(..) | TyKind::Adt(..) | TyKind::Param(_)) {
                    return None;
                }
                let TyKind::Adt(_, xs) = self.kind(t) else { return None };
                let f = self.subst(f, &xs.clone());
                self.unsized_tail(f)
            }
            _ => None,
        }
    }
    /// Whether values of `t` are copied rather than moved. `Param` is not
    /// Copy (until M5's bounds say otherwise); `str` and slices are unsized
    /// and never values.
    pub fn is_copy(&self, t: TyId) -> bool {
        self.copy(t, 0)
    }
    /// `t` Copy, with `Param(n)` Copy iff bit n of `cp` is set.
    fn copy(&self, t: TyId, cp: u64) -> bool {
        match self.kind(t) {
            TyKind::Param(n) => *n < 64 && cp & (1u64 << *n) != 0,
            // A closure is Copy when every capture is (rustc's): no
            // `&mut` or unique capture, every by-value one Copy. Its upvar
            // types are in its parent's generics: Param(i) there is Copy
            // iff the argument `xs[i]` is, here.
            TyKind::Closure(c, xs) => {
                let cd = &self.closures[c.0 as usize];
                debug_assert!(!cd.pending, "is_copy of a closure before its capture analysis");
                let mut cp2 = 0u64;
                for (i, &x) in xs.iter().enumerate().take(64) {
                    if self.copy(x, cp) {
                        cp2 |= 1 << i;
                    }
                }
                cd.upvars.iter().all(|u| self.copy(u.ty, cp2))
            }
            TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Float(_) | TyKind::Never => true,
            TyKind::Ref(Mutbl::Not, _) | TyKind::RawPtr(..) | TyKind::FnDef(..) | TyKind::FnPtr(..) => true,
            TyKind::Ref(Mutbl::Mut, _) | TyKind::Str | TyKind::Slice(_) | TyKind::Dyn(..) => false,
            TyKind::Tuple(ts) => ts.iter().all(|&x| self.copy(x, cp)),
            TyKind::Array(x, _) => self.copy(*x, cp),
            // (the arguments its impl needs Copy, G129: core's
            // `impl<T: ?Sized> Copy for PhantomData<T>` none, from std.rmeta
            // too, G196)
            TyKind::Adt(a, xs) => {
                let m = self.copy_args.iter().find(|c| c.0 == *a).map_or(u64::MAX, |c| c.1);
                self.adt(*a).is_copy && xs.iter().enumerate().all(|(j, &x)| j < 64 && m & (1u64 << j) == 0 || self.copy(x, cp))
            }
        }
    }
    /// Whether dropping a value of `t` runs code: an ADT with an `impl
    /// Drop`, or something holding one. None when that depends on a
    /// `Param` (in a generic body; known after instantiation).
    pub fn needs_drop(&self, t: TyId) -> Option<bool> {
        let mut frames: Vec<(Vec<TyId>, usize)> = Vec::new();
        self.needs_drop_in(t, &mut frames, usize::MAX)
    }
    /// `needs_drop` of `t` in context `cx`: `frames[cx]` holds the
    /// arguments of the ADT whose field `t` is (its `Param(n)`), each a type
    /// in context `frames[cx].1` (usize::MAX: the outermost, whose `Param`s
    /// are unknown).
    fn needs_drop_in(&self, t: TyId, frames: &mut Vec<(Vec<TyId>, usize)>, cx: usize) -> Option<bool> {
        match self.kind(t) {
            TyKind::Param(n) => {
                if cx == usize::MAX {
                    return None;
                }
                let (a, up) = match frames[cx].0.get(*n as usize) {
                    Some(&a) => (a, frames[cx].1),
                    None => return None,
                };
                self.needs_drop_in(a, frames, up)
            }
            TyKind::Tuple(ts) => {
                let ts = ts.clone();
                let mut r = Some(false);
                for x in ts {
                    match self.needs_drop_in(x, frames, cx) {
                        Some(true) => return Some(true),
                        None => r = None,
                        Some(false) => {}
                    }
                }
                r
            }
            TyKind::Array(_, 0) => Some(false),
            TyKind::Array(x, _) => self.needs_drop_in(*x, frames, cx),
            TyKind::Adt(a, xs) => {
                let d = self.adt(*a);
                if d.has_drop {
                    return Some(true);
                }
                if frames.len() > 64 {
                    // deeper than any real type: say yes (a Drop too many is
                    // elaborated away; one too few would leak)
                    return Some(true);
                }
                frames.push((xs.clone(), cx));
                let k = frames.len() - 1;
                let mut r = Some(false);
                'v: for v in d.variants.iter() {
                    for f in v.fields.iter() {
                        match self.needs_drop_in(f.ty, frames, k) {
                            Some(true) => {
                                r = Some(true);
                                break 'v;
                            }
                            None => r = None,
                            Some(false) => {}
                        }
                    }
                }
                frames.truncate(k);
                r
            }
            // A closure's drop is its upvars' (a tuple's of them).
            TyKind::Closure(c, xs) => {
                debug_assert!(!self.closures[c.0 as usize].pending, "needs_drop of a closure before its capture analysis");
                frames.push((xs.clone(), cx));
                let k = frames.len() - 1;
                let mut r = Some(false);
                for u in self.closures[c.0 as usize].upvars.iter() {
                    match self.needs_drop_in(u.ty, frames, k) {
                        Some(true) => {
                            r = Some(true);
                            break;
                        }
                        None => r = None,
                        Some(false) => {}
                    }
                }
                frames.truncate(k);
                r
            }
            _ => Some(false),
        }
    }
    /// The drop glue of concrete type `t` (None: it needs no drop).
    pub fn drop_glue_of(&self, t: TyId) -> Option<FnId> {
        self.drop_glue.binary_search_by_key(&t, |x| x.0).ok().map(|i| self.drop_glue[i].1)
    }
    /// `is_copy` inside a generic item, where `Param(n)` is Copy iff bit
    /// n of `copy_params` is set (`FnDef::copy_params`).
    pub fn is_copy_in(&self, t: TyId, copy_params: u64) -> bool {
        self.copy(t, copy_params)
    }
    pub fn add_data(&mut self, d: DataDef) -> DataId {
        self.data.push(d);
        DataId(self.data.len() as u32 - 1)
    }
}

#[cfg(test)]
mod closure_tests {
    use super::*;

    /// A Drop ADT `D`, and closure 0 of a parent with one type parameter:
    /// upvars `T` (by value) and `&i32` (shared).
    fn tcx() -> (Tcx, TyId, TyId) {
        let mut t = Tcx::new();
        let sym = Sym::from_index(0);
        t.adts.push(AdtDef {
            name: sym,
            kind: AdtKind::Struct,
            variants: vec![VariantDef { name: sym, fields: Vec::new(), discr: 0 }],
            is_copy: false,
            has_drop: true,
            drop_fn: None,
            span: Sp::default(),
            file: FileId(0),
            generics: 0,
            repr: 0,
        });
        let d = t.intern(TyKind::Adt(AdtId(0), Vec::new()));
        let i32t = t.intern(TyKind::Int(IntTy::I32));
        let p0 = t.intern(TyKind::Param(0));
        let r = t.intern(TyKind::Ref(Mutbl::Not, i32t));
        t.closures.push(ClosureDef {
            parent: FnId(0),
            body: FnId(1),
            kind: ClosureKind::Fn,
            upvars: vec![Upvar { ty: p0, kind: CaptureKind::ByValue, span: Sp::default() }, Upvar { ty: r, kind: CaptureKind::Shared, span: Sp::default() }],
            pending: false,
        });
        (t, d, i32t)
    }

    #[test]
    fn closure_types() {
        let (mut t, d, i32t) = tcx();
        let p0 = t.intern(TyKind::Param(0));
        let c_i32 = t.intern(TyKind::Closure(ClosureId(0), vec![i32t]));
        let c_d = t.intern(TyKind::Closure(ClosureId(0), vec![d]));
        let c_p = t.intern(TyKind::Closure(ClosureId(0), vec![p0]));
        // Copy iff every capture is: T = i32 yes, T = D no, T = Param(0)
        // as its bound says.
        assert!(t.is_copy(c_i32));
        assert!(!t.is_copy(c_d));
        assert!(!t.is_copy(c_p));
        assert!(t.is_copy_in(c_p, 1));
        // A drop iff a capture needs one; unknown through a bare Param.
        assert_eq!(t.needs_drop(c_i32), Some(false));
        assert_eq!(t.needs_drop(c_d), Some(true));
        assert_eq!(t.needs_drop(c_p), None);
        // The environment's types, substituted; the type substitutes too.
        let r = t.intern(TyKind::Ref(Mutbl::Not, i32t));
        assert_eq!(t.upvar_tys(ClosureId(0), &[d]), vec![d, r]);
        assert_eq!(t.subst(c_p, &[d]), c_d);
    }

    #[test]
    fn nested_closure_copy() {
        // Closure 1, in the same generic parent, captures closure 0 by
        // value: its upvar's type is Closure(0, [Param(0)]), in the
        // parent's generics. With T = i32 both are Copy (E's review: the
        // inner Param resolved through the outer arguments).
        let (mut t, d, i32t) = tcx();
        let p0 = t.intern(TyKind::Param(0));
        let inner = t.intern(TyKind::Closure(ClosureId(0), vec![p0]));
        t.closures.push(ClosureDef {
            parent: FnId(0),
            body: FnId(2),
            kind: ClosureKind::Fn,
            upvars: vec![Upvar { ty: inner, kind: CaptureKind::ByValue, span: Sp::default() }],
            pending: false,
        });
        let c_i32 = t.intern(TyKind::Closure(ClosureId(1), vec![i32t]));
        let c_d = t.intern(TyKind::Closure(ClosureId(1), vec![d]));
        let c_p = t.intern(TyKind::Closure(ClosureId(1), vec![p0]));
        assert!(t.is_copy(c_i32));
        assert!(!t.is_copy(c_d));
        assert!(!t.is_copy(c_p));
        assert!(t.is_copy_in(c_p, 1));
        assert_eq!(t.needs_drop(c_i32), Some(false));
        assert_eq!(t.needs_drop(c_d), Some(true));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "before its capture analysis")]
    fn pending_closure_asserts() {
        let (mut t, _, i32t) = tcx();
        t.closures[0].pending = true;
        let c = t.intern(TyKind::Closure(ClosureId(0), vec![i32t]));
        t.is_copy(c);
    }
}
