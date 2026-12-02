//! The AST: one arena of plain vectors. Nodes refer to each other by
//! `u32` indexes ([`Idx`]), and a node's children of one kind are a
//! [`List`], a range in the vector for that kind. Nothing holds a
//! reference and no struct has a lifetime parameter (plan 6.2).
//!
//! Spans in the arena are [`Sp`] byte ranges without a file; an [`Item`]
//! records its file, and everything below an item (its header, and its
//! body when that is parsed) is in the same file.
//!
//! Literals keep only their kind and suffix; the value is read back from
//! the source text with the decoders in `lit.rs`.

use core::marker::PhantomData;
use core::num::NonZeroU32;
use core::ops::Index;

use alloc::vec::Vec;

use super::intern::Sym;
use super::token::Token;
use crate::diag::{FileId, Span};

/// An index of a node of type `T` in an [`Ast`]. `Option<Idx<T>>` is
/// four bytes.
pub struct Idx<T> {
    raw: NonZeroU32,
    _t: PhantomData<fn() -> T>,
}

impl<T> Idx<T> {
    pub fn new(i: usize) -> Idx<T> {
        Idx { raw: NonZeroU32::MIN.saturating_add(i as u32), _t: PhantomData }
    }
    pub fn index(self) -> usize {
        (self.raw.get() - 1) as usize
    }
}

impl<T> Clone for Idx<T> {
    fn clone(&self) -> Idx<T> {
        *self
    }
}
impl<T> Copy for Idx<T> {}
impl<T> PartialEq for Idx<T> {
    fn eq(&self, o: &Idx<T>) -> bool {
        self.raw == o.raw
    }
}
impl<T> Eq for Idx<T> {}
impl<T> core::hash::Hash for Idx<T> {
    fn hash<H: core::hash::Hasher>(&self, h: &mut H) {
        self.raw.hash(h)
    }
}
impl<T> core::fmt::Debug for Idx<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "#{}", self.index())
    }
}

/// A run of `len` elements of type `T` starting at `start` in the arena's
/// vector for `T`.
pub struct List<T> {
    pub start: u32,
    pub len: u32,
    _t: PhantomData<fn() -> T>,
}

impl<T> List<T> {
    pub const EMPTY: List<T> = List { start: 0, len: 0, _t: PhantomData };
    pub fn new(start: usize, len: usize) -> List<T> {
        List { start: start as u32, len: len as u32, _t: PhantomData }
    }
    pub fn is_empty(self) -> bool {
        self.len == 0
    }
    pub fn len(self) -> usize {
        self.len as usize
    }
}

impl<T> Clone for List<T> {
    fn clone(&self) -> List<T> {
        *self
    }
}
impl<T> Copy for List<T> {}
impl<T> PartialEq for List<T> {
    fn eq(&self, o: &List<T>) -> bool {
        self.start == o.start && self.len == o.len
    }
}
impl<T> Eq for List<T> {}
impl<T> core::fmt::Debug for List<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "[{}+{}]", self.start, self.len)
    }
}

/// A byte range [lo, hi) in the file of the enclosing item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub struct Sp {
    pub lo: u32,
    pub hi: u32,
}

impl Sp {
    pub fn to(self, o: Sp) -> Sp {
        Sp { lo: self.lo, hi: o.hi }
    }
    pub fn with_file(self, file: FileId) -> Span {
        Span { file, lo: self.lo, hi: self.hi }
    }
}

pub type ExprId = Idx<Expr>;
pub type PatId = Idx<Pat>;
pub type TyId = Idx<Ty>;
pub type StmtId = Idx<Stmt>;
pub type ItemId = Idx<Item>;
pub type BlockId = Idx<Block>;
pub type PathId = Idx<Path>;
pub type GenericArgsId = Idx<GenericArgs>;
pub type FnId = Idx<FnDecl>;
pub type ImplId = Idx<Impl>;
pub type TraitId = Idx<Trait>;
pub type TyAliasId = Idx<TyAlias>;
pub type UseTreeId = Idx<UseTree>;
pub type MacroId = Idx<MacCall>;
pub type ClosureId = Idx<Closure>;
pub type MethodCallId = Idx<MethodCall>;
pub type FnTyId = Idx<FnTy>;
pub type BodyId = Idx<Body>;
pub type MetaId = Idx<Meta>;
/// None means no parameters and no where clause: see [`Ast::generics`].
pub type GenericsId = Idx<Generics>;

// ---------------------------------------------------------------- literals

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LitKind {
    /// also `1f32`: an integer literal with a float suffix is a float
    Int,
    Float,
    Char,
    Byte,
    /// also raw strings (`r"..."`)
    Str,
    ByteStr,
    CStr,
    Bool(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suffix {
    None,
    U8,
    U16,
    U32,
    U64,
    U128,
    Usize,
    I8,
    I16,
    I32,
    I64,
    I128,
    Isize,
    F32,
    F64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lit {
    pub kind: LitKind,
    pub suffix: Suffix,
}

// ---------------------------------------------------------------- operators

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    BitXor,
    BitAnd,
    BitOr,
    Shl,
    Shr,
    Eq,
    Lt,
    Le,
    Ne,
    Ge,
    Gt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    Deref,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeLimits {
    /// `..`
    HalfOpen,
    /// `..=` (or the obsolete `...` in patterns)
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutability {
    Not,
    Mut,
}

// ---------------------------------------------------------------- expressions

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub sp: Sp,
}

/// A field name: `x.name` or `x.0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    Named(Sym),
    Index(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExprKind {
    Lit(Lit),
    /// also `self`, and unit structs and variants
    Path(PathId),
    Unary(UnOp, ExprId),
    /// `&e` / `&mut e`
    Ref(Mutability, ExprId),
    /// `&raw const e` / `&raw mut e`
    RawRef(Mutability, ExprId),
    Binary(BinOp, ExprId, ExprId),
    Assign(ExprId, ExprId),
    /// `a += b`: the op is `Add`
    AssignOp(BinOp, ExprId, ExprId),
    Cast(ExprId, TyId),
    Call(ExprId, List<ExprId>),
    MethodCall(MethodCallId),
    Field(ExprId, Member),
    Index(ExprId, ExprId),
    /// `e?`
    Try(ExprId),
    /// `e.await`
    Await(ExprId),
    Range(Option<ExprId>, Option<ExprId>, RangeLimits),
    /// a block, with an optional label (`'a: { ... }`)
    Block(BlockId, Option<Sym>),
    /// `if cond then else`; `else if` is an `If` in the else slot
    If(ExprId, BlockId, Option<ExprId>),
    /// `let pat = e` in an `if` or `while` condition (also let chains)
    Let(PatId, ExprId),
    Match(ExprId, List<Arm>),
    While(ExprId, BlockId, Option<Sym>),
    Loop(BlockId, Option<Sym>),
    For(PatId, ExprId, BlockId, Option<Sym>),
    Break(Option<Sym>, Option<ExprId>),
    Continue(Option<Sym>),
    Return(Option<ExprId>),
    Closure(ClosureId),
    /// `()` is the empty tuple
    Tuple(List<ExprId>),
    Array(List<ExprId>),
    /// `[e; n]`
    Repeat(ExprId, ExprId),
    /// `Path { fields, ..base }`
    Struct(PathId, List<FieldInit>, Option<ExprId>),
    /// kept so the printer and diagnostics see the source's parentheses
    Paren(ExprId),
    Macro(MacroId),
    /// stands for an expression that failed to parse
    Err,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MethodCall {
    pub recv: ExprId,
    pub name: Sym,
    pub name_sp: Sp,
    /// turbofish: `x.f::<T>()`
    pub args_generic: Option<GenericArgsId>,
    pub args: List<ExprId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldInit {
    pub attrs: List<Attr>,
    pub name: Member,
    pub expr: ExprId,
    /// `S { x }` (the expr is the path `x`)
    pub shorthand: bool,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    pub attrs: List<Attr>,
    pub pat: PatId,
    pub guard: Option<ExprId>,
    pub body: ExprId,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Closure {
    pub is_move: bool,
    pub params: List<ClosureParam>,
    pub ret: Option<TyId>,
    pub body: ExprId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosureParam {
    pub pat: PatId,
    pub ty: Option<TyId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Normal,
    Unsafe,
    /// `const { ... }`
    Const,
    /// `async { ... }` / `async move { ... }`
    Async,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    /// inner attributes (`#![allow(x)]` at the top of the block)
    pub attrs: List<Attr>,
    pub stmts: List<StmtId>,
    /// the final expression without a `;`
    pub tail: Option<ExprId>,
    pub sp: Sp,
}

// ---------------------------------------------------------------- statements

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub attrs: List<Attr>,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StmtKind {
    /// `let pat: ty = init else { ... };`
    Let(PatId, Option<TyId>, Option<ExprId>, Option<BlockId>),
    Item(ItemId),
    /// a block-like expression with no `;` that isn't the block's tail
    Expr(ExprId),
    /// `e;`
    Semi(ExprId),
    /// a lone `;`
    Empty,
    Err,
}

// ---------------------------------------------------------------- patterns

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pat {
    pub kind: PatKind,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PatKind {
    /// `_`
    Wild,
    /// `..` inside a tuple, tuple struct or slice pattern
    Rest,
    /// `ref mut name @ sub`. A lone identifier is always this, even when
    /// it names a unit struct, variant or const: resolution decides.
    Ident { by_ref: bool, mutbl: Mutability, name: Sym, sub: Option<PatId> },
    /// a literal or a negated literal (an `Expr`)
    Lit(ExprId),
    /// `a..=b`, `a..`, `..=b`; the ends are literals or paths
    Range(Option<ExprId>, Option<ExprId>, RangeLimits),
    Path(PathId),
    TupleStruct(PathId, List<PatId>),
    /// `Path { fields, .. }`: the bool is the `..`
    Struct(PathId, List<FieldPat>, bool),
    Tuple(List<PatId>),
    Slice(List<PatId>),
    Ref(Mutability, PatId),
    Or(List<PatId>),
    Paren(PatId),
    Macro(MacroId),
    Err,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldPat {
    pub name: Member,
    pub pat: PatId,
    /// `S { x }`, `S { ref mut x }` (the pat is the binding)
    pub shorthand: bool,
    pub sp: Sp,
}

// ---------------------------------------------------------------- types

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ty {
    pub kind: TyKind,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TyKind {
    Path(PathId),
    /// `&'a mut T`
    Ref(Option<Sym>, Mutability, TyId),
    /// `*const T` / `*mut T`
    Ptr(Mutability, TyId),
    Slice(TyId),
    Array(TyId, ExprId),
    /// `()` is the empty tuple
    Tuple(List<TyId>),
    Never,
    /// `_`
    Infer,
    Fn(FnTyId),
    /// `dyn A + B`
    TraitObject(List<Bound>),
    /// `impl A + B`
    ImplTrait(List<Bound>),
    Paren(TyId),
    Macro(MacroId),
    Err,
}

/// `for<'a> unsafe extern "C" fn(A, B, ...) -> R`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FnTy {
    pub hr: List<GenericParam>,
    pub is_unsafe: bool,
    /// None: no `extern`; `extern` alone is `"C"`
    pub abi: Option<Sym>,
    pub params: List<TyId>,
    pub variadic: bool,
    pub ret: Option<TyId>,
}

// ---------------------------------------------------------------- paths

/// `a::b::<T>::c`, or `<T as Trait>::c` (qself `T`, and the first `qpos`
/// segments are the trait's). A path has no span of its own: the type,
/// expression or pattern around it has one, and so does each segment
/// ([`Ast::path_sp`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    pub segs: List<PathSeg>,
    pub qself: Option<TyId>,
    pub qpos: u16,
    /// a leading `::`
    pub global: bool,
}

/// `self`, `Self`, `super` and `crate` are segments too, with the
/// symbols `sym::SELF_LOWER` and so on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathSeg {
    pub name: Sym,
    pub args: Option<GenericArgsId>,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GenericArgs {
    /// `<'a, T, 3, Item = U, Item: Bound>`
    Angle(List<GenericArg>),
    /// `Fn(A, B) -> C`
    Paren(List<TyId>, Option<TyId>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GenericArg {
    Lifetime(Sym),
    /// also a bare identifier that names a const: resolution decides
    Type(TyId),
    /// a literal, `-literal` or `{ block }`
    Const(ExprId),
    /// `Item = T`
    Binding(Sym, TyId),
    /// `Item: Bound`
    Constraint(Sym, List<Bound>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bound {
    /// `for<'a> ?Trait` (the bool is the `?`)
    Trait(List<GenericParam>, bool, PathId),
    Lifetime(Sym),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Generics {
    pub params: List<GenericParam>,
    pub preds: List<WherePred>,
}

impl Generics {
    pub const EMPTY: Generics = Generics { params: List::EMPTY, preds: List::EMPTY };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GenericParam {
    pub name: Sym,
    pub kind: GenericParamKind,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GenericParamKind {
    /// `'a: 'b + 'c` (the bounds are `Bound::Lifetime`)
    Lifetime(List<Bound>),
    /// `T: Bounds = Default`
    Type(List<Bound>, Option<TyId>),
    /// `const N: usize = 3`
    Const(TyId, Option<ExprId>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WherePred {
    /// `for<'a> Ty: Bounds`
    Bound(List<GenericParam>, TyId, List<Bound>, Sp),
    /// `'a: 'b`
    Lifetime(Sym, List<Bound>, Sp),
}

// ---------------------------------------------------------------- items

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    /// None for `impl`, `use`, `extern` blocks and macro calls (but
    /// `macro_rules! name` has its name)
    pub name: Option<Sym>,
    pub vis: Vis,
    /// outer and inner attributes, in source order
    pub attrs: List<Attr>,
    pub file: FileId,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Vis {
    Inherited,
    Pub,
    /// `pub(crate)`
    Crate,
    /// `pub(super)`
    Super,
    /// `pub(self)`
    SelfMod,
    /// `pub(in path)`
    In(PathId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ItemKind {
    Fn(FnId),
    Struct(Option<GenericsId>, VariantData),
    Union(Option<GenericsId>, VariantData),
    Enum(Option<GenericsId>, List<Variant>),
    Trait(TraitId),
    Impl(ImplId),
    /// `type X<G>: Bounds = Ty;` (bounds only in traits, `= Ty` optional
    /// only in traits)
    TypeAlias(TyAliasId),
    /// `const NAME: Ty = value;` (no value in traits)
    Const(TyId, Option<BodyId>),
    Static(Mutability, TyId, Option<BodyId>),
    /// `mod x;` is None (the driver loads the file); `mod x { ... }` is Some
    Mod(Option<List<ItemId>>),
    Use(UseTreeId),
    /// `extern crate name as rename;`
    ExternCrate(Option<Sym>),
    /// `extern "abi" { items }`
    ForeignMod(Option<Sym>, List<ItemId>),
    /// `name!(...)`, and `macro_rules! name { ... }` (the item has the name)
    Macro(MacroId),
    Err,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FnQuals {
    pub is_const: bool,
    pub is_async: bool,
    pub is_unsafe: bool,
    /// None: no `extern`; `extern` alone is `"C"`
    pub abi: Option<Sym>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FnDecl {
    pub quals: FnQuals,
    pub generics: Option<GenericsId>,
    pub self_param: Option<SelfParam>,
    pub params: List<Param>,
    /// a trailing `...` (foreign functions)
    pub variadic: bool,
    pub ret: Option<TyId>,
    /// None: `;` instead of a body
    pub body: Option<BodyId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelfParam {
    pub kind: SelfKind,
    /// `mut self`
    pub mutbl: Mutability,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelfKind {
    /// `self`
    Value,
    /// `&'a mut self`
    Ref(Option<Sym>, Mutability),
    /// `self: Ty`
    Explicit(TyId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Param {
    pub attrs: List<Attr>,
    pub pat: PatId,
    pub ty: TyId,
}

/// A function body or a const/static initializer. The item-header pass
/// leaves it `Lazy` (its byte span, a block for functions and an
/// expression for consts); `parse_body` turns it into an expression.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    Lazy(Sp),
    Parsed(ExprId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VariantData {
    Unit,
    Tuple(List<FieldDef>),
    Named(List<FieldDef>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldDef {
    pub attrs: List<Attr>,
    pub vis: Vis,
    /// None in a tuple struct
    pub name: Option<Sym>,
    pub ty: TyId,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Variant {
    pub attrs: List<Attr>,
    pub name: Sym,
    pub data: VariantData,
    /// `= expr`
    pub disc: Option<ExprId>,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trait {
    pub is_unsafe: bool,
    pub is_auto: bool,
    pub generics: Option<GenericsId>,
    pub supertraits: List<Bound>,
    pub items: List<ItemId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impl {
    pub is_unsafe: bool,
    /// `impl !Trait for X`
    pub negative: bool,
    pub generics: Option<GenericsId>,
    pub trait_ref: Option<PathId>,
    pub self_ty: TyId,
    pub items: List<ItemId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TyAlias {
    pub generics: Option<GenericsId>,
    pub bounds: List<Bound>,
    pub ty: Option<TyId>,
}

/// `prefix::{...}`, `prefix::*`, `prefix as rename`. `use a::b;` is
/// `Simple` with the prefix `a::b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UseTree {
    pub prefix: PathId,
    pub kind: UseKind,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UseKind {
    /// `as name` (`as _` is `sym::UNDERSCORE`)
    Simple(Option<Sym>),
    Glob,
    Nested(List<UseTreeId>),
}

// ---------------------------------------------------------------- attributes and macros

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attr {
    /// `#![...]` or `//!`
    pub inner: bool,
    pub kind: AttrKind,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttrKind {
    /// doc comments; the span is the comment, markers included (one
    /// attribute for a run of consecutive `///` or `//!` lines)
    Doc,
    /// `#[path args]`. `meta` is the attribute parsed as a meta item
    /// (`derive(Debug, Clone)`, `cfg(not(test))`, `repr(C)`,
    /// `path = "x"`) when its tokens have that form.
    Normal { path: PathId, args: AttrArgs, meta: Option<MetaId> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttrArgs {
    Empty,
    /// `(tokens)`, `[tokens]` or `{tokens}`
    Delim(Delim, List<Token>),
    /// `= expr`
    Eq(ExprId),
}

/// A meta item: `name`, `name = lit`, `name(meta, ...)`, or a bare
/// literal inside a list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meta {
    Word(PathId),
    NameValue(PathId, ExprId),
    List(PathId, List<MetaId>),
    Lit(ExprId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delim {
    Paren,
    Bracket,
    Brace,
}

/// `path!(tokens)`. The tokens are kept for every macro (without the outer
/// delimiters); the built-ins `rsc` implements also get `args`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacCall {
    pub path: PathId,
    pub delim: Delim,
    pub tokens: List<Token>,
    pub args: MacArgs,
    pub sp: Sp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MacArgs {
    /// not a built-in macro: only the tokens
    Tokens,
    /// `vec![a, b, c]`
    Exprs(List<ExprId>),
    /// `vec![e; n]`
    Repeat(ExprId, ExprId),
    /// The format family. `pre` are the arguments before the format string:
    /// the destination of `write!`, the condition of `assert!`, the two
    /// operands of `assert_eq!`. `fmt` is the string literal (an
    /// `ExprKind::Lit`), absent in `println!()` or `assert!(c)`.
    Format { pre: List<ExprId>, fmt: Option<ExprId>, args: List<FmtArg> },
    /// `matches!(e, pat if guard)`
    Matches(ExprId, PatId, Option<ExprId>),
}

/// One argument after a format string: `e` or `name = e`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FmtArg {
    pub name: Option<Sym>,
    pub expr: ExprId,
}

// ---------------------------------------------------------------- the arena

#[derive(Default)]
pub struct Ast {
    pub exprs: Vec<Expr>,
    pub pats: Vec<Pat>,
    pub tys: Vec<Ty>,
    pub stmts: Vec<Stmt>,
    pub items: Vec<Item>,
    pub blocks: Vec<Block>,
    pub paths: Vec<Path>,
    pub generic_args: Vec<GenericArgs>,
    pub fns: Vec<FnDecl>,
    pub impls: Vec<Impl>,
    pub traits: Vec<Trait>,
    pub ty_aliases: Vec<TyAlias>,
    pub use_trees: Vec<UseTree>,
    pub macros: Vec<MacCall>,
    pub closures: Vec<Closure>,
    pub method_calls: Vec<MethodCall>,
    pub fn_tys: Vec<FnTy>,
    pub bodies: Vec<Body>,
    pub metas: Vec<Meta>,
    pub generics: Vec<Generics>,
    // list element storage
    pub expr_lists: Vec<ExprId>,
    pub pat_lists: Vec<PatId>,
    pub ty_lists: Vec<TyId>,
    pub stmt_lists: Vec<StmtId>,
    pub item_lists: Vec<ItemId>,
    pub use_tree_lists: Vec<UseTreeId>,
    pub meta_lists: Vec<MetaId>,
    pub arms: Vec<Arm>,
    pub field_inits: Vec<FieldInit>,
    pub field_pats: Vec<FieldPat>,
    pub closure_params: Vec<ClosureParam>,
    pub path_segs: Vec<PathSeg>,
    pub generic_arg_lists: Vec<GenericArg>,
    pub bounds: Vec<Bound>,
    pub generic_params: Vec<GenericParam>,
    pub where_preds: Vec<WherePred>,
    pub params: Vec<Param>,
    pub field_defs: Vec<FieldDef>,
    pub variants: Vec<Variant>,
    pub attrs: Vec<Attr>,
    pub fmt_args: Vec<FmtArg>,
    pub tokens: Vec<Token>,
    /// Outer attributes on an expression (`#[a] e`, a block's tail
    /// `#[cfg(x)] g()`): rare, so kept beside the expression, not in it.
    pub expr_attrs: Vec<(ExprId, List<Attr>)>,
    /// Keep cfg'd-out items and statements (G83): `parse_file`'s parses,
    /// which print the source back; sema's strip them.
    pub keep_cfg: bool,
}

/// The vector of an [`Ast`] that holds values of type `T`, so that
/// `ast[id]`, `ast.list(l)` and the parser's list building are generic.
pub trait Store<T> {
    fn vec(&self) -> &Vec<T>;
    fn vec_mut(&mut self) -> &mut Vec<T>;
}

impl<T> Index<Idx<T>> for Ast
where
    Ast: Store<T>,
{
    type Output = T;
    fn index(&self, i: Idx<T>) -> &T {
        &self.vec()[i.index()]
    }
}

impl Ast {
    pub fn new() -> Ast {
        Ast::default()
    }

    pub fn list<T>(&self, l: List<T>) -> &[T]
    where
        Ast: Store<T>,
    {
        &self.vec()[l.start as usize..(l.start + l.len) as usize]
    }

    pub fn push<T>(&mut self, x: T) -> Idx<T>
    where
        Ast: Store<T>,
    {
        let v = self.vec_mut();
        v.push(x);
        Idx::new(v.len() - 1)
    }

    /// The generics of an item (empty for None).
    pub fn generics(&self, g: Option<GenericsId>) -> Generics {
        match g {
            Some(g) => self.generics[g.index()],
            None => Generics::EMPTY,
        }
    }

    /// A path's span, from its first segment to its last.
    pub fn path_sp(&self, p: PathId) -> Sp {
        let segs = self.list(self[p].segs);
        match (segs.first(), segs.last()) {
            (Some(a), Some(b)) => a.sp.to(b.sp),
            _ => Sp::default(),
        }
    }

    pub fn get_mut<T>(&mut self, i: Idx<T>) -> &mut T
    where
        Ast: Store<T>,
    {
        &mut self.vec_mut()[i.index()]
    }

    /// Element counts and bytes (len × size, not capacity) of every vector:
    /// `(nodes, bytes)`. Nodes counts the main node kinds (expressions,
    /// patterns, types, statements, items, blocks, paths); bytes counts
    /// everything.
    pub fn footprint(&self) -> (usize, usize) {
        use core::mem::size_of;
        let nodes = self.exprs.len()
            + self.pats.len()
            + self.tys.len()
            + self.stmts.len()
            + self.items.len()
            + self.blocks.len()
            + self.paths.len();
        let bytes = self.exprs.len() * size_of::<Expr>()
            + self.pats.len() * size_of::<Pat>()
            + self.tys.len() * size_of::<Ty>()
            + self.stmts.len() * size_of::<Stmt>()
            + self.items.len() * size_of::<Item>()
            + self.blocks.len() * size_of::<Block>()
            + self.paths.len() * size_of::<Path>()
            + self.generic_args.len() * size_of::<GenericArgs>()
            + self.fns.len() * size_of::<FnDecl>()
            + self.impls.len() * size_of::<Impl>()
            + self.traits.len() * size_of::<Trait>()
            + self.ty_aliases.len() * size_of::<TyAlias>()
            + self.use_trees.len() * size_of::<UseTree>()
            + self.macros.len() * size_of::<MacCall>()
            + self.closures.len() * size_of::<Closure>()
            + self.method_calls.len() * size_of::<MethodCall>()
            + self.fn_tys.len() * size_of::<FnTy>()
            + self.bodies.len() * size_of::<Body>()
            + self.metas.len() * size_of::<Meta>()
            + self.generics.len() * size_of::<Generics>()
            + 4 * (self.expr_lists.len()
                + self.pat_lists.len()
                + self.ty_lists.len()
                + self.stmt_lists.len()
                + self.item_lists.len()
                + self.use_tree_lists.len()
                + self.meta_lists.len())
            + self.arms.len() * size_of::<Arm>()
            + self.field_inits.len() * size_of::<FieldInit>()
            + self.field_pats.len() * size_of::<FieldPat>()
            + self.closure_params.len() * size_of::<ClosureParam>()
            + self.path_segs.len() * size_of::<PathSeg>()
            + self.generic_arg_lists.len() * size_of::<GenericArg>()
            + self.bounds.len() * size_of::<Bound>()
            + self.generic_params.len() * size_of::<GenericParam>()
            + self.where_preds.len() * size_of::<WherePred>()
            + self.params.len() * size_of::<Param>()
            + self.field_defs.len() * size_of::<FieldDef>()
            + self.variants.len() * size_of::<Variant>()
            + self.attrs.len() * size_of::<Attr>()
            + self.fmt_args.len() * size_of::<FmtArg>()
            + self.tokens.len() * size_of::<Token>()
            + self.expr_attrs.len() * size_of::<(ExprId, List<Attr>)>();
        (nodes, bytes)
    }

    /// Appends the length of every vector to `out` (a mark that
    /// [`Ast::truncate`] returns to).
    pub fn lens(&self, out: &mut Vec<u32>) {
        out.push(self.exprs.len() as u32);
        out.push(self.pats.len() as u32);
        out.push(self.tys.len() as u32);
        out.push(self.stmts.len() as u32);
        out.push(self.items.len() as u32);
        out.push(self.blocks.len() as u32);
        out.push(self.paths.len() as u32);
        out.push(self.generic_args.len() as u32);
        out.push(self.fns.len() as u32);
        out.push(self.impls.len() as u32);
        out.push(self.traits.len() as u32);
        out.push(self.ty_aliases.len() as u32);
        out.push(self.use_trees.len() as u32);
        out.push(self.macros.len() as u32);
        out.push(self.closures.len() as u32);
        out.push(self.method_calls.len() as u32);
        out.push(self.fn_tys.len() as u32);
        out.push(self.bodies.len() as u32);
        out.push(self.metas.len() as u32);
        out.push(self.generics.len() as u32);
        out.push(self.expr_lists.len() as u32);
        out.push(self.pat_lists.len() as u32);
        out.push(self.ty_lists.len() as u32);
        out.push(self.stmt_lists.len() as u32);
        out.push(self.item_lists.len() as u32);
        out.push(self.use_tree_lists.len() as u32);
        out.push(self.meta_lists.len() as u32);
        out.push(self.arms.len() as u32);
        out.push(self.field_inits.len() as u32);
        out.push(self.field_pats.len() as u32);
        out.push(self.closure_params.len() as u32);
        out.push(self.path_segs.len() as u32);
        out.push(self.generic_arg_lists.len() as u32);
        out.push(self.bounds.len() as u32);
        out.push(self.generic_params.len() as u32);
        out.push(self.where_preds.len() as u32);
        out.push(self.params.len() as u32);
        out.push(self.field_defs.len() as u32);
        out.push(self.variants.len() as u32);
        out.push(self.attrs.len() as u32);
        out.push(self.fmt_args.len() as u32);
        out.push(self.tokens.len() as u32);
        out.push(self.expr_attrs.len() as u32);
    }

    /// Truncates every vector to the lengths [`Ast::lens`] recorded.
    pub fn truncate(&mut self, l: &[u32]) {
        self.exprs.truncate(l[0] as usize);
        self.pats.truncate(l[1] as usize);
        self.tys.truncate(l[2] as usize);
        self.stmts.truncate(l[3] as usize);
        self.items.truncate(l[4] as usize);
        self.blocks.truncate(l[5] as usize);
        self.paths.truncate(l[6] as usize);
        self.generic_args.truncate(l[7] as usize);
        self.fns.truncate(l[8] as usize);
        self.impls.truncate(l[9] as usize);
        self.traits.truncate(l[10] as usize);
        self.ty_aliases.truncate(l[11] as usize);
        self.use_trees.truncate(l[12] as usize);
        self.macros.truncate(l[13] as usize);
        self.closures.truncate(l[14] as usize);
        self.method_calls.truncate(l[15] as usize);
        self.fn_tys.truncate(l[16] as usize);
        self.bodies.truncate(l[17] as usize);
        self.metas.truncate(l[18] as usize);
        self.generics.truncate(l[19] as usize);
        self.expr_lists.truncate(l[20] as usize);
        self.pat_lists.truncate(l[21] as usize);
        self.ty_lists.truncate(l[22] as usize);
        self.stmt_lists.truncate(l[23] as usize);
        self.item_lists.truncate(l[24] as usize);
        self.use_tree_lists.truncate(l[25] as usize);
        self.meta_lists.truncate(l[26] as usize);
        self.arms.truncate(l[27] as usize);
        self.field_inits.truncate(l[28] as usize);
        self.field_pats.truncate(l[29] as usize);
        self.closure_params.truncate(l[30] as usize);
        self.path_segs.truncate(l[31] as usize);
        self.generic_arg_lists.truncate(l[32] as usize);
        self.bounds.truncate(l[33] as usize);
        self.generic_params.truncate(l[34] as usize);
        self.where_preds.truncate(l[35] as usize);
        self.params.truncate(l[36] as usize);
        self.field_defs.truncate(l[37] as usize);
        self.variants.truncate(l[38] as usize);
        self.attrs.truncate(l[39] as usize);
        self.fmt_args.truncate(l[40] as usize);
        self.tokens.truncate(l[41] as usize);
        self.expr_attrs.truncate(l[42] as usize);
    }

    pub const VECS: usize = 43;

    /// Empties every vector, keeping the allocations (the per-body arena is
    /// reset between bodies, plan 4.1).
    pub fn clear(&mut self) {
        self.exprs.clear();
        self.pats.clear();
        self.tys.clear();
        self.stmts.clear();
        self.items.clear();
        self.blocks.clear();
        self.paths.clear();
        self.generic_args.clear();
        self.fns.clear();
        self.impls.clear();
        self.traits.clear();
        self.ty_aliases.clear();
        self.use_trees.clear();
        self.macros.clear();
        self.closures.clear();
        self.method_calls.clear();
        self.fn_tys.clear();
        self.bodies.clear();
        self.metas.clear();
        self.generics.clear();
        self.expr_lists.clear();
        self.pat_lists.clear();
        self.ty_lists.clear();
        self.stmt_lists.clear();
        self.item_lists.clear();
        self.use_tree_lists.clear();
        self.meta_lists.clear();
        self.arms.clear();
        self.field_inits.clear();
        self.field_pats.clear();
        self.closure_params.clear();
        self.path_segs.clear();
        self.generic_arg_lists.clear();
        self.bounds.clear();
        self.generic_params.clear();
        self.where_preds.clear();
        self.params.clear();
        self.field_defs.clear();
        self.variants.clear();
        self.attrs.clear();
        self.fmt_args.clear();
        self.tokens.clear();
        self.expr_attrs.clear();
    }
}

// One `Store` impl per vector (written out: no macro_rules in rsc, plan 6.2).

impl Store<Expr> for Ast {
    fn vec(&self) -> &Vec<Expr> {
        &self.exprs
    }
    fn vec_mut(&mut self) -> &mut Vec<Expr> {
        &mut self.exprs
    }
}

impl Store<Pat> for Ast {
    fn vec(&self) -> &Vec<Pat> {
        &self.pats
    }
    fn vec_mut(&mut self) -> &mut Vec<Pat> {
        &mut self.pats
    }
}

impl Store<Ty> for Ast {
    fn vec(&self) -> &Vec<Ty> {
        &self.tys
    }
    fn vec_mut(&mut self) -> &mut Vec<Ty> {
        &mut self.tys
    }
}

impl Store<Stmt> for Ast {
    fn vec(&self) -> &Vec<Stmt> {
        &self.stmts
    }
    fn vec_mut(&mut self) -> &mut Vec<Stmt> {
        &mut self.stmts
    }
}

impl Store<Item> for Ast {
    fn vec(&self) -> &Vec<Item> {
        &self.items
    }
    fn vec_mut(&mut self) -> &mut Vec<Item> {
        &mut self.items
    }
}

impl Store<Block> for Ast {
    fn vec(&self) -> &Vec<Block> {
        &self.blocks
    }
    fn vec_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }
}

impl Store<Path> for Ast {
    fn vec(&self) -> &Vec<Path> {
        &self.paths
    }
    fn vec_mut(&mut self) -> &mut Vec<Path> {
        &mut self.paths
    }
}

impl Store<GenericArgs> for Ast {
    fn vec(&self) -> &Vec<GenericArgs> {
        &self.generic_args
    }
    fn vec_mut(&mut self) -> &mut Vec<GenericArgs> {
        &mut self.generic_args
    }
}

impl Store<FnDecl> for Ast {
    fn vec(&self) -> &Vec<FnDecl> {
        &self.fns
    }
    fn vec_mut(&mut self) -> &mut Vec<FnDecl> {
        &mut self.fns
    }
}

impl Store<Impl> for Ast {
    fn vec(&self) -> &Vec<Impl> {
        &self.impls
    }
    fn vec_mut(&mut self) -> &mut Vec<Impl> {
        &mut self.impls
    }
}

impl Store<Trait> for Ast {
    fn vec(&self) -> &Vec<Trait> {
        &self.traits
    }
    fn vec_mut(&mut self) -> &mut Vec<Trait> {
        &mut self.traits
    }
}

impl Store<TyAlias> for Ast {
    fn vec(&self) -> &Vec<TyAlias> {
        &self.ty_aliases
    }
    fn vec_mut(&mut self) -> &mut Vec<TyAlias> {
        &mut self.ty_aliases
    }
}

impl Store<UseTree> for Ast {
    fn vec(&self) -> &Vec<UseTree> {
        &self.use_trees
    }
    fn vec_mut(&mut self) -> &mut Vec<UseTree> {
        &mut self.use_trees
    }
}

impl Store<MacCall> for Ast {
    fn vec(&self) -> &Vec<MacCall> {
        &self.macros
    }
    fn vec_mut(&mut self) -> &mut Vec<MacCall> {
        &mut self.macros
    }
}

impl Store<Closure> for Ast {
    fn vec(&self) -> &Vec<Closure> {
        &self.closures
    }
    fn vec_mut(&mut self) -> &mut Vec<Closure> {
        &mut self.closures
    }
}

impl Store<MethodCall> for Ast {
    fn vec(&self) -> &Vec<MethodCall> {
        &self.method_calls
    }
    fn vec_mut(&mut self) -> &mut Vec<MethodCall> {
        &mut self.method_calls
    }
}

impl Store<FnTy> for Ast {
    fn vec(&self) -> &Vec<FnTy> {
        &self.fn_tys
    }
    fn vec_mut(&mut self) -> &mut Vec<FnTy> {
        &mut self.fn_tys
    }
}

impl Store<Body> for Ast {
    fn vec(&self) -> &Vec<Body> {
        &self.bodies
    }
    fn vec_mut(&mut self) -> &mut Vec<Body> {
        &mut self.bodies
    }
}

impl Store<Meta> for Ast {
    fn vec(&self) -> &Vec<Meta> {
        &self.metas
    }
    fn vec_mut(&mut self) -> &mut Vec<Meta> {
        &mut self.metas
    }
}

impl Store<Generics> for Ast {
    fn vec(&self) -> &Vec<Generics> {
        &self.generics
    }
    fn vec_mut(&mut self) -> &mut Vec<Generics> {
        &mut self.generics
    }
}

impl Store<ExprId> for Ast {
    fn vec(&self) -> &Vec<ExprId> {
        &self.expr_lists
    }
    fn vec_mut(&mut self) -> &mut Vec<ExprId> {
        &mut self.expr_lists
    }
}

impl Store<PatId> for Ast {
    fn vec(&self) -> &Vec<PatId> {
        &self.pat_lists
    }
    fn vec_mut(&mut self) -> &mut Vec<PatId> {
        &mut self.pat_lists
    }
}

impl Store<TyId> for Ast {
    fn vec(&self) -> &Vec<TyId> {
        &self.ty_lists
    }
    fn vec_mut(&mut self) -> &mut Vec<TyId> {
        &mut self.ty_lists
    }
}

impl Store<StmtId> for Ast {
    fn vec(&self) -> &Vec<StmtId> {
        &self.stmt_lists
    }
    fn vec_mut(&mut self) -> &mut Vec<StmtId> {
        &mut self.stmt_lists
    }
}

impl Store<ItemId> for Ast {
    fn vec(&self) -> &Vec<ItemId> {
        &self.item_lists
    }
    fn vec_mut(&mut self) -> &mut Vec<ItemId> {
        &mut self.item_lists
    }
}

impl Store<UseTreeId> for Ast {
    fn vec(&self) -> &Vec<UseTreeId> {
        &self.use_tree_lists
    }
    fn vec_mut(&mut self) -> &mut Vec<UseTreeId> {
        &mut self.use_tree_lists
    }
}

impl Store<MetaId> for Ast {
    fn vec(&self) -> &Vec<MetaId> {
        &self.meta_lists
    }
    fn vec_mut(&mut self) -> &mut Vec<MetaId> {
        &mut self.meta_lists
    }
}

impl Store<Arm> for Ast {
    fn vec(&self) -> &Vec<Arm> {
        &self.arms
    }
    fn vec_mut(&mut self) -> &mut Vec<Arm> {
        &mut self.arms
    }
}

impl Store<FieldInit> for Ast {
    fn vec(&self) -> &Vec<FieldInit> {
        &self.field_inits
    }
    fn vec_mut(&mut self) -> &mut Vec<FieldInit> {
        &mut self.field_inits
    }
}

impl Store<FieldPat> for Ast {
    fn vec(&self) -> &Vec<FieldPat> {
        &self.field_pats
    }
    fn vec_mut(&mut self) -> &mut Vec<FieldPat> {
        &mut self.field_pats
    }
}

impl Store<ClosureParam> for Ast {
    fn vec(&self) -> &Vec<ClosureParam> {
        &self.closure_params
    }
    fn vec_mut(&mut self) -> &mut Vec<ClosureParam> {
        &mut self.closure_params
    }
}

impl Store<PathSeg> for Ast {
    fn vec(&self) -> &Vec<PathSeg> {
        &self.path_segs
    }
    fn vec_mut(&mut self) -> &mut Vec<PathSeg> {
        &mut self.path_segs
    }
}

impl Store<GenericArg> for Ast {
    fn vec(&self) -> &Vec<GenericArg> {
        &self.generic_arg_lists
    }
    fn vec_mut(&mut self) -> &mut Vec<GenericArg> {
        &mut self.generic_arg_lists
    }
}

impl Store<Bound> for Ast {
    fn vec(&self) -> &Vec<Bound> {
        &self.bounds
    }
    fn vec_mut(&mut self) -> &mut Vec<Bound> {
        &mut self.bounds
    }
}

impl Store<GenericParam> for Ast {
    fn vec(&self) -> &Vec<GenericParam> {
        &self.generic_params
    }
    fn vec_mut(&mut self) -> &mut Vec<GenericParam> {
        &mut self.generic_params
    }
}

impl Store<WherePred> for Ast {
    fn vec(&self) -> &Vec<WherePred> {
        &self.where_preds
    }
    fn vec_mut(&mut self) -> &mut Vec<WherePred> {
        &mut self.where_preds
    }
}

impl Store<Param> for Ast {
    fn vec(&self) -> &Vec<Param> {
        &self.params
    }
    fn vec_mut(&mut self) -> &mut Vec<Param> {
        &mut self.params
    }
}

impl Store<FieldDef> for Ast {
    fn vec(&self) -> &Vec<FieldDef> {
        &self.field_defs
    }
    fn vec_mut(&mut self) -> &mut Vec<FieldDef> {
        &mut self.field_defs
    }
}

impl Store<Variant> for Ast {
    fn vec(&self) -> &Vec<Variant> {
        &self.variants
    }
    fn vec_mut(&mut self) -> &mut Vec<Variant> {
        &mut self.variants
    }
}

impl Store<Attr> for Ast {
    fn vec(&self) -> &Vec<Attr> {
        &self.attrs
    }
    fn vec_mut(&mut self) -> &mut Vec<Attr> {
        &mut self.attrs
    }
}

impl Store<FmtArg> for Ast {
    fn vec(&self) -> &Vec<FmtArg> {
        &self.fmt_args
    }
    fn vec_mut(&mut self) -> &mut Vec<FmtArg> {
        &mut self.fmt_args
    }
}

impl Store<Token> for Ast {
    fn vec(&self) -> &Vec<Token> {
        &self.tokens
    }
    fn vec_mut(&mut self) -> &mut Vec<Token> {
        &mut self.tokens
    }
}
