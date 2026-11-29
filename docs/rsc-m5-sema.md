# rsc M5: the semantic-analysis half (design note)

Workstream E. Approved with changes (review of 2026-11-28, folded in below:
drop elaboration as an IR rewrite, drop glue from sema, the embedded-std
budget, step 1's contract, `copy_params` in borrowck, text per step). Scope: plan section 9, M5 (generics and
monomorphization, traits with static dispatch, bounds, minimal associated
types, std-lite, Drop, derives, `mod` files, `.rmeta`, edition 2024 temporary
scopes). The constraints are unchanged: no_std plus `alloc`, one body in
flight, and no `core::fmt` in hot paths.

## 1. Generics and monomorphization

**Representation.**
- `TyKind::Param(n)` is the n-th type parameter of the item being checked.
- An impl's parameters come first (0..k), then the method's own (k..). This
  is the same order SigRegions uses for lifetimes.
- ADTs already work this way: Option and Result carry `Param` in their field
  types, and `Tcx::subst` and `field_ty` substitute them. User generic ADTs
  use the same path, with `AdtInfo::params` becoming the declared count.
- A generic body is type-checked **once**, with each parameter opaque. It
  supports only what its bounds allow (rustc's model, plan 3.1).
- It is built into IR **once** and borrow-checked **once**, on the generic
  IR (plan 4.1).

**Instances are ordinary functions.**
- An instance is a new `FnDef` in `Tcx::fns`: a fresh `FnId`, the concrete
  `params` and `ret`, its own symbol (`rs.max.N`, N the instance number),
  and `instance_of: Some((generic FnId, args))`.
- An instance's `regions` are the generic's, as they are (or None). Borrowck
  derives the substituted lifetimes from `instance_of` itself.
- Sema interns instances by `(FnId, args)` in a small hash table of its own,
  like `Tcx::intern`.
- Codegen sees only concrete FnIds and concrete bodies, so `Session::add_body`
  and the layouts need nothing new, beyond substituted ADT arguments, which
  they already handle for Option.

**Who instantiates: sema.** Resolving a trait call at instantiation means
selecting an impl, and that knowledge is sema's. The flow:
1. A concrete caller of `max::<i32>` gets `Callee::Fn(instance)` directly,
   and the instance is queued.
2. In a generic body, a call whose type arguments mention parameters is
   `Callee::Generic(f, args)`, and a trait-method call on a parameter is
   `Callee::Trait(decl, args)`. Both are resolved when that body is
   instantiated.
3. Instantiation substitutes types everywhere: locals, `AggKind` args, casts
   and constants. It resolves `Generic`/`Trait` callees to instance FnIds,
   which may queue further instances. It drops `Drop` terminators of types
   that turn out to need no drop. The concrete body then goes to the sink.

**Streaming.** Every body goes the same way through the driver's sink:
sema builds it, then G's `borrowck::check_and_elaborate(&mut Tcx, &mut
Body)` checks it and rewrites its Drop terminators (flag locals, u8 assigns,
SwitchInt on the flag, Drop). Only then does it go on: to codegen
if concrete, back to sema if generic.
- Generic bodies come through `BodySink::generic_body(&mut self, tcx, sy,
  &mut Body)`: checked and elaborated in place, not lowered. Sema then keeps
  them in a **generic store**, so the elaboration is part of every instance's
  copy.
- An instance is built as soon as both its generic body and its request
  exist; until then it waits in a worklist. At the end of the crate, the
  worklist runs to a fixpoint.
- Polymorphic recursion stops at depth 64, with rustc's "reached the
  recursion limit while instantiating" error.
- Instance bodies skip borrowck and elaboration (the driver sees
  `instance_of`); instantiation drops only the Drops whose type needs no drop
  after substitution. One instance is in flight at a time.
- Borrowck of a generic body sees `copy_params`: a `T: Copy` value used twice
  is copied, not moved (the builder emits `Operand::Copy` for it, and
  `Tcx::is_copy_in` answers for `Param`).
- RAM cost: the generic store holds the crate's generic bodies until the end
  (an estimate: 2–4 KiB of IR per method like `Vec::push`). Over a budget
  (256 KiB), the store spills to the SD IR store of plan 4.1 as LEB128 blobs.
  The blob format is the same one `.rmeta` needs (section 3).

## 2. Traits

**Tables, inside sema.**
- `TraitDef`: name, generic count, items (method declarations as FnDefs with
  `Self` = `Param(0)`, plus default bodies), associated type names,
  supertraits. A declaration's FnDef has `generics > 0` (Self at least), so
  codegen skips it, as it skips every generic original (F).
- `ImplDef`: generics, `trait_ref` (TraitId and args), `self_ty` with
  `Param`s, method FnIds by trait item, associated type values.
- Lookups go by trait and by the self type's head (ADT, primitive, ref): a
  short list per head.
- Other passes never see traits, so these tables stay sema-internal and need
  no contract change.

**Method resolution.**
- The receiver type goes through autoderef steps: `&`, `&mut`, `Box`
  through its lang Deref, then `[T; N]` to `[T]`.
- At each step, try by-value, then autoref `&`, then `&mut`.
- At each candidate, look first at inherent methods, then at methods of
  traits in scope (rustc's order). An ambiguity gives E0034.
- A step `&X` (`&mut X`) first takes the `&self` (`&mut self`) methods of
  X as it is, before autoref, as rustc's by-value probe does: inside
  `impl Tr for &T`, `self.m()` on `self: &T` is T's `m`.
- Traits in scope are those the body's scope names, plus the trait of the
  impl (or trait) the fn is in, as in rustc.
- On a `Param`, only the methods of its bounds (and their supertraits) are
  candidates.

**Bounds.**
- Where clauses and inline bounds become `(param type, trait, args)`
  obligations on the item.
- At each use with known arguments, an impl is selected by one-way matching
  of the impl's self type against the argument. Misses give E0277.
- Associated-type equality is checked only when the type is concrete.
- No specialization, no negative impls, no higher-ranked bounds (plan 3.1).
- Coherence is minimal: overlapping impls for the same head give E0119.

**Associated types, minimal.**
- `type Item;` in a trait and `type Item = u8;` in an impl.
- `T::Item` and `<T as Tr>::Item` are a new opaque `TyKind::Assoc`.
  Instantiation normalizes it, so it never reaches codegen; borrowck treats it
  as a type without region slots.
- No associated consts, no GATs, no defaults.

**Display/Debug.**
- They become real traits in std-lite.
- `AdtInfo::display`/`debug_impl` and `rs_fmt_fn` are already the one place
  the lookup happens; they become a selection of `impl Display for T`.
- `{}` on a `T: Display` in a generic body is a `Callee::Trait` resolved at
  instantiation.
- Primitive, `str` and Option/Result impls stay compiler-known, mapped to the
  existing `rs_fmt_*` runtime calls with no source.

**Drop glue** is IR sema synthesizes, as `rs.eq.N` is: `rs.drop.N` per
concrete type, calling a user `impl Drop`'s `drop` first, then dropping the
fields. Codegen lowers `TermKind::Drop` on a type to a call of its glue,
found through `Tcx::drop_glue`.
- Each glue fn is `fn(&mut T)` returning `()`.
- `Tcx::drop_glue` has an entry for **every** concrete type that needs a drop,
  so a lookup miss means no drop needed.
- Instantiation removes the Drops of types that need none, so codegen never
  sees a Drop it can't call.
- `derive(Debug)` becomes a synthesized impl, like `rs.eq.N` today.

**Drops, as built (step 3).**
- Enum glue switches on the discriminant and drops only the variants with
  fields that need a drop. Array glue loops over the elements. The parts'
  glue is called directly (`Callee::Fn`). A user `drop` of a generic ADT is
  an instance.
- A type's glue is registered together with its parts' glue, before any body
  that drops one reaches the sink. So the Drops that elaboration makes on
  parts always find their glue.
- `impl Drop` errors: E0120 (not a struct or enum), E0117 (a std type), E0366
  (specialized), E0367 (bounds beyond the ADT's `T: Copy`), E0184 (Copy).
  Calling `drop` explicitly is E0040.
- `drop(x)` (`std::mem::drop`, in the prelude) is a builder intrinsic: `x`
  moves into a temporary, which is dropped on the spot.
- Scopes:
  - Locals drop in reverse order at scope end, and on `break`, `continue`
    and `return`.
  - Arguments drop after the body's locals.
  - A `let` initializer's temporaries drop at the end of the statement.
    Extended temporaries live to the end of the block. Extension goes
    through `&`, tuples, arrays, struct literals, tuple-struct and variant
    constructors, casts, block tails, `if`/`else` branches and match arms,
    and through a pattern with a `ref` binding. A temporary extended in one
    branch gets StorageLive on the other branches too, so its storage covers
    every path to the block's end.
  - Edition 2021: a block tail's temporaries outlive the block's locals, and
    an `if let` scrutinee's temporaries live through the `else` branch.
  - Edition 2024: both drop first. A `let` condition's failing edges (in
    `if` and in `while`) leave the condition's scope, dropping its
    temporaries.
  - A plain `if`/`while` condition's temporaries drop before the branch.
  - `let`-`else` bindings come into scope after the `else` block.
- Match guards bind a non-Copy by-value binding by reference while the guard
  runs. The move happens once the guard passes, so a failed guard leaves the
  scrutinee whole for later arms (E0507 and E0594 in the guard, as rustc).
- A `T: Copy` parameter's values get no Drop. In a generic body, other `T`s
  do (`needs_drop` None).
- The harness takes `//@ edition: 2024` for both compilers.
- `drops_to_calls` (ir/build/drop.rs) rewrites an elaborated body's Drops to
  glue calls. The compiler doesn't use it; it was a local stand-in for
  codegen's lowering while testing.

## 3. Std-lite: where it lives

**Target: plan 4.2.** std-lite is Rust source in-tree (`rsc/std/*.rs`),
compiled once on the host by rsc into two files on SD:
- `std.rmeta`: string table, type table, items and signatures, the trait and
  impl tables, and the IR blobs of generic and `#[inline]` functions;
- `libstd.a`: its non-generic code, such as String's methods, bound Global
  to match the user crate's Extern symbols (a FnDef `exported` flag, added at
  step 6).

On the board, the `.rmeta` index is read with `pread` and blobs are fetched
on demand.

**Bootstrap: embedded source.** For the first steps, the same `.rs` files are
embedded in rsc (`include_bytes`) and collected with every crate as the
module `std`. Their bodies are checked only on demand, so a body nothing
reaches costs nothing past its header. That lets the language and the library
grow together before the blob format exists.

**Board costs (estimates from the measured rates):**

| | Embedded source | `.rmeta` + `libstd.a` |
|---|---|---|
| Per compile, ~2k lines of std headers | parse and collect ~0.4–0.5 s (4.7k lines/s parse) | ~40–80 KiB of index read, ~50–100 ms (estimate from plan 4.1: 1 MiB written and read back in 0.5 s) |
| Index RAM | ~90 KiB (44 B/line) | the same, or less if the type table is lazy |
| Bodies | checked and built per used item, per compile | generic IR read per used item; non-generic code linked from `libstd.a` (tcc link +50–150 ms) |
| rsc text | +std source (~60 KiB, rodata) | +loader and serializer (~15–25 KiB) |

So `.rmeta` is the right end state. It costs the blob format and loader,
about 2–3k lines, which the generic store's SD spill needs anyway.
**Budget:** at step 4 the board measures hello with minimal std headers; if
embedded std adds more than 300 ms, `.rmeta` moves ahead of derives. Either
way, collect takes std's headers from either source (source items or an
`.rmeta` index) behind one interface.

**Measured at step 4** (coordinator, on the board: eed390d merged with plan
b82d372; std-lite is 9 files, about 1,030 lines):

| hello | Without std | Embedded std |
|---|---|---|
| Analysis | 29 ms | 209–210 ms (**+180 ms**, under the 300 ms rule) |
| Peak memory | 1,008 KiB | 1,564 KiB |
| Heap peak | 324 KiB | 568 KiB |
| rsc text | 496 KiB | 538 KiB of 768 (+42 KiB) |
| Link | 571–643 ms | 655–698 ms (within run-to-run noise) |

On the host, hello's analysis goes from 0.020 ms to 0.687 ms (std parse
0.406 ms, collect 0.229 ms). **Decision:** std stays embedded as source,
and `.rmeta` does not move earlier. Skipping fn bodies' braces in the std
parse and a faster collect are left for when std grows. Text is the budget
to watch: 230 KiB is left for M5 and M6.

**Std-lite, as built (step 4).**
- **Embedding:** every `rsc/std/NAME.rs` is the module `std::NAME`
  (`src/sema/stdsrc.rs`'s STD_FILES; a test checks the list against the
  directory). `std::prelude` is the implicit prelude. `std/host/` (the
  rustc shims) is never read. `std::intrinsics` and `std::fmt` are bound by
  the compiler.
- **Lazy bodies:** a std fn's body is checked only once some body calls it
  or takes its address (`Sema::need_refs` in `push_body`; an instance needs
  its generic). The synthesized-fn fixpoint drains that queue too. An
  unreferenced fn is never emitted (F's lazy symbols), so std fns carry no
  special FnKind.
- **Lang items:** Option and Result are std's own enums (variant order
  None, Some and Ok, Err). Box, Vec and String are `lang_box`, `lang_vec`
  and `lang_string`. Their `#[derive(..)]` gets the built-in behaviour.
- **Intrinsics** (`FnSrc::Intrinsic`, no body) are lowered in place by the
  builder (`ir/build/intrinsics.rs`): size_of/align_of as `NullaryOp`,
  ptr_add as `Offset`, slice_from_raw_parts as `FatPtr`, ptr_read as a copy
  through the pointer, ptr_write as a plain store with no drop of the old
  value, forget as a move into an unscoped local, and the rest as RtFn calls.
  No body ever refers to an intrinsic (a test checks this).
- **`#[track_caller]`:** a hidden last parameter, the caller's location,
  appended at each call and passed on by nested track_caller calls. Panics,
  `panic!` and bounds or overflow checks inside such a fn use it, and a
  method call's location is its name. A Vec index panics at its `[`, as
  rustc's `Index::index`.
- **Stopgaps until the real traits (step 5):** compiler-known Deref for
  Box (`*b.ptr`), Vec (to `[T]`) and String (to `str`), through autoderef,
  unary `*` and deref coercions at call and let sites. `v[i]` goes through
  Vec's slice. Display and Debug for String, Vec<T> and Box<T> are
  compiler-known, with width and `{:#?}`.
- **`vec!`:** `vec![a, b]` and `vec![x; n]` become `Vec::with_capacity(n)`
  plus pushes. `vec![x; n]` needs x: Copy until Clone.
- **Operands are evaluated in order** (fuzzer bug 4): an operand that reads
  a place moves to a temporary as it is reached, when a later operand isn't
  inert. That covers call arguments, receivers, aggregate fields and binary
  operands. Compound assignment stays rhs-first, as in rustc.
- **The generic store** is `meta::BodyStore`: encoded bodies, about a
  seventeenth of a `Body`, decoded per instantiation.

**Known limitations (step 4).**
- Box and Vec deref through raw pointers: borrowck sees `*ptr`, so some
  errors through a Box or Vec are missed until Deref is a trait.
- A failing let-chain edge may leak a temporary of an earlier `let`.
- In a track_caller fn, bounds and overflow asserts are explicit branches
  to the panic, not `Assert` terminators.
- `vec![x; n]` with a non-Copy x is "not supported".
- Taking a track_caller fn's address is not supported. The attribute is
  ignored on trait methods.

**Contents for M5.**
- `Box<T>`, `Vec<T>` (new, push, pop, len, index, get, clear, extend_from_slice),
  `String` (new, from, push, push_str, as_str, len, `format!` into String),
  and `&str`/slice methods that need no closures.
- Moving out of `*box` (`let x = *b;`) is not supported in M5 ("not
  supported in rsc"); std-lite reads through `ptr::read` instead.
- Option/Result methods **without closures**: unwrap, expect, unwrap_or,
  is_some/none, ok, ok_or, as_ref, as_mut, take, replace.
- `map`, `and_then`, `unwrap_or_else` and friends need closures, which are
  M6.
- Intrinsics, std-only: `size_of::<T>()`, `align_of`, pointer offset,
  `ptr::read`/`write`, and `rs_alloc`/`rs_realloc`/`rs_dealloc` (extern fns
  that already exist).

## 4. Contract changes

**`ty.rs`:**
```rust
// TyKind
Assoc(u32, Vec<TyId>),      // sema's (trait, item) id + [Self, trait args]; generic items only, normalized away at instantiation
// FnDef
pub generics: u32,          // type params, the impl's first; 0 = not generic
pub copy_params: u64,       // bit n: Param(n) is bounded by Copy (for borrowck's moves)
pub instance_of: Option<(FnId, Vec<TyId>)>, // an instance: borrowck skips it, codegen treats it as Local
// AdtDef
pub generics: u32,
pub drop_fn: Option<FnId>,  // `impl Drop`'s `drop` (generic over the ADT's params); with has_drop
// Tcx
pub fn is_copy_in(&self, t: TyId, copy_params: u64) -> bool  // is_copy with Param(n) Copy iff bit n
pub fn needs_drop(&self, t: TyId) -> Option<bool>  // None: depends on a Param
pub drop_glue: Vec<(TyId, FnId)>,  // concrete type -> its rs.drop.N (sorted, with a lookup fn)
```

**`ir/mod.rs`:**
```rust
// Callee (generic bodies only, resolved at instantiation)
Generic(FnId, Vec<TyId>),   // a generic fn with args that mention Params
Trait(FnId, Vec<TyId>),     // a trait method declaration; args = [Self, trait args, method args]
// ConstKind (generic bodies only, resolved at instantiation)
GenericFnAddr(FnId, Vec<TyId>), // the address of a generic fn or trait method at args that mention Params
// Rvalue
NullaryOp(NullOp, TyId),    // NullOp::{SizeOf, AlignOf}: of a concrete type after instantiation
// BinOp
Offset,                     // raw pointer + count (elements), std-lite only
// AggKind
FatPtr(TyId),               // a fat pointer of that type (&[T], &mut [T], *const/*mut [T]) from [data, len]
```

**When.** Step 1 adds FnDef `generics`, `copy_params` and `instance_of`,
AdtDef `generics`, `Tcx::is_copy_in` and `Callee::Generic`, with zero/None
defaults in the other workstreams' constructors. The rest (Assoc,
Callee::Trait, NullaryOp, Offset, drop_fn, needs_drop, drop_glue) waits for
the step that needs it and is listed in that step's report.

**Other changes:**
- `BodySink::generic_body(&mut self, tcx, sy, body: &mut Body)` (sema's
  API): borrowck and elaboration, no codegen.
- `Options.load: Option<fn(&str) -> Option<Vec<u8>>>` for `mod foo;` files,
  read through the driver's `Sys`.
- `Drop` terminators already exist. Sema emits them at scope ends and before
  assignments to initialized places, for every type that needs or may need a
  drop. G's elaboration (plan 5.4) removes them or guards them with flags.

## 5. Order

Each step adds corpus programs blessed with the oracle, and borrowck stays at
zero false rejects.

1. **Generic fns and ADTs, no trait bounds.** `fn id<T>(x: T) -> T`,
   `struct Pair<T>`, `impl<T> Pair<T>`, `enum Tree<T>` behind references, and
   `T: Copy`. This brings the instance table, the generic store, the worklist
   and `Callee::Generic`. It is the smallest useful step and exercises
   streaming.
2. **Traits, static dispatch.** User traits and impls, bounds, method
   resolution through bounds, default methods, `T::new()`, E0277/E0599/E0046/
   E0407/E0119. Display/Debug fold in.
3. **Drop.** `impl Drop`, drop glue per type (`rs.drop.N`), sema's Drop
   terminators, G's flags, and edition 2024 tail and `if let` temporaries,
   which only matter once drops are observable.
4. **std-lite, embedded.** Intrinsics, Box, Vec<T>, String, and Option/Result
   methods without closures.
5. **Derives and associated types.** Clone, Copy, PartialEq, Debug, Default
   and PartialOrd as synthesized impls; minimal associated types.
6. **`mod` files, then `.rmeta`** plus the SD IR store, with std moved onto
   it.

**Risks:**
- rsc text (416 KiB at M3's end, cap 768): traits and generics are about
  +80–120 KiB. Each step reports the board text.
- Instantiation time on the board, which is substitution only, with no
  re-check.
- The generic store's RAM before the spill exists.

Step 1 reports the instance count and the store size on stress_1k and the
11.3k-line file, and adds a borrowck case: a `T: Copy` value used twice.
