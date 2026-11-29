# rsc M6: borrowck of closures (design note)

Workstream G, for review by E (sema) and F (lowering) before M6 starts.
E's review (2026-11-28) is folded in: the truncation rules spelled out
(1.1), two bodies from one typeck (4.2), the Fn/FnMut-as-FnOnce shims (4.4),
`BorrowKind::Unique` kept, the env autoref two-phase, and what is out of
scope (section 7). F's review (2026-11-28, from the codegen side) is folded
in too: one FnOnce shim only (4.4), untupled arguments through the Fn traits
(4.4), the body as a plain generic fn called by `Callee::Generic` (4.3, 4.5),
codegen's own items (4.7), the closure table in `.rmeta` (4.8), and
`Box<dyn Fn*>` moved into M6 (section 7).
Scope: plan section 5.3 and M6's "closures (Fn, FnMut, FnOnce, captures,
borrowck of captures)". It follows rustc's MIR model, so that the existing
machinery (loans, moves, liveness, drop elaboration) does most of the work,
and the corpus can be grown from rustc's closure tests the way M5's was.
Zero false rejects still rules: where this note is unsure, it takes the
permissive side and says so.

## 1. The model

A closure is a value of its own type: an environment with one field per
capture (an *upvar*) and a body that is an IR body of its own.

```rust
let mut v = 1; let s = S::new();
let c = |n| { v += n; s.len() };        // captures v by &mut, s by &
// creator's IR (rustc's, nearly):
_3 = &mut _1;                              // v
_4 = &_2;                                  // s
_5 = {closure#0} { move _3, move _4 };     // AggKind::Closure
// the body, an FnMut: _1: &mut {closure#0}
(*((*_1).0)) = Add(copy (*((*_1).0)), copy _2);
_0 = S::len(copy ((*_1).1));
```

- **Capture kinds**, per captured place: by value (a move, or a copy of a
  Copy value), by shared reference, by mutable reference, or by *unique
  immutable* reference (rustc's `&uniq`: `*r = 1` in a closure, with `r: &mut
  i32` an immutable binding, needs `r` unique but not mutable).
- **Rust 2021 disjoint captures** (required, not an option: capturing whole
  locals would reject `x.a` used while a closure holds `x.b`, a false
  reject). The captured place is the most precise one the body uses, with
  rustc's truncation and min-capture (1.1).
- **The closure kind** comes from the body (rustc's inference). It is
  FnOnce if a by-value capture is moved out, FnMut if anything captured is
  mutated or mutably borrowed, and Fn otherwise. `move` changes the capture
  kinds, not the closure kind.
- **The body's `_1`** is `&Env` (Fn), `&mut Env` (FnMut) or `Env` (FnOnce).
  An upvar is `(*_1).k` (or `_1.k` for FnOnce). A by-reference upvar adds a
  deref: `*(*_1).k`.

### 1.1 The capture rules (rustc's, as sema implements them)

A captured place is a local and a projection of fields (`.f`, `.0`) and
derefs (`*`), cut back by these rules, in this order:

1. **Only fields and derefs.** An index (`a[i]`), a subslice, or a
   downcast of an enum with more than one variant ends the place: `a[0] +=
   1` captures `a`.
2. **Unsafe places end it:** a deref of a raw pointer, a field of a union,
   a field of a `#[repr(packed)]` struct (where a reference could be
   misaligned): the place is cut before them.
3. **By value through a reference.** A `move` closure (and any by-value
   capture) is cut at the first deref: `move || (*r).0 += 1` captures `r`
   itself, by value (so `r` is moved: probe 3). A by-value use through a
   `&mut` in a non-move closure captures the reference by value the same
   way.
4. **The capture kind** is the strongest use of the place in the body:
   moved (by value, unless the type is Copy: then by shared reference in a
   non-move closure, by value in a `move` one), mutated or `&mut`-borrowed
   (by mutable reference; through `*r` with `r` an immutable binding of a
   `&mut`, by unique reference), read (by shared reference).
5. **`let _ = x` captures nothing** (2021: a wildcard binds no place).
6. **Min-capture:** of a place and a place under it, only the ancestor is
   kept, with the strongest of their kinds (`x.n += 1; &x` captures `x` by
   mutable reference: probe 13).
7. **A shared borrow through a `&`** (rustc's
   truncate_capture_for_optimization): `|| r.a.0` with `r: &T` may capture
   `r` itself by shared reference; borrowck sees no difference, both are
   shared.

The probes, each checked with rustc (2021):

| # | Program (after `let`s of `x`, `r`) | rustc |
|---|---|---|
| 1 | `let mut c = \|\| x.1 += 1; x.0 = 5; c();` | accepts |
| 2 | `let mut c = \|\| a[0] += 1; let r = &a[1]; c();` | E0502 (captures `a`) |
| 3 | `r = &mut x; let mut c = move \|\| (*r).0 += 1; &(*r).1; c();` | E0382 (`r` moved) |
| 4 | the same without `move` | accepts |
| 5 | `let c = \|\| { let _ = x; }; let m = &mut x; c();` | accepts |
| 6 | `let c = \|\| x.0 + 1; x.0 = 3; c();` | E0506 |
| 7 | `let c = \|\| drop(x.a); &x.b; c();` | accepts |
| 8 | `let c = \|\| drop(x.a); &x.a; c();` | E0382 |
| 9 | `r = &mut x` (not `mut r`); `let mut c = \|\| *r = (3, 4); c();` | accepts (unique) |
| 10 | `let mut c = \|\| (*r).0 = 3; &(*r).1; c();` | accepts |
| 12 | `\|\| { &x.a; &mut x.n }` with `&x.b` held | accepts |
| 13 | `\|\| { x.n += 1; &x }` with `&x.b` held | E0502 |
| 14 | `move \|\| x.n` (Copy field) with `&x.a` held | accepts |
| 16 | `let mut c = \|\| *r = (3, 4); &r; c();` | E0501 |
| 17 | `let c = \|\| v.len(); v.push(2); c();` | E0502 |
| 18 | two closures doing `x += 1` | E0499 |
| 19 | two closures writing `(*r).0` and `(*r).1` | accepts |

They become `ok_closure_*` / `err_closure_*` programs.

## 2. Borrowck in the creator

Nothing new is needed beyond what the IR makes visible:

- **By-reference captures are ordinary loans** issued at the closure's
  creation: `&x`, `&mut x`, or the new unique kind (section 4). The loan's
  region flows into the closure value's slots, so the loan is live while the
  closure value is live: using `x` mutably while a closure that reads it is
  still to be called is the ordinary E0502/E0499/E0506. rustc's
  closure-specific codes follow from the loan's origin (a capture borrow is
  marked by being an operand of a closure aggregate, which borrowck can see
  itself): E0501 (a borrow while a closure requires unique access), E0500
  (a closure requiring unique access while borrowed), E0524 (two closures
  requiring unique access).
- **By-value captures are moves** at creation: a later use is E0382 ("value
  moved into closure here"); moving a borrowed value into a closure is
  E0505. A partial move of `x.f` (disjoint capture) uses the move paths as
  they are.
- **A closure that outlives what it borrows.** Returned, boxed as
  `Box<dyn Fn()>` (whose default bound is `'static`) or passed where `F:
  'static`: the capture loan must outlive a universal region or `'static`,
  which is today's E0597/E0515/E0521 path. rustc reports these as E0373
  ("closure may outlive the current function, but it borrows `x`"): the
  code is chosen by the loan's origin, as above. `F: 'static` needs
  `SigRegions.param_bounds` (in borrowck since b91e797).
- **Calls.** `c(a)` is a call of the closure's body fn with the environment
  first: Fn takes `&c` (a shared borrow of `c`), FnMut `&mut c` (E0596 if
  `c` isn't `mut`; conflicts with other loans of `c` as any `&mut`), FnOnce
  `move c` (a second call is E0382). Through generics (`fn apply<F:
  FnMut(i32)>(f: &mut F)`) the call is `Callee::Trait` on
  `FnMut::call_mut`, and `F` is opaque in the generic body, as any `Param`.
- **Drop-liveness.** A closure type has no `Drop` impl. Its drop is its
  by-value upvars' drops, so `places::drop_slots` treats it like a tuple of
  its upvar types: a by-reference capture is never seen by a drop, a
  by-value capture of a `W<'a>` with a Drop impl is.

## 3. Borrowck in the closure's body

- **Upvar access** goes through `_1`, so the existing rules give rustc's
  errors with nothing closure-specific: moving out of `(*_1).k` in an
  Fn/FnMut closure is E0507 (rustc: "cannot move out of `x`, a captured
  variable in an `FnMut` closure"); assigning through `(*_1).k` of an `&Env`
  is E0594/E0596. Sema infers the kind from the body, so these arise only
  when a bound forces a kind; rustc then gives E0525 (a type error).
- **Regions.** The body's universal regions are `_1`'s reference, the upvar
  types' slots and the parameters' lifetimes. rustc propagates the
  relations the body needs between them to the creator ("closure region
  requirements") and checks them there. Plan 5.3 accepts them instead: the
  closure body reports no error for a relation between two of its universal
  regions (`check_universal` skips them), so storing a parameter's reference
  into a captured cell (rustc: E0521, "borrowed data escapes outside of
  closure") is a miss, never a false reject. Propagating requirements is a
  later step if the misses matter.
- **Elided lifetimes in a closure's parameters** (`|x: &i32| x`) are fresh
  and unrelated (rustc's closure signature inference is more involved and
  rejects some of these): permissive.
- **An FnOnce body** owns its environment: moves out of `_1.k` are partial
  moves, and the environment's drop at the end is an open drop of what's
  left, by today's elaboration.

## 4. What borrowck needs from sema and the IR (the contract)

To be agreed with E (sema) and F (codegen); the ty.rs and ir/mod.rs parts
are the coordinator's to approve.

1. **The closure type**, `TyKind::Closure(ClosureId, Vec<TyId>)` (the
   parent fn's generic arguments), and a `Tcx` table per closure:
   - `upvars: Vec<Upvar>`, each `{ ty: TyId, kind: ByValue | Shared | Mut |
     Unique, place: Sp }`, where `ty` is the environment field's type (`T`
     for a by-value capture, `&'r T` / `&'r mut T` otherwise) and `place`
     the captured place's span, for messages;
   - `kind: Fn | FnMut | FnOnce`, and the body's `FnId`.

   Region slots: the closure type's slots are its upvar types' slots, in
   order, as a tuple's (`places::nregions`, `project(Field(k))` and
   `drop_slots` then need one arm each). Variance: rustc relates closure
   types' arguments invariantly (to be checked against rustc). Borrowck relates them covariantly at first
   (the permissive side); the difference shows only when two closure values
   of one type, with different captured regions, are related.
2. **Creation**: `Rvalue::Aggregate(AggKind::Closure(ClosureId), ops)`, the
   by-reference captures as borrow statements just before it (`_t = &x.f`,
   operand `move _t`), the by-value ones as `move x` / `copy x`. A new
   `BorrowKind::Unique`: it conflicts as `Mut` does but doesn't require the
   place to be mutable (no E0596); codegen takes it as `&mut`.
3. **The body**: an ordinary IR body whose `_1` is the environment, typed by
   the kind, with upvar accesses as section 1's places. A closure body is
   type-checked in its parent's inference context (its parameter and return
   types are inferred from use), so sema builds two IR bodies from one set
   of typeck tables; the capture list and the kind are decided after the
   parent's typeck (rustc's upvar analysis), before the parent's IR is
   built. The body is a plain generic fn with the parent's generics (5).
   Its `SigRegions`
   name the closure type's slots as lifetime parameters (so a call relates
   the closure value's regions to what the body returns: `|| &x` returns a
   reference with the capture's lifetime), then the env reference's, then
   the parameters' (fresh).
4. **Calls**: `Call { func: Callee::Generic(body, parent_args), args:
   [env, a1, .., an] }` (the arguments untupled, not rustc's rust-call
   tuple), the env operand made by a borrow statement before the call for
   Fn and FnMut (`_t = &c`, or `&mut c` as `TwoPhaseMut`, as method
   receivers are), `move c` for FnOnce. Through generics the call is
   `Callee::Trait` on `Fn*::call*` with the same argument shape, `[env, a1,
   .., an]`; monomorphization rewrites only the callee, to the body or to a
   **shim**. The one shim is FnOnce's: an Fn or FnMut closure called as
   FnOnce takes its environment by value where the body takes a reference,
   so sema (mono) synthesizes its `call_once` as an ordinary IR body, `_2 =
   &mut _1; _0 = body(move _2, args..); drop(_1)` (named `rs.closure_once.N`,
   as `rs.clone.N`). An Fn closure under an FnMut bound needs no shim:
   `&Env` and `&mut Env` are the same pointer, so the call goes to the body
   itself. Codegen (F) sees the shim as an ordinary fn; borrowck skips it
   (synthesized, like the other `rs.*` bodies).
5. **Generic closures** (inside a generic fn): the closure type carries the
   parent's arguments and substitutes like an ADT (the upvar types
   substitute through them); the body's FnDef has the parent's generic
   count, its body is borrow-checked once as a generic body, and it gets an
   instance per parent instance. Creation and calls name it as
   `Callee::Generic(body, parent_args)`, so instances, symbols and the
   instance store work unchanged.
6. **Drop glue**: a closure's is a tuple's of its upvars (sema, drop
   glue's tuple arm).
7. **Codegen's own items** (F): the layout and `place_ty` of
   `TyKind::Closure` as the tuple of its upvar types, `drop_glue_of`'s
   Closure arm, and a capture-free closure being a ZST.
8. **`.rmeta`**: a std generic fn that contains a closure carries the
   closure's table (upvars, kind, body `FnId`) in the format, so a user
   instance of it can be built.

Borrowck's own changes for M6, given that: the `Closure` arms in places.rs
(slots, projection, drop_slots), `BorrowKind::Unique`, the
capture-loan origin for E0373/E0500/E0501/E0524 and "value moved into
closure here", and `check_universal`'s skipping of a closure body's
relations between its own universal regions.

## 5. Testing

- The importer gains rustc's `tests/ui/closures`, the closure tests in
  `tests/ui/borrowck` and `tests/ui/nll` (`closure-*`, `*-closure-*`), and
  `tests/ui/unboxed-closures`, with E0373, E0500, E0501 and E0524 added to
  its borrowck codes. As in M5, any false reject there is a bug, and the
  misses are counted.
- `ok_closure_*` / `err_closure_*` programs, blessed: the textbook cases
  (mutating a captured variable while the closure is alive, a closure
  outliving a local, calling an FnOnce twice, FnMut through `&mut`, disjoint
  field captures that let `x.a` be used while `x.b` is captured), and
  run-pass programs for the drop order of environments.
- The fuzzer (I) with closures, once sema has them.

## 6. Decided (E's review)

- **`BorrowKind::Unique` stays**: capturing `*r` (r an immutable binding of
  a `&mut`) by mutable reference would be E0596, a false reject (probe 9),
  and callbacks do it often; sema knows exactly when it applies.
- **Closure region requirements are accepted**, not propagated, for now
  (the permissive side); the corpus import counts what it misses.
- **The FnMut env autoref is two-phase** (`TwoPhaseMut`), as rustc's, at no
  cost.

## 7. Later in M6, and out of scope

Later in M6, once `dyn Trait` lands (plan section 9):

- **`Box<dyn Fn*>` and `&dyn FnMut`.** The vtable of a closure holds
  `call` / `call_mut` and the environment's drop (F). A boxed FnOnce needs
  by-value unsized `self`, which can stay unsupported. The E0373 path of
  section 2 applies to them as written.

Out of scope for now:

- A capture-free closure coerced to a `fn` pointer (a shim like 4.4's, if
  wanted).
- The Fn traits' parenthesized sugar (`F: Fn(i32) -> u8`) and their `Output`
  come with step 5's associated types (E).
