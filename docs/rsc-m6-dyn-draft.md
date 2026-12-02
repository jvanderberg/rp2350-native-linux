# rsc M6: contract 3.4 `dyn Trait` (frozen 2026-11-29)

Plan section 3.4, frozen. S drafted it (25480c6); the coordinator reviewed
it and C checked the codegen side. It takes C's docs/rsc-m6-dyn-codegen.md
section 2 as given (the IR shapes C asked for) and adds the sema, mono and
borrowck sides. Changes at the freeze, beyond S's draft:

- a fn item unsized to `dyn Fn*` goes through a DynShim (like a closure's);
- std's `Error` trait, with `Box<dyn Error>` and `?` through
  `From<E: Error>` (so std uses dyn: 3.4.10);
- `where Self: Sized` on Iterator's adapter methods (so `dyn Iterator` is
  object safe);
- B's three conditions: a dyn's arguments give no region slots;
  `Callee::Virtual(k, decl)` carries the method's declaration for
  borrowck; defaults are applied in `let` ascriptions;
- C's: 3.4.5's vtables are local per object, 3.4.10's std tags, and four
  more tests in 3.4.12.

## 3.4.1 The type

- `TyKind::Dyn(u32, Vec<TyId>)`: the principal trait's id and its full
  argument list in that trait's own layout (sema's `TraitInfo::generics`):
  the declared parameters, then its associated types, its supertraits'
  inherited ones included. `dyn Iterator<Item = u8>` is
  `Dyn(Iterator, [u8])`. `dyn Fn(i32) -> i32` is `Dyn(Fn, [(i32,), i32])`,
  as the sugar is written today for bounds.
- Every associated type must be given (E0191, "the value of the
  associated type `Item` in `Iterator` must be specified"). A `= Self`
  default parameter is E0393 when not written, as rustc does.
- `dyn A + B`, a second non-auto trait: E0225. `+ Send`, `+ Sync`, `+
  Unpin` and `+ 'a` are accepted and dropped: rsc has no auto traits, and
  borrowck takes the object lifetime from 3.4.8.
- `dyn Trait` is unsized, like `str` and `[T]`: codegen's
  `Class::Unsized`. A local, a field, an argument or a return of type
  `dyn Trait` is E0277 ("the size for values of type `dyn Tr` cannot be
  known"). It appears only behind `&`, `&mut`, `*const`, `*mut` and Box.
  Those pointers are C's `Pair`: data, then vtable.
- Bare `Trait` in a type position (2015 style) is "unsupported".
  `impl Trait for dyn Other` is supported (amended 2026-11-30, G133): for
  a dyn self type, selection and mono consult the impls as well as the
  vtable, and an impl whose self type is exactly that dyn wins over a
  blanket impl over a bare parameter (rsc doesn't track `Sized`, so a lone
  blanket accepted for a dyn is a missed error). Inherent `impl dyn Other
  { .. }` stays "unsupported".
- Printing is `dyn Tr`, without the arguments (amended at S's 3.4 trim,
  2026-11-29: diagnostics text only; rustc prints `dyn Tr<A, Item = B>`).
  `dyn 'a` alone (E0224) is not diagnosed: a missed error.

## 3.4.2 Object safety (E0038)

A trait can be a `dyn` only when all of these hold, rustc's rules
restricted to what rsc has:
- no supertrait is `Sized` (an explicit `trait T: Sized`). Not checked
  in M6 (amended at S's 3.4 trim, 2026-11-29): a missed error, listed in
  the README;
- every method either has a `where Self: Sized` bound, or:
  - has a receiver: `&self`, `&mut self`, `self`, or `self: Box<Self>`;
  - has no type parameters of its own (lifetimes are fine);
  - doesn't mention `Self` outside the receiver (arguments, return);
- there are no associated consts, and no associated fns without `self`
  unless they are `where Self: Sized`.

Otherwise it's E0038, "the trait `Tr` cannot be made into an object",
reported where the `dyn` type is written. A by-value `self` method is
allowed in the trait, as in rustc. Calling it on a `dyn` is E0161 in
rustc; rsc says "unsupported" for it in M6 (3.4.6). A `self: Box<Self>`
method is a virtual call (G139, 2026-11-30).

## 3.4.3 The vtable and its method order

- The layout is plan 3.4's: `{drop, size, align, m0, m1, …}`, four bytes
  each, in `.rodata`.
- The methods are the trait's methods and all its supertraits', in the
  order of sema's `bound_closure` over the trait (each trait once), each
  trait's methods in declaration order. Amended at S's 3.4 trim
  (2026-11-29): this replaced a depth-first walk (rustc's order) to share
  code. The order is internal: vtables are local per object (3.4.5), and
  tables and calls take their slots from the same function.
- Every method gets a slot, dispatchable or not, so slot k is the method's
  position in that list. A method that can't be called through a vtable
  (`where Self: Sized`, by-value `self`) has a `None` slot, which codegen
  emits as 0.
- `Dyn(Fn, ..)`'s list is FnOnce's `call_once` (None), then FnMut's
  `call_mut`, then Fn's `call`. `Dyn(FnMut, ..)` is `call_once` (None),
  then `call_mut`.
- Sema computes this list once per trait. `Sema::vtable_methods(tr) ->
  Vec<(u32 trait, u32 item)>` is the one place that defines the order.

## 3.4.4 Unsizing

- Where: every coercion site that exists today (let with a type, fn and
  method arguments, return, struct fields, array elements, a block's
  tail), plus `as`. That covers `&T` to `&dyn Tr`, `&mut T` to `&mut dyn
  Tr` or `&dyn Tr`, `*const T`/`*mut T` to `*const dyn`/`*mut dyn`, and
  `Box<T>` to `Box<dyn Tr>`.
- T must be sized, not itself a `dyn`, and T: Tr must hold. Both are
  obligations: E0277 "the trait bound `T: Tr` is not satisfied". Trait
  upcasting (`&dyn Sub` to `&dyn Super`) is "unsupported", as is
  `dyn A` to `dyn A + Send`, beyond identity.
- Sema records it as a new adjustment, `Adjust::dyn_` set, with the target
  dyn type in `Tables::dyn_targets` (expr id, target `Dyn` type). This
  works like G24's `ptr`.
- IR, as C asked: `Rvalue::Aggregate(AggKind::FatPtr(target_ptr_ty),
  [data, vt])`, where data is the thin pointer after the reborrow (as G24
  makes `&mut *r`), and vt is `Operand::Const(ConstKind::Vtable(T, dyn))`.
  - In a body with T concrete, the builder resolves the vtable at once:
    `Const(DataAddr(d))`, `d` being `DataDef::Vtable { ty, methods }`.
  - In a generic body, T is a parameter. `ConstKind::Vtable(T, dyn)` stays
    in the stored IR, and mono resolves it per instance, as it resolves
    the fmt markers. Codegen never sees `ConstKind::Vtable`.
- `Box<T>` to `Box<dyn>` takes the Box's `ptr` field out (the Box is moved
  and not dropped), then builds `Box { ptr: FatPtr(*mut dyn Tr)[p, vt] }`.
  Std's Box needs no change: the struct is generic over `T: ?Sized`
  already, and rsc doesn't track sizedness.
- `CastKind::Unsize` keeps its meaning (array to slice), as C asked.

## 3.4.5 Vtables (made where unsized)

- `DataDef::Vtable { ty: TyId, methods: Vec<Option<FnId>> }`, C's shape.
  `Sema::vtable(ty, dyn_ty) -> DataId` makes or reuses one per (concrete
  type, dyn type). A dyn type includes its arguments:
  `dyn Iterator<Item = u8>` and `<Item = u16>` are different vtables.
- Slot k is the impl's method for `vtable_methods(tr)[k]`, at T, as
  `Sema::callee` resolves it today. That covers a user impl's method or
  the trait's provided default instantiated at T, a compiler-known impl's
  synthesized fn (a derive's, a closure's body), or None (3.4.3).
- A method that is generic over the impl (`impl<U> Tr for W<U>`) at a
  concrete T is an ordinary instance: it's queued as a call to it would be.
- Drop slot: `drop_glue_of(ty)`, already registered per concrete type.
- **Vtables are local symbols in every object and are never imported.** If
  std and the crate both make (String, dyn Error), each object keeps its own
  copy; no symbol naming across crates is needed. `.rmeta`'s data-section
  tag (3.4.10) only keeps std's `DataId`s in line.

## 3.4.6 The call

- Method lookup on a receiver that autoderefs to `Dyn(tr, args)` finds
  tr's and its supertraits' methods. Inherent methods come first, as
  usual, though a `dyn` has none in M6.
- Selection: `Dyn(tr, args): tr` holds, built in, and so does
  `Dyn(tr, ..): S` for each supertrait S. Projection: `<dyn Tr<Item = X>
  as Tr>::Item` is X, read from the dyn's arguments.
- Type checking is the trait method's signature with `Self = Dyn(..)`.
  The receiver is autoref'd to `&dyn` or `&mut dyn` as usual. `Box<dyn>`
  derefs first: `b.m()` is `(*b).m()` through Box's Deref, which the
  builder already does for Box.
- IR: `Callee::Virtual(k, decl)`, `args[0]` the `&dyn`/`&mut dyn` fat
  receiver, `args[1..]` the rest. That's C's shape: codegen takes the ABI
  from the operands and the destination.
  - In a body where Self is a concrete `Dyn`, the builder emits it
    directly.
  - In a generic body, `fn f<T: Tr + ?Sized>(x: &T) { x.m() }` stays
    `Callee::Trait`. Mono rewrites `Callee::Trait(decl, [Dyn(..), ..])` to
    `Virtual(slot of decl)`.
- A `self: Box<Self>` method (G139, amended 2026-11-30) is found at an
  autoderef step `Box<X>`, Self = X, the Box itself the receiver, moved
  (no autobox: on a plain value it's E0599). On a `Box<dyn Tr>` it's
  `Virtual(k, decl)` with `args[0]` the `Box<dyn Tr>`: its one leaf is the
  same (data, vtable) fat pointer as a `&dyn`'s. The callee's `self:
  Box<Concrete>` owns the allocation and frees it at Concrete's size.
  Other explicit `self` types (`Rc<Self>`, `Pin<&mut Self>`, `&Box<Self>`)
  are "unsupported".
- A call needing by-value `self` (and `Box<dyn FnOnce>`) is "unsupported"
  in M6.
- A method with `where Self: Sized` called on a dyn is E0277, rustc's
  "the size for values of type `dyn Tr` cannot be known".

## 3.4.7 Drop

C's 2.5 as written:
- `needs_drop(Box<dyn Tr>)` is true;
- sema makes no glue for `Box<dyn>`, and mono never instantiates Box's
  Drop at `T = dyn`;
- codegen lowers a `Drop` of a `Box<dyn>` place as `rs_box_dyn_drop(data,
  vt)`;
- `&dyn` and `*dyn` need no drop.

Std doesn't need `drop_in_place` of a bare dyn in M6, so the second rsrt
helper isn't needed. Rc<dyn> is not in M6 (plan 3.5's Rc is for sized T).

## 3.4.8 Borrowck (B)

- The object lifetime: `&'a dyn Tr` is `&'a (dyn Tr + 'a)`, and `Box<dyn
  Tr>` is `Box<dyn Tr + 'static>`, as rustc's defaults. Amended
  2026-11-30 (B's dyn import, G126/G127): the `'static` default applies
  in items and in user-written signatures. In a body (a `let` ascription,
  `as`, a turbofish) an unwritten `Box<dyn Tr>` object lifetime is
  inferred, as rustc's "inferred in expressions"; only a written
  `+ 'static` constrains it (G126). In compiler-made signatures (drop glue
  and the other `fresh_regions` users in rt.rs), a dyn's object lifetime in
  an input is fresh, like an ADT's lifetimes, and `'static` only in the
  result (G127).
- At an unsizing, the source type's regions must outlive the object
  lifetime. A `Box<dyn Fn()>` of a closure that borrows a local is E0597,
  or E0373 for the closure, as rustc reports it.
- Sema gives borrowck the object lifetime as one region slot on the `Dyn`
  type, in `Tcx::regions` the way ADT regions are given. An explicit `+
  'a` sets it; otherwise the default above applies.
- A virtual call is a call through a `&dyn`/`&mut dyn` argument: no new
  borrowck rule.
- Shortening the object lifetime (amended 2026-11-29, after S's
  dyn_ref_args false reject): `dyn Tr + 'a` coerces to `dyn Tr + 'b` for
  `'a: 'b` at any coercion site, even behind `&mut`, as rustc's `Unsize`.
  Sema marks it: where both sides of a coercion site (call argument, `let`
  with an ascription, assignment, return, a struct or array field) are
  pointers to the same `Dyn`, it emits `Cast(PtrToPtr, source → target)`;
  nowhere else. Borrowck relates such a cast as an unsizing, not by
  equating: the data pointer's region as the pointer kind requires, and
  the source's object lifetime outlives the target's. Codegen treats the
  fat-to-fat PtrToPtr as a copy of the pair, in both lowerings.

- B's answer, frozen: one region per dyn is enough. **A dyn's arguments
  give no region slots** (`nregions(Dyn)` is exactly 1, the object
  lifetime). `Callee::Virtual(k, decl)` carries the method's declaration
  (its `FnId` in the trait), so borrowck relates the call's result through
  the declared signature. **The object-lifetime defaults above are applied
  in `let` ascriptions too** (`let b: Box<dyn Tr> = ..` is `+ 'static`).

## 3.4.9 `Box<dyn Fn*>` and `&dyn FnMut`

- They fall out of 3.4.4–3.4.6. The closures note's section 7 shapes:
  `f(a, b)` on a `Box<dyn Fn(A, B) -> R>` or a `&dyn FnMut(..)` is
  `Callee::Virtual(k, decl)` with `[fat &dyn / &mut dyn, a, b]`, untupled, and k
  is `call` or `call_mut`'s slot.
- A closure type's vtable has its body in the Fn and FnMut slots, since
  the body takes `&Env` (C's 2.6). FnOnce's slot is None.
- A fn item or fn pointer as a `dyn Fn` needs a shim that takes `&Self`.
  "Unsupported" in M6 unless the corpus needs it; then `FnSrc::DynShim`,
  about 300 B.

## 3.4.10 `.rmeta`

- **Std uses dyn in M6** (`Error`, `Box<dyn Error>`, `From<E: Error> for
  Box<dyn Error>`), so std.rmeta carries four tags (C's): `TyKind::Dyn(trait,
  args)` in the types section; `Callee::Virtual(k, decl)` and
  `ConstKind::Vtable(ty, dyn)` in body blobs (a generic body keeps a
  `Vtable` const until mono); `DataDef::Vtable` in the data section, for
  std's own concrete vtables. No FORMAT bump: no existing encoding
  changes, and BUILD_ID already ties std.rmeta to its compiler (C,
  367ca66c: type tag 16, data tag 5, const kind 7, a virtual callee as
  `(decl + 1) << 2 | 1`).
- The `Dyn` type tag carries the trait id as is: std's traits are imported
  before the crate's own items, so a std trait's id is the writer's (the
  same rule as the lang ids). A crate's own `.rmeta` with dyn types is past
  M6.

## 3.4.11 Cost

Budget: **S 4.5 KB, C 1.2 KB** of board text, plus the shared variants
(C's 367ca66c, +1.9 KB: an arm in every match over the four enums),
counted against the plan (C's: the layout arm, the
`Callee::Virtual` LIR and v0 arms, `DataDef::Vtable` declared, the
`Box<dyn>` drop arm in both lowerings, the four `.rmeta` tags). S's
estimate:

| Part | Size |
|---|---|
| the type: parse to `Dyn`, printing, E0191/E0225/E0277 | about 500 B |
| object safety (E0038) | about 400 B |
| unsizing coercions and the FatPtr aggregate | about 700 B |
| lookup and selection on `Dyn`, and projection | about 600 B |
| `vtable_methods`, `Sema::vtable` | about 500 B |
| `Callee::Virtual` in the builder and mono, `ConstKind::Vtable` in mono | about 500 B |
| `Box<dyn Fn*>` calls | about 300 B |
| region slot for borrowck | about 200 B |

**Actual (S, e26db283): +7,240 B**, against 4.5 KB, accepted 2026-11-29
after two trim rounds (+7,952 first; −712 by folding duplicate paths,
sharing the FatPtr build, `bound_closure` for the slot order, plain
`dyn Tr` printing, and two missed errors: E0224 and `trait T: Sized`).
The estimate missed:
- E0038's deferral (finish_items: the sized-supertrait scan, dyn-by-value
  E0277, object safety checked after collection);
- the `Box<dyn>` path through `into_raw` (dyn_unsize, ~900 B);
- the two-phase, deref-aware coercion (dyn_coerce, ~700 B), which avoids
  false rejects;
- region slots in three walkers (lt_walk, fresh_regions, vt_walk).
The dyn-by-value E0277 stays: without it the program fails in codegen with
no span. B's part was +496 B (31dc49d5), C's +976 B (6defa9fa).

## 3.4.12 Tests

- run-pass, prefix `dyn_`:
  - a two-method trait over three types in a `Vec<Box<dyn Tr>>`;
  - `&dyn` and `&mut dyn` arguments;
  - a supertrait's method through the sub's dyn;
  - a default method;
  - `Box<dyn Fn(i32) -> i32>` from a capturing closure, and `&mut dyn
    FnMut`;
  - drops through the vtable (order and count printed);
  - a generic `T: ?Sized + Tr` body at a dyn;
  - `dyn Iterator<Item = u32>` with `next`;
  - (C) `dyn_box_field_call`: `Box<dyn Fn(u64) -> u64>` in a struct field,
    called as `(self.op)(x)` through `&self` and `&mut self`, and kept in a
    Vec (AoC's monkeys);
  - (C) `dyn_vec_drop`: a `Vec<Box<dyn Tr>>` with drop glue, truncated and
    dropped;
  - (C) `dyn_zst`: a ZST behind a `Box<dyn>`;
  - (C) `dyn_main_err`: `fn main() -> Result<(), Box<dyn Error>>` returning
    Err, its Debug through the supertrait slot;
  - each in both lowerings.
- sema unit tests: E0038 per rule, E0191, E0225, E0277 for an unsizing
  whose bound fails, and the size error.
- borrowck: B's rustc imports on `dyn` (the ones the closure import
  skipped) once 3.4 lands.
