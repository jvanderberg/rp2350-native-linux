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

### Annotations on paths (S)

`rustc_nll_user_annotations_adt_brace_enums`, `_adt_brace_structs`, `_adt_nullary_enums`,
`_adt_tuple_enums`, `_adt_tuple_struct` (`SomeStruct::<&'static u32> {
t: &c }`) and `_method_ufcs_1`, `_2` (`<&'static u32 as
Bazoom<_>>::method`): E0597, the lifetimes written in a struct
expression's or a UFCS path's type arguments aren't ascribed.

### False rejects, routed (S)

- G100: a signature naming `Self::Item` (`fn next(&mut self) ->
  Option<Self::Item>`, `type Item = &'a T`) gets the elided-output
  lifetime (`&mut self`'s) for the item's slot instead of the impl's
  `'a`, so two kept `next()` results are E0499. Spelled `Option<&'a T>`
  it is accepted. `ok_port_linked_list`.

## Borrowck's own

- dyn (3.4.8): a dyn's arguments have no region slots (only the object
  lifetime), so a call through `dyn Fn(&i32) -> &i32` relates nothing:
  its untupled operands don't line up with `call(&self, Args)` and it is
  noted "unchecked" (misses only; rustc's is higher-ranked). A capture
  loan unsized into a `'static` object in a `let` is E0373 here where
  rustc says E0597 ("cast requires that `x` is borrowed for `'static`"):
  telling the cast's `'static` from a call argument's (`spawn`, E0373)
  needs per-loan reachability borrowck doesn't keep.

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
    `..._diagnostics_cant_mutate_imm`, `rustc_borrowck_borrowck_closures_unique`);
  - a closure's elided parameter lifetimes are fresh and unrelated,
    higher-ranked or not: a closure returning its parameter where the
    bound says the result can't name it (`rustc_regions_regions_escape_method`,
    `_escape_via_trait_or_not`, `_infer_call_3`, `_ret_borrowed`,
    `rustc_nll_issue_52534`, `rustc_nll_issue_58053`,
    `rustc_closures_return_value_lifetime_error`'s `max_by_key(|(_, v)|
    v)`; `rustc_closures_issue_113087`, a closure defined outside a loop
    whose parameter takes one lifetime across the iterations;
    `rustc_borrowck_issue_7573` (E0521), a `|id: &CrateId|` parameter
    pushed into a captured `Vec<&CrateId>`), and one `|y| y`
    called with two lifetimes (`rustc_nll_issue_48697`,
    `rustc_nll_promoted_closure_pair`, E0515);
  - codes: E0596 where rustc says E0594 for a capture that the body
    assigns (rather than borrows); and E0373 for a closure assigned to an
    outer variable in a block (`f = || x;`) or pushed out of a loop body
    (`fs.push(|| y)`), where rustc says E0597
    (`rustc_nll_closure_borrow_spans`, `err_for_closure_captures_item`), since the IR doesn't tell that
    from a block whose value is the closure (E0373 there).
- `rustc_borrowck_fn_ptr_lifetime_mismatch_with_impl_trait_arg`: a fn
  pointer's lifetimes (no slots), as the casts above.
- `rustc_nll_where_clauses_in_structs` (rustc rejects): `Foo { x, y }`
  with `struct Foo<'a: 'b, 'b>`: an aggregate's type isn't checked
  against its ADT's declared bounds (well-formedness at construction; a
  call's self type is). About 60 B; a miss, left for board text.
- `rustc_nll_issue_95272` (rustc rejects): `let f = check; f(x, y)` with
  `fn check<'a, 'b>(..) where 'a: 'b`: the bound isn't proven when a fn
  item is called through a variable.
