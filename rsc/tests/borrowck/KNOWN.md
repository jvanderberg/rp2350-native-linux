# Known borrowck-corpus bugs

Bugs the borrowck corpus shows, mostly from the `rustc_*` programs (imported
from rustc's UI tests by `harness/import-rustc-tests.py`). A test rsc gets
wrong carries `//@ known: OWNER: REASON`: `harness/run.sh borrowck` prints it
as `KNOWN` and doesn't fail on it; once it passes it prints `FIXED` and
fails, so the line gets removed (and the entry here). Line numbers are those
of the files in `tests/borrowck/`; `rustc tests/ui/...` names the original
for those not imported.

## Missed errors (sema's IR)

### Patterns and type annotations (E)

`rustc_pattern_move_ref_patterns_move_ref_patterns_default_binding_modes`
and `_fixable` (E0507): `let (a, mut b) = &p;`, where `mut` resets the
binding mode to by-value, so `b` moves out of `*&p`; rsc binds it by
reference. `rustc_borrowck_fn_item_check_trait_ref` (E0716):
`(&String::new()).assert_static()` selects `impl<T> AnyStatic<&'static T>
for T`, whose region requirement (`T`'s borrow is `'static`) never reaches
borrowck. `rustc_lifetimes_nondeterministic_lifetime_errors_15034` (E0621):
`fn new(lexer: &'a mut Lexer) -> Parser<'a>` stores the elided
`Lexer<'_>` into an invariant `&'a mut Lexer<'a>`; the elided lifetime of a
path type in a signature looks unrelated to borrowck (to be checked with
E).

### Type annotations sema doesn't ascribe (E)

`rustc_nll_user_annotations_inherent_associated_constants`: rustc rejects.
Lifetimes written in casts, pattern paths, UFCS paths and `let` patterns
are ascribed now (`StmtKind::Ascribe`, `AscribePlace`); this one needs
well-formedness of an inherent associated const's impl (`A::<'a>::IC`
with `impl A<'static>`).

`rustc_nll_issue_55401` (rustc rejects): `let (ref y, _z): (&'a u32,
u32) = (&22, 44);` then `*y` returned as `&'static u32`. The place's
AscribePlace (covariant) doesn't catch it: rustc also relates each
binding's type to its projection of the annotation, invariantly (`ref
y`'s under its reference). Per-binding user-type projections, dropped
for text (~800 B; H's tuple-pattern walk, 09b7933).

`rustc_nll_relate_tys_var_appears_twice` (E0597): `let x:
DoubleCell<_> = make_cell(&b)` with `type DoubleCell<A> = Cell<(A,
A)>`: the alias's `_` used twice makes the two lifetimes one (with
`'static`), but the annotation with an inference hole isn't ascribed.
`rustc_nll_ty_outlives_wf_unreachable` (rustc rejects) likewise: `let x:
&'static &'a _;` needs `'a: 'static` for well-formedness; its other
functions put the annotation after a `return` (below).

### A const's block initializer (E)

`rustc_borrowck_borrowck_fn_in_const_c` (E0713, `return &local.inner;`
with `DropString: Drop`): the fn is declared inside `const LOCAL_REF: fn()
-> &'static str = { fn broken() .. broken };`. The const's block
initializer isn't supported and the const is unused, so `broken` is never
built or checked. (Its String deref, the earlier reason, is fixed.)

### Code after a `return` (E)

`rustc_nll_issue_54943` (rustc rejects): `return; let x = foo::<&'a
u32>();` with `fn foo<T: 'static>()`. rustc builds MIR for unreachable
code and borrowck checks it; rsc's builder lowers nothing after a
`return`, so the call (and its AscribeCall, which catches the same call
when reachable) never reaches borrowck.

### Deref and constants in places (S)

`rustc_nll_issue_30104` (false reject, E0596): `let (ref mut _head, ref
mut _tail) = **v;` with `v: &mut Wrap<_>` and `Wrap: DerefMut`. The
scrutinee's overloaded deref is `Deref::deref` (`_2 = &(*_1); _3 =
deref(move _2)`), then `&mut (*_3).0`; rustc picks `deref_mut` because
the bindings borrow the place mutably. The same holds for `&mut **v` in
rustc's own cases (fine in rsc); only the pattern's `ref mut` misses it.

`rustc_borrowck_suggestions_overloaded_index_without_indexmut` (an extra
E0515 at line 11, beside rustc's E0596): `const { &String::new() }`, an
inline const, is lowered as a plain block, so the reference is to a
temporary of the fn; rustc evaluates it at compile time, `&'static`.

### Associated types in annotations (S)

`rustc_nll_user_annotations_normalization` (E0597) and
`rustc_nll_user_annotations_ascribed_type_wf` (rustc rejects): a `let`
annotation or turbofish naming `<T as Trait>::Out`, whose `'static` is
visible only after normalization, or whose well-formedness needs the
impl's `&'static ()`. The annotation's lifetimes don't reach borrowck.

### Closures (S)

- `rustc_closures_2229_closure_analysis_capture_enum_field` (false
  reject, known, E0499): `let Color::RGB(ref mut r, _, _) = color;` in
  three closures. `Color` has one variant, so rule 1.1.1 keeps the
  downcast: each captures `(color as RGB).k`, disjoint. Sema captures
  `color` whole (`&mut _1`).
- The result of a closure call isn't tied to its captures: the body's
  SigRegions give the result fresh lifetimes, not the environment's slots
  (contract 4.3: `|| &x` returns the capture's lifetime). `let c = || &g;
  let r = c(); g = 2; r;` is accepted (rustc E0506), and so is
  `rustc_borrowck_issue_58776_borrowck_scans_children`, and so is
  `rustc_lifetimes_return_reference_local_variable_13497`
  (`local.iter().map(|l| l.trim()).collect()` returned: E0515).
- Capture kinds: `&uniq` for a deref of a `&T` (`|| set(&mut *x)`, x:
  `&isize`) and for a bare immutable local (`|| x = 1`); rustc's is a
  `&mut` (E0596/E0594). Borrowck checks a unique capture's place as a
  `&mut`'s but for the binding, so these are caught (E0596) whatever the
  kind.
- A closure in a match guard is built twice (two bodies, one in
  `ClosureDef::body`); borrowck knows a closure body by its `_1`, so the
  copy is fine there.
- Guard bindings: in a guard, rustc binds by reference, so moving
  (`let bar = foo;` in a closure) or mutably reborrowing one is E0507 /
  E0596 ("in pattern guard"); sema binds `_6 = &mut _1` directly.
  `rustc_nll_issue_27282_move_ref_mut_into_guard`, `_mutation_in_guard`,
  `_reborrow_ref_mut_in_guard`, `rustc_nll_match_guards_always_borrow`.

### Raw-pointer `==` (S)

`rustc_nll_type_check_pointer_comparisons` (rustc rejects): `x == y` on
`*mut &'a i32` and `*mut &'b i32` needs one type, so `'a == 'b`. rsc
lowers it to a call of the synthesized `rs.eq.N(&Self, &Self)`, whose
SigRegions (`fresh_regions`) give the two arguments' inner lifetimes
fresh and unrelated; rustc's `eq(&self, other: &Self)` shares Self's. With
Self's slots shared, the call relates the operands (invariantly under
`*mut`) and this is caught at the call. (Borrowck's own relation of the
operands of a pointer BinOp, 4dc0e2e, fired only inside `rs.eq.N`, where
those unrelated lifetimes made every `==` on a pointer to a reference a
false reject, G17: reverted.)

### Trait calls on a generic Self (S)

`rustc_borrowck_clone_on_ref` (`fn foo<T>`: `for v in list.iter() {
cloned_items.push(v.clone()) } list.push(..)`): E0502. In a generic
body a trait method call whose Self has a type parameter stays
`Callee::Trait` of the declaration even when the impl is already
selectable (`Iter<T>: Iterator`), so `next` returns `Option<Self::Item>`
with `Item`'s lifetimes fresh, not the impl's `&'a T` tied to `Iter<'a,
T>`: what `next` yields borrows nothing. Borrowck has no impl table
(Tcx), so the fix is sema's: give the selected impl method (as
`Callee::Generic`) when Self's impl is known. A miss only. The same
loop over a concrete `Vec<i32>` is caught.

### A trait's lifetime parameters in bounds (S, B)

`err_trait_lifetime_param_bound` and `_default` (rustc: "lifetime may not
live long enough"). G154 numbers a trait's lifetimes (`trait Get<'a>`)
first in its methods' signatures, as an impl's are. A bound's lifetime
arguments are erased, though (`T: Get<'a>`, `T: P<'static>`, and a default
body's own `Self: Get<'a>`), so a call to the declaration gets a fresh
`'a`: `fn f<'a, T: Get<'a>>(t: &T) -> &'static str { t.get() }` is
accepted. A miss only: a fresh region never adds a constraint. A call that
resolves to the impl (`p.word()` on `P<'a>`) is caught. The fix is a
bound carrying its lifetime arguments to the call's AscribeCall.

### Annotations on paths (S)

`rustc_nll_user_annotations_adt_brace_enums`, `_adt_brace_structs`, `_adt_nullary_enums`,
`_adt_tuple_enums`, `_adt_tuple_struct` (`SomeStruct::<&'static u32> {
t: &c }`), `_adt_tuple_struct_calls` (`let f = SomeStruct::<&'static
u32>; f(&c)`) and `_method_ufcs_1`, `_2` (`<&'static u32 as
Bazoom<_>>::method`): E0597, the lifetimes written in a struct
expression's or a UFCS path's type arguments aren't ascribed. The same
for associated consts named with lifetimes (`<() as Foo<'a>>::C`,
`A::<'a>::X` in a pattern: `_constant_in_expr_normalize`,
`_trait_item_1`, `_2`, `_3`, `rustc_nll_issue_58299`), and a fn item's
written type argument behind a reference (`&drop::<&'a i32>`,
`_promoted_annotation`).

`rustc_nll_do_not_ignore_lifetime_bounds_in_copy`, `_proj`: `impl Copy
for Foo<'static>` makes only `Foo<'static>` Copy. rsc takes every
`Foo<'a>` as Copy, so a second use of a moved `Foo<'a>` is accepted
(rustc: E0597, from the `'static` the copy needs).

### False rejects, routed (S)

From the 3.4 dyn import (batch 8), each with a known line:
- G126 (fixed in batch 9b, apart from one case): a turbofish
  `Box<dyn FnMut>` is still ascribed `+ 'static` in
  `rustc_regions_regions_nested_fns` (E0502). Its known line also notes
  borrowck's own gap, the E0521 into a higher-ranked dyn FnMut's argument.
  G124 and G127 are fixed in batch 9b.

## Borrowck's own

- A callee's return-only type parameters (G214 and G205, S and B, both
  deferred at P4): a type parameter that only the callee's return type
  names gets fresh regions tied to nothing. That covers the hidden
  parameter sema gives an impl's bound's associated type (`Skip<I>`'s
  `I::Item`, so every adapter's `next`), `collect`'s `B`, `Map`'s `B` (the
  closure's output), and `Into::into`'s `T`. rustc ties them by
  normalizing the projection or through the impl that proves the bound
  (`impl<'a> From<&'a str> for Tok<'a>`). So these are E0502/E0505 there
  and accepted here:
  - `let n = v.iter().skip(0).next().unwrap(); v.push(2); use(n)`
    (`err_ret_only_skip_next`; `filter`: `err_ret_only_for_loop`; an
    `impl Iterator` return: `err_ret_only_impl_iter`; `collect`:
    `err_ret_only_collect`; `map`: `err_ret_only_map_closure`);
  - `let t: Tok = s.as_str().into(); drop(s); use(t)`
    (`err_into_borrowing_from`, `err_conv_bound_links_regions`,
    `err_into_reflexive_borrow`, and L's `head.try_into()` to `&mut [u8;
    4]` in l-slice-ref-e0506).
  A direct `Tok::from(..)`, and `next` on a named `Iter<'a, T>`, are
  caught (their impl's own signature). A closure called directly
  (`let f = || &v[0]; let n = f(); v.push(2)`) is the same miss through
  its output.
  A borrowck-only fix (rsc-share/b-ret-only-param, branch
  rsc6/borrowck-g214-parked) ties such a parameter's regions to the input
  type parameters' part for part. It catches all of these but `map` and
  fixes `rustc_borrowck_clone_on_ref`, with 0 false rejects, at +1368 B
  board text: deferred, since misses rank below text. Misses only.
- Format arguments (G194): rustc's `format_args!` borrows every argument
  until its call; rsc's write_fmt reads each argument's place when its
  piece is formatted and then FakeReads them all, so a loan an argument
  holds stays live to the end. A non-scalar is formatted through a shared
  borrow (E0502, as rustc), but a scalar by value: a read, so E0503 where
  rustc says E0502 (`err_fmt_arg_scalar`; also `let x = &mut n;
  println!("{}", n); *x += 1;`). A borrow per scalar argument would make
  each one address-taken in codegen, so it's kept a wrong code.
  G239 (deferred at P4): rustc borrows each argument as it is evaluated,
  so a later argument's code can't take an earlier one mutably:
  `println!("{:?} {:?}", q, q.pop())` is E0502 there and accepted here
  (`err_fmt_arg_later_mut`, `err_fmt_arg_later_mut_call`). A fix that
  borrows a non-scalar place argument when a later argument has code
  (branch rsc6/borrowck-g239-parked, rsc-share/b-g239-fix) costs +404 B
  board text: misses only, so deferred.
- dyn (3.4.8): a dyn's arguments have no region slots (only the object
  lifetime), so a call through `dyn Fn(&i32) -> &i32` relates nothing:
  its untupled operands don't line up with `call(&self, Args)` and it is
  noted "unchecked" (misses only; rustc's is higher-ranked). The same
  for a `dyn Animal<&'a i32>`'s argument
  (`rustc_traits_object_issue_44454_1`), and for a closure coerced to
  `Box<dyn for<'z> FnMut(&'z isize) -> &'z isize>` that returns a capture
  (`rustc_lifetimes_closure_lifetime_bounds_10291`,
  `rustc_regions_regions_nested_fns`'s E0521).
- E0373 or E0597 for a capture loan whose local dies (decided after the
  3.4 import). rustc's E0373 needs one of two things. Either the blamed
  constraint is a `Return`, `CallArgument` or `OpaqueType` one, or the
  later use is the closure itself (a block whose value is the closure).
  Otherwise it says E0597: a closure assigned out of a block, pushed into
  an outer Vec, unsized into a `Box<dyn>` stored or passed (the cast, or
  the `let` annotation, is blamed), or returned as `impl Fn` (the opaque
  type). rsc says E0373 for every capture loan.
  - The cheap proxy, E0373 only when the loan reaches the return value
    or a universal region (`to_ret || univ`), nets zero on the corpus.
    It fixes `rustc_nll_closure_borrow_spans` and
    `err_for_closure_captures_item`. It breaks
    `rustc_unboxed_closures_unboxed_closure_region` and
    `..._diagnostics_borrowck_borrowck_3` (block values, which rsc's IR
    builds into the user local like an assignment). It still misses
    `rustc_unboxed_closures_unboxed_closures_failed_recursive_fn_1`'s
    annotated `'static`.
  - Kept as is (a wrong code only):
    `rustc_unboxed_closures_unboxed_closures_failed_recursive_fn_1` and
    `rustc_closures_2229_closure_analysis_diagnostics_borrowck_borrowck_4`
    (an `impl FnMut` return) are known lines.
- Opaque returns: rsc gives `impl Tr` its hidden type, so a local
  borrowed into one is E0515 here, as a returned reference. rustc blames
  the opaque type and says E0597
  (`rustc_regions_do_not_suggest_adding_bound_to_opaque_type`, known).

- Type-argument variance: every ADT type argument is taken as covariant
  (places.rs `AdtVariance`: only lifetime parameters get computed
  variances). rustc makes `V` in `Entry<'a, K, V>` invariant (its
  `&'a mut HashMap<K, V>`), so `m.entry(k).or_insert(&local)` on a
  `HashMap<u32, &'static i32>` is E0597 there and accepted here
  (`rustc_borrowck_return_local_binding_from_desugaring`, E0515, through
  `entry(key).or_insert(..).push(x)`). Computing it from std's fields
  would make rsc's `Vec<T>` and `HashMap<K, V>` (raw pointers inside)
  invariant where rustc's are covariant: false rejects. A miss only.

- Casts of fn items and fn pointers (`rustc_nll_mir_check_cast_reify`,
  `rustc_nll_mir_check_cast_unsafe_fn`): fn pointer types have no region
  slots. Giving them slots needs to know which of a fn pointer's regions
  are bound (`for<'r> fn(&'r u32)`, fresh at each call) and which are
  free (`fn(&'a u32)`): types are region-erased, so sema would have to
  say per occurrence, locals' inferred types included. Treating them all
  as free would be a false reject (one slot for every call through the
  pointer), so they stay misses.
- `rustc_lifetimes_lifetime_errors_ex1_return_one_existing_name_if_else_using_impl`
  (known): rsc E0621, rustc the general error. rustc gives no E0621 in a
  method of a trait impl; `FnDef` doesn't say a fn is one (not wanted for
  now: a wrong code only).
- Closures (docs/rsc-m6-closures-borrowck.md 3), by decision misses:
  - closure region requirements are accepted in the closure's body, not
    propagated to the creator, but for the environment reference: its
    lifetime is the call's own, so its outliving another universal region
    is an error there as in rustc (E0521 into a capture, "captured variable
    cannot escape `FnMut` closure body" or the general error into the
    result or 'static). Left as misses for M6, each needing more than
    borrowck has:
    - a parameter's borrow escaping into a capture (E0521, `|x: &i32|
      cell.set(x)`, `rustc_borrowck_regions_escape_bound_fn`, `_2`,
      `rustc_closures_closure_expected_type_expect_region_supply_region`, `_2`,
      `rustc_borrowck_regions_escape_unboxed_closure` (through a `&mut
      dyn FnMut(&isize)`),
      `rustc_nll_user_annotations_closure_substs`): an error only when the
      parameter's lifetime is higher-ranked (written `&T`, or from the
      expected `Fn` bound), not when it's inferred (`|x| v.push(x)` with
      `f(&a)`, fine in rustc); sema's SigRegions marks them all fresh, so
      telling them apart needs that from sema;
    - requirements between the captures' own regions, or a capture's and
      `'static` (`rustc_closures_2229_closure_analysis_unique_borrows_are_invariant_1`):
      propagated to the creator they relate its regions at the closure
      expression; that needs the body's results while the creator is
      checked, and borrowck checks bodies one at a time;
  - the FnMut env autoref is two-phase (`TwoPhaseMut`), as sema emits
    it; rustc takes no two-phase borrow for an overloaded call, so
    `c(f(&c))` is E0502 there and accepted here;
  - assigning to a by-value capture in a `move` closure whose variable
    isn't `mut` (rustc's E0594): the body sees only `(*_1).k`, and the
    closure table doesn't say whether the variable was `mut`
    (`rustc_nll_issue_46023`, part of `rustc_nll_closure_captures`,
    `rustc_unboxed_closures_unboxed_closure_immutable_capture`,
    `rustc_closures_closure_immutable_outer_variable`,
    `..._diagnostics_cant_mutate_imm`, `rustc_borrowck_borrowck_closures_unique`);
  - a closure's elided parameter lifetimes are fresh and unrelated,
    higher-ranked or not: a closure returning its parameter where the
    bound says the result can't name it (`rustc_regions_regions_escape_method`,
    `_escape_via_trait_or_not`, `_infer_call_3`, `_ret_borrowed`,
    `rustc_nll_issue_52534`, `rustc_nll_issue_58053`,
    `rustc_borrowck_cannot_return_ref_to_fn_param_in_filter_map` (E0515),
    `rustc_closures_return_value_lifetime_error`'s `max_by_key(|(_, v)|
    v)`; `rustc_closures_issue_113087`, a closure defined outside a loop
    whose parameter takes one lifetime across the iterations;
    `rustc_borrowck_issue_7573` (E0521), a `|id: &CrateId|` parameter
    pushed into a captured `Vec<&CrateId>`; `err_thread_scope_handle_escapes`,
    a `thread::scope` closure returning `s.spawn(..)`'s handle), and one `|y| y`
    called with two lifetimes (`rustc_nll_issue_48697`,
    `rustc_nll_promoted_closure_pair`, E0515);
  - codes: E0596 where rustc says E0594 for a capture that the body
    assigns (rather than borrows); and E0373 for a closure assigned to an
    outer variable in a block (`f = || x;`) or pushed out of a loop body
    (`fs.push(|| y)`), where rustc says E0597
    (`rustc_nll_closure_borrow_spans`, `err_for_closure_captures_item`), since the IR doesn't tell that
    from a block whose value is the closure (E0373 there).
- `rustc_borrowck_fn_ptr_lifetime_mismatch_with_impl_trait_arg`,
  `rustc_nll_mir_check_cast_closure` (a closure to `fn(&'a u32, &'b u32)
  -> &'a u32`) and `rustc_nll_user_annotations_issue_54124` (`let _:
  fn(&()) = |_: &'a ()| {}`): a fn pointer's lifetimes (no slots), as the
  casts above.
- `rustc_nll_match_on_borrowed` (known): `let n: Never; match n {}` is
  E0381 in rustc, which reads the scrutinee of a match with no arms. rsc
  skips every `FakeRead`, as rustc does for a scrutinee with arms
  (`match s { _ => {} }` after a move is fine). About 30 B (a FakeRead
  before `unreachable`); a miss, left for board text.
- `rustc_borrowck_slice_index_bounds_check_invalidation` (E0510):
  `x[{ x = y; 0 }][2]`, assigning the indexed place inside the index
  after its first bounds check. The IR doesn't keep rustc's fake borrow
  of the place across the index's evaluation.
- `rustc_nll_where_clauses_in_structs` (rustc rejects): `Foo { x, y }`
  with `struct Foo<'a: 'b, 'b>`: an aggregate's type isn't checked
  against its ADT's declared bounds (well-formedness at construction; a
  call's self type is). About 60 B; a miss, left for board text.
- `rustc_nll_issue_95272` (rustc rejects): `let f = check; f(x, y)` with
  `fn check<'a, 'b>(..) where 'a: 'b`: the bound isn't proven when a fn
  item is called through a variable.
