//! The CFG IR: one `Body` per function, MIR-shaped
//! (docs/rust-compiler-plan.md 3.2). It is the contract between semantic
//! analysis, which builds it; borrowck, move checking and drop elaboration,
//! which check and rewrite it; and code generation, which lowers it.
//! Owner: the coordinator; change by agreement (rsc/README.md). Passes may
//! add their own side tables, but not fields here without asking.
//!
//! Conventions, as in rustc's MIR:
//! - Local 0 is the return place, locals 1..=arg_count are the arguments,
//!   the rest are user variables and temporaries.
//! - Every local is `StorageLive` before use and `StorageDead` when its scope
//!   ends (temporaries at the end of their statement), except the return
//!   place and the arguments, which live for the whole body.
//! - `Operand::Move` marks the last use of a non-`Copy` value: move checking
//!   reads it, and code generation treats it like `Copy`.
//! - Checked arithmetic is `CheckedBinOp`, giving a `(T, bool)` tuple,
//!   followed by an `Assert` on field 1 (code generation fuses the pair into
//!   `adds` + `bvs`). Bounds checks are a `Len`, a `Lt` and an `Assert`.
//! - `&&`, `||`, `if`, `match` and `?` become control flow; there are no
//!   short-circuit operators here.
//! - Spans are byte ranges in `Body::file`; panic locations come from the
//!   terminator's span through `Tcx::files`.
//! - Fat pointers (`&str`, `&[T]`) are two-word composites with 4-byte
//!   alignment: (address, length). They are never pair-aligned the way a
//!   64-bit integer is, so an extern C `(const char *p, size_t n)` pair is
//!   declared as one `&str` parameter and lands in the same registers and
//!   stack slots. `Cast(PtrToPtr)` from `&str` to `&[u8]` keeps the length;
//!   from a fat pointer to a thin one it keeps the address only, as `as`
//!   does.
//! - Runtime struct pointers (sinks, `rs_spec`, `rs_loc`, `rs_dbg`) are
//!   `*mut u8`/`*const u8` in extern signatures.
//! - Range checks for `Subslice` are emitted before it, as calls to the
//!   runtime's never-returning `rs_panic_slice_*` functions.

use alloc::vec::Vec;

pub mod build;
pub mod print;
pub mod validate;

use crate::diag::FileId;
use crate::syntax::ast::Sp;
use crate::syntax::intern::Sym;
use crate::ty::{AdtId, ClosureId, DataId, FnId, TyId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Local(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Bb(pub u32);

pub const RETURN_PLACE: Local = Local(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalKind {
    ReturnPlace,
    Arg,
    /// A `let` binding or pattern binding.
    User,
    Temp,
}

#[derive(Clone, Debug)]
pub struct LocalDecl {
    pub ty: TyId,
    pub kind: LocalKind,
    /// `let mut` (user locals); assignments to an immutable user local
    /// after initialization are E0384.
    pub mutable: bool,
    pub name: Option<Sym>,
    pub span: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proj {
    Deref,
    /// Field `n` of a struct or tuple, or of the variant selected by a
    /// preceding `Downcast`.
    Field(u32),
    /// `[i]` with the index in a local (bounds already checked by an Assert).
    Index(Local),
    /// The payload of enum variant `n` (after a discriminant test).
    Downcast(u32),
    /// A constant element of an array or slice, from an array or slice
    /// pattern, as MIR's `ConstantIndex`. Element `offset` from the start,
    /// or with `from_end`, element `len - offset` (offset >= 1). The match
    /// has already tested `len >= min_length` (for an array, `min_length`
    /// is its length), so no bounds check follows. Borrowck treats two
    /// ConstIndex places of one base as disjoint when they name different
    /// elements of every array or slice at least `min_length` long.
    ConstIndex { offset: u32, min_length: u32, from_end: bool },
    /// The elements `from..to` of an array or slice, from a `rest @ ..`
    /// pattern binding, as MIR's `Subslice`. On an array (`from_end`
    /// false) the place has type `[T; to - from]`; on a slice (`from_end`
    /// true) it is the slice `[from..len - to]`, of type `[T]`. A slice
    /// place is unsized: it is only ever borrowed (`Rvalue::Ref` of it
    /// gives a fat pointer). The match has tested the length. Borrowck
    /// treats it as disjoint from ConstIndex elements outside its range.
    Subslice { from: u32, to: u32, from_end: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub local: Local,
    pub proj: Vec<Proj>,
}

impl Place {
    pub fn local(l: Local) -> Place {
        Place { local: l, proj: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConstKind {
    /// An integer, bool (0/1) or char (its scalar value), as the bits of
    /// its type, zero-extended to 64.
    Int(u64),
    /// The bits of an f32 (low 32) or f64.
    Float(u64),
    /// A zero-sized value: `()`, a unit struct, a fn item.
    Zst,
    /// `&str` or `&[u8]` pointing at bytes in `Tcx::data` (a fat pointer:
    /// address and length).
    Str(DataId),
    /// The address of a data object (`&rs_stdout`, `&LOC`, `&SPEC`).
    DataAddr(DataId),
    /// The address of a function (a fn pointer, Thumb bit set).
    FnAddr(FnId),
    /// The address of generic fn (or trait method declaration) `f` at type
    /// arguments that mention the body's own `Param`s: in generic bodies
    /// only, replaced by `FnAddr(instance)` when the body is instantiated;
    /// never reaches codegen.
    GenericFnAddr(FnId, Vec<TyId>),
    /// The vtable of type `.0` as dyn type `.1` (contract 3.4.4): in
    /// generic bodies only (`.0` mentions the body's `Param`s), replaced by
    /// `DataAddr(vtable)` when the body is instantiated; never reaches
    /// codegen.
    Vtable(TyId, TyId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Const {
    pub ty: TyId,
    pub kind: ConstKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Operand {
    Copy(Place),
    Move(Place),
    Const(Const),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorrowKind {
    Shared,
    Mut,
    /// An autoref `&mut` of a method receiver: two-phase (plan 5.2 item 6).
    TwoPhaseMut,
    /// A shallow "fake" borrow of a match scrutinee (or a place it reads
    /// through) for the duration of the guards, as rustc's `&fake shallow`:
    /// writing the place in a guard is E0510. Borrowck only: code
    /// generation emits nothing for `Assign(_, Ref(Fake, _))`, and the
    /// destination temp is used only by `FakeRead`.
    Fake,
    /// A closure's unique immutable capture (M6, rustc's `&uniq`): it
    /// conflicts as `Mut` does, but doesn't need the place to be mutable
    /// (no E0596): `*r = ..` in a closure, `r` an immutable binding of a
    /// `&mut`. Code generation takes it as `Mut`.
    Unique,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitXor,
    BitAnd,
    BitOr,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    /// A raw pointer plus a count of elements (`*mut T`, `usize`) ->
    /// `*mut T` (or `*const`): `ptr_add`, std-lite only.
    Offset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Not,
    Neg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastKind {
    /// Between integer types (and bool/char to integer, u8 or u32 to char).
    IntToInt,
    IntToFloat,
    /// Saturating, NaN to 0 (rsrt.h's rs_f*_to_* helpers).
    FloatToInt,
    FloatToFloat,
    /// `&[T; N]` to `&[T]`: adds the length.
    Unsize,
    /// A fn item to a fn pointer.
    FnToPtr,
    PtrToPtr,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AggKind {
    Tuple,
    /// Elements of the given type.
    Array(TyId),
    /// Variant `n` of an ADT (0 for a struct), with its generic arguments.
    Adt(AdtId, u32, Vec<TyId>),
    /// A fat pointer of the given type (`&[T]`, `&mut [T]`, `*const [T]`,
    /// `*mut [T]`; or `str`'s) from `[data, len]`: a thin raw pointer and
    /// a usize. `slice_from_raw_parts`, std-lite only. MIR's
    /// `AggregateKind::RawPtr`.
    FatPtr(TyId),
    /// A closure's environment (M6), with its parent's generic arguments:
    /// the operands are its upvars in `ClosureDef::upvars` order (a
    /// by-reference capture's borrow made just before, as `move _t`).
    Closure(ClosureId, Vec<TyId>),
}

/// An operation on a type alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NullOp {
    SizeOf,
    AlignOf,
    /// `is_copy::<T>()`, a `bool` (codegen answers it for the instance's T).
    IsCopy,
    /// `needs_drop::<T>()`, a `bool`: whether dropping a T runs code
    /// (`Tcx::needs_drop`; mono folds it in each instance).
    NeedsDrop,
    /// G237: whether T is Sized, a `bool` (size_of_val's branch; mono
    /// folds it in each instance). SizeOf and AlignOf of an unsized T are
    /// its sized prefix (0 for str and slices) and its alignment.
    IsSized,
    /// G237: the size of an unsized T's tail element (str's u8, a slice's
    /// or a G234 struct's last field's), a `usize`.
    ElemSize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Rvalue {
    Use(Operand),
    Ref(BorrowKind, Place),
    /// `[x; n]`
    Repeat(Operand, u32),
    BinOp(BinOp, Operand, Operand),
    /// `(result, overflowed)`: Add, Sub, Mul, Shl, Shr.
    CheckedBinOp(BinOp, Operand, Operand),
    UnOp(UnOp, Operand),
    Cast(CastKind, Operand, TyId),
    Aggregate(AggKind, Vec<Operand>),
    /// The discriminant of an enum place, as its `VariantDef::discr`.
    Discriminant(Place),
    /// The length of an array or slice place.
    Len(Place),
    /// `&place[start..end]` (or `&mut`) of an array, slice or str place,
    /// with `start <= end <= len` already checked: a fat pointer. Borrowck
    /// treats it as a borrow of the whole place.
    Subslice(BorrowKind, Place, Operand, Operand),
    /// `size_of::<T>()` / `align_of::<T>()`, a usize. In a generic body `T`
    /// may mention Params; instantiation makes it concrete.
    NullaryOp(NullOp, TyId),
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    Assign(Place, Rvalue),
    StorageLive(Local),
    StorageDead(Local),
    SetDiscriminant(Place, u32),
    /// A read for borrowck only (a match scrutinee); no code.
    FakeRead(Place),
    /// A user type annotation (`let r: &'static i32 = ..;`, `let p:
    /// Parser<'a>`), as rustc's AscribeUserType: for each region slot of
    /// the local's type (the slot rule, ty::AdtRegions), the region the
    /// user wrote: 0 for `'static`, n for the body's signature lifetime n
    /// (SigRegions numbering), u32::MAX for `'_`, elided or none. Borrowck
    /// only; no code. Emitted only when some slot is not u32::MAX.
    Ascribe(Local, Vec<u32>),
    /// The lifetimes and type arguments written at a call (`f::<'a,
    /// &'b T>(..)`, `Foo::<'a>::new(..)`), for borrowck, as rustc's
    /// user type annotation on the callee. It applies to its block's `Call`
    /// terminator (at most one per block, just before it):
    /// - `lts[k]`: the region written for the callee's lifetime parameter
    ///   k + 1 (its SigRegions numbering), in Ascribe's encoding (0
    ///   `'static`, n the caller's signature lifetime n, u32::MAX for `'_`,
    ///   elided or none);
    /// - `targs[n]`: the region slots written in the callee's type
    ///   parameter n's argument (Ascribe's slot rule and encoding), empty
    ///   when nothing is written.
    /// Borrowck only; no code. Emitted only when something is named;
    /// instantiation strips it, like `Ascribe`.
    AscribeCall { lts: Vec<u32>, targs: Vec<Vec<u32>> },
    /// A type written for a place that no local takes (`let _: T<'a> =
    /// place;`, a `let` pattern that isn't a plain binding): the place's
    /// type is a subtype of the type written (rustc's AscribeUserType with
    /// Covariant, where `Ascribe` of a `let x: T` local is invariant).
    /// The slots are Ascribe's (the slot rule over the place's type, 0
    /// `'static`, n the signature lifetime n, u32::MAX none). Borrowck
    /// only; no code, not a use of the place. Instantiation strips it.
    AscribePlace(Place, Vec<u32>),
    Nop,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Sp,
}

/// Why an `Assert` fails: which `rs_panic_*` it calls (rsrt.h).
#[derive(Clone, Debug, PartialEq)]
pub enum AssertKind {
    Bounds { len: Operand, index: Operand },
    /// Add, Sub, Mul, Shl, Shr, Div (MIN / -1), Rem (MIN % -1).
    Overflow(BinOp),
    OverflowNeg,
    DivByZero,
    RemByZero,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Callee {
    /// A direct call (Rust or extern).
    Fn(FnId),
    /// Through a fn pointer.
    Ptr(Operand),
    /// A generic fn with type arguments that mention the body's own
    /// `Param`s: in generic bodies only (borrowck sees it), replaced by
    /// `Fn(instance)` when the body is instantiated; never reaches codegen.
    Generic(FnId, Vec<TyId>),
    /// A trait method declaration (its FnDef is generic: `Param(0)` is
    /// Self, then the trait's parameters, then the method's) at type
    /// arguments `[Self, trait args, method args]` that mention the body's
    /// own `Param`s: in generic bodies only, replaced by `Fn` of the
    /// selected impl's method (or the trait's default body) when the body
    /// is instantiated; never reaches codegen. Borrowck types it as
    /// `Generic(decl, args)`.
    Trait(FnId, Vec<TyId>),
    /// A virtual call (contract 3.4.6): method slot `.0` of the vtable of
    /// `args[0]`, a `&dyn`/`&mut dyn` (data, vtable) whose data pointer is
    /// the callee's `self`; `.1` is the method's declaration in the trait
    /// (its FnId, for borrowck's typing, as `Trait`'s).
    Virtual(u32, FnId),
}

#[derive(Clone, Debug, PartialEq)]
pub enum TermKind {
    Goto(Bb),
    /// Compare `discr` (an integer, bool, char or discriminant) with each
    /// value; `otherwise` if none matches.
    SwitchInt { discr: Operand, targets: Vec<(u64, Bb)>, otherwise: Bb },
    Return,
    Unreachable,
    /// `target` is None when the callee diverges.
    Call { func: Callee, args: Vec<Operand>, dest: Place, target: Option<Bb> },
    Assert { cond: Operand, expected: bool, msg: AssertKind, target: Bb },
    /// Run drop glue for `place` (if its type needs it), then go on.
    Drop { place: Place, target: Bb },
    /// Go to `real`; `imaginary` is an edge for borrow checking only, never
    /// taken (rustc's `FalseEdge`). Match lowering adds one from each
    /// arm's pre-binding block to the next arm's candidate, so borrowck
    /// doesn't depend on the order the patterns are tested in: what a
    /// later arm's test reads conflicts with a loan an earlier arm's body
    /// uses, whether or not the decision tree reads it on that path.
    /// Borrowck's CFG has both edges; drop elaboration replaces it by
    /// `Goto(real)` (rustc's CleanupPostBorrowck), and code generation
    /// treats any left as that.
    FalseEdge { real: Bb, imaginary: Bb },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Terminator {
    pub kind: TermKind,
    pub span: Sp,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub term: Terminator,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub func: FnId,
    pub file: FileId,
    pub span: Sp,
    pub arg_count: u32,
    pub locals: Vec<LocalDecl>,
    /// Block 0 is the entry.
    pub blocks: Vec<Block>,
    /// For each `Box<T>` whose contents this body moves out of (`move
    /// (*_b)`, or a partial move of `(*_b).f`, on any path): `T` as the
    /// Box's place type in this body names it (the same interned TyId),
    /// and the callee that frees such a Box's allocation without dropping
    /// its contents, a `fn(*mut T)` (std's `box_free<T>`):
    /// `Callee::Fn` of its instance in a concrete body, `Callee::Generic(
    /// box_free, [T])` in a generic one. At most one entry per `T`.
    ///
    /// Drop elaboration uses it where the Box is dropped with its contents
    /// moved out: `_p = copy (_b.0)` (the Box's `ptr`, `*mut T`), then
    /// `_ = callee(move _p)`, after dropping whatever of `*_b` is still
    /// initialized (partial moves); with a drop flag where it may be
    /// either. Sema provides an entry for every such Box: one missing is an
    /// error (borrowck rejects), never a double drop. Mono clears it in an
    /// instance: instances aren't elaborated (the generic body was, and its
    /// box_free calls are ordinary calls mono substitutes).
    /// Cleared in instances; only generic and concrete bodies before
    /// elaboration carry it.
    pub box_frees: Vec<(TyId, Callee)>,
}

impl Body {
    pub fn local(&self, l: Local) -> &LocalDecl {
        &self.locals[l.0 as usize]
    }
    pub fn block(&self, b: Bb) -> &Block {
        &self.blocks[b.0 as usize]
    }
}
