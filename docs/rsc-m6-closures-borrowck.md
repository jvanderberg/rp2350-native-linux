# rsc M6: borrowck of closures (design note)

Workstream G, for review by E (sema) and F (lowering) before M6 starts.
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
- **Rust 2021 disjoint captures.** The captured place is the most precise
  one the body uses: `x.a.b`, not `x`, truncated as rustc does (at a deref
  of a raw pointer, at a field of a packed struct, at a deref of a `&mut`
  for a by-value capture: a `move` closure using `*r` captures `r`). When
  both a place and one under it are used, the ancestor is kept, with the
  stronger kind (rustc's min-capture).
- **The closure kind** comes from the body (rustc's inference). It is
  FnOnce if a by-value capture is moved out, FnMut if anything captured is
  mutated or mutably borrowed, and Fn otherwise. `move` changes the capture
  kinds, not the closure kind.
- **The body's `_1`** is `&Env` (Fn), `&mut Env` (FnMut) or `Env` (FnOnce).
  An upvar is `(*_1).k` (or `_1.k` for FnOnce). A by-reference upvar adds a
  deref: `*(*_1).k`.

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
   the kind, with upvar accesses as section 1's places. Its `SigRegions`
   name the closure type's slots as lifetime parameters (so a call relates
   the closure value's regions to what the body returns: `|| &x` returns a
   reference with the capture's lifetime), then the env reference's, then
   the parameters' (fresh).
4. **Calls**: `Call { func: Callee::Fn(body fn), args: [env, a, ..] }`, the
   env operand made by a borrow statement before the call for Fn and FnMut
   (`_t = &c` / `&mut c`), `move c` for FnOnce; `Callee::Trait` on
   `Fn*::call*` through generics, which monomorphization turns into the
   direct call.
5. **Generic closures** (inside a generic fn): the closure type carries the
   parent's arguments, and its body is checked once, with the parent's, as
   a generic body.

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

## 6. Open questions

- Is the unique-immutable capture worth a `BorrowKind`, or can sema capture
  such a `&mut` by mutable reference when the binding is `mut` and report
  rustc's code otherwise? (The kind exists only for `*r = ..` through an
  immutable `r: &mut T`, which is common in callbacks.)
- Closure region requirements: accept (as planned) or propagate? Accepting
  costs misses like E0521-in-closure; the corpus import will count them.
- Two-phase borrows for `c(c.len())`-like calls (rustc: the env autoref of an
  FnMut call is two-phase): needed only if the corpus shows it.
