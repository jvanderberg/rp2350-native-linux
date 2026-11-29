# Known borrowck-corpus bugs

Bugs the borrowck corpus shows, mostly from the `rustc_*` programs (imported
from rustc's UI tests by `harness/import-rustc-tests.py`). A test rsc gets
wrong carries `//@ known: OWNER: REASON`: `harness/run.sh borrowck` prints it
as `KNOWN` and doesn't fail on it; once it passes it prints `FIXED` and
fails, so the line gets removed (and the entry here). Line numbers are those
of the files in `tests/borrowck/`; `rustc tests/ui/...` names the original
for those not imported.

## Missed errors (sema's IR)

### Statics (E)

`rustc_borrowck_borrowck_assign_to_constants` (E0594),
`rustc_borrowck_borrowck_move_out_of_static_item`,
`rustc_borrowck_issue_17718_static_move`,
`rustc_borrowck_move_in_static_initializer_issue_38520` (E0507): a `static`
is lowered as an inlined constant, so `FOO = 6` assigns a fresh temporary
and a move out of `BAR` moves a copy. Borrowck needs statics as places
(rustc: `*&STATIC`, an immutable place unless `static mut`).

### Box, Vec and String derefs lowered through raw pointers (E)

Box's deref is lowered as a deref of its raw field (`*_1.0`), and Vec's and
String's deref and indexing as a fat raw pointer built from the fields
(`_9 = *mut [T] from (copy (*_2).0, copy (*_2).2); _10 = &(*_9)`). A loan
through a raw pointer is not tracked, and a raw place's mutability is not
its owner's, so borrowck loses the borrow of the Box or Vec, its
mutability, and moves out of the Box:

- E0596, a `&mut` through an immutable binding:
  `rustc_borrowck_borrow_immutable_deref_box`,
  `rustc_borrowck_borrowck_borrow_immut_deref_of_box_as_mut`,
  `rustc_borrowck_writing_to_immutable_vec`, and
  `rustc_borrowck_borrowck_issue_14498` (known, E0594).
- E0502, E0499 and E0505, a loan of the owner that never reaches the
  result: `rustc_borrowck_borrowck_bad_nested_calls_free`,
  `rustc_borrowck_borrowck_bad_nested_calls_move`,
  `rustc_borrowck_borrowck_borrow_from_owned_ptr`,
  `rustc_borrowck_borrowck_no_cycle_in_exchange_heap`,
  `rustc_borrowck_borrowck_unary_move`,
  `rustc_borrowck_immutable_borrow_prevents_mut_method`,
  `rustc_borrowck_suggest_local_var_for_vector`,
  `rustc_borrowck_suggest_storing_local_var_for_vector`,
  `rustc_regions_regions_adjusted_lvalue_op` and `vec_index_then_push`.
- E0515, E0597 and E0716, a reference out of the owner that outlives it:
  `rustc_regions_regions_infer_borrow_scope_too_big`,
  `rustc_borrowck_borrowck_borrowed_uniq_rvalue_2`, and
  `rustc_regions_regions_pattern_typing_issue_19552` (`[&*line]`; it also
  needs `T: 'static`, `SigRegions.param_bounds`).
- Wrong codes (known): a move out of a Box's contents is E0507 through
  the raw deref, where it should be "not supported in rsc" until Box moves
  are designed: `rustc_borrowck_borrowck_box_sensitivity`,
  `rustc_borrowck_borrowck_move_from_subpath_of_borrowed_path`,
  `rustc_moves_moves_based_on_type_cyclic_types_issue_4821`. Vec indexing
  as built-in slice indexing gives E0508 for rustc's E0507 (the overloaded
  `Index`): `rustc_binding_issue_40402_1` and `_2`.

rustc lowers these as calls of `Deref::deref` / `DerefMut::deref_mut` /
`Index::index` / `IndexMut::index_mut` (Box's deref built in, as a place
of the Box's own), whose signatures tie the result's region to the
autoref of the owner. Any lowering that borrows the owner (`&v` / `&mut
v`, two-phase where rustc's is) and gives the result that borrow's region
lets borrowck see all of these.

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

`rustc_nll_user_annotations_inherent_associated_constants` and
`rustc_nll_user_annotations_wf_self_type`: rustc rejects.
`rustc_nll_issue_55401`: `let (ref y, _z): (&'a u32, u32) = (&22, 44);`
then `*y` returned as `&'static u32`; the annotation on a pattern with a
`ref` binding isn't ascribed. Lifetimes written
in casts, pattern paths and UFCS paths are ascribed now (`StmtKind::Ascribe`);
these two need well-formedness of an inherent associated const's impl
(`A::<'a>::IC` with `impl A<'static>`) and the implied bounds of a
`Self` type's where clause.

### Lifetimes written at a call (deferred until after M5 step 5)

`rustc_nll_issue_54943` (`foo::<&'a u32>()`, `fn foo<T: 'static>()`),
`rustc_regions_regions_bounded_method_type_parameters`
(`Foo.some_method::<&'a isize>()`, `A: 'static`),
`rustc_regions_multiple_sources_for_outlives_requirement`
(`outlives_indir::<'_, 'b, _>(&mut 1u32)` with `'a: 'b, T: 'a`, E0716) and
`rustc_regions_issue_28848` (`Foo::<'a, 'b>::xmute(u)`): rustc rejects. The
lifetimes written in a call's generic arguments never reach borrowck:
`Callee::Generic(f, args)` has region-erased types. (A call whose result
is `Self`, `A::<'a>::new(..)`, is ascribed on the result since 3416ef1:
`method_ufcs_inherent_1` and `_2` pass.) The first three need
`SigRegions.param_bounds` too (borrowck uses it since b91e797; sema fills
it after statics); 28848 also needs the impl's self type's bounds
(`Foo<'a, 'b>` with `'b: 'a`).

The agreed shape (coordinator, E and G), a statement just before the
call, in the same block, applying to that block's `Call` terminator:

```rust
StmtKind::AscribeCall {
    lts: Vec<u32>,         // per callee lifetime param (its SigRegions numbering 1..=count): the caller's region written (0 'static, n the caller's lifetime n, u32::MAX none, `'_` or elided)
    targs: Vec<Vec<u32>>,  // per callee type param: its argument's region slots in Ascribe's slot rule (empty = none written)
}
```

Emitted only when something is named; instantiation strips it, like
`Ascribe`. Contract commit (ir/mod.rs, print, validate, meta): G; sema
fills it (`ascribe_slots`, `ascribe_path_slots`): E; borrowck: `lts[k]`
makes the call's instantiated lifetime k equal to the region written,
`targs[n]` relates Param(n)'s fresh lifetimes to the slots written, as
`Ascribe` does.

### No false edges between match arms (H)

`rustc_nll_match_cfg_fake_edges` (known: E0381 at 74, 81, 88 and E0382 at
18, 26, 34, 40, 101, 116, where rsc gives only 32 and 38) and
`rustc_borrowck_borrowck_drop_from_guard` (E0382: `drop(my_str)` in a
guard that fails, then `foo(my_str)` in a later arm) need the same false
edges as the two below.

`rustc_nll_match_cfg_fake_edges2` (a MISS: rustc says E0503 at 12:5, the
`match`). `let r = &mut y.1; match y { (false, true) => {} (true, _) =>
drop(r), (false, _) => {} }`: rsc's decision tree reads `y.1` only when
`y.0` is false, and from there `drop(r)` can't be reached, so the read
doesn't conflict with a live loan. rustc's match lowering adds a FalseEdge
from each arm's pre-binding block to the next arm's, so borrowck doesn't
depend on the order the patterns are tested in: `drop(r)` is reachable
after the read of `y.1`. The IR has no FalseEdge terminator (`TermKind`
would need one: a goto for code generation, both targets for borrowck); a
contract change, then sema emits it in `ir/build/matches.rs`.

The same gap, per line, in `rustc_nll_match_guards_partially_borrow` (its
code set matches): rustc's E0510 at 316 and 327 (`match b { &_ => (), &_
if { b = &true; false } => (), &b => () }`) is in a guard rsc never builds,
because the first arm is irrefutable and the decision tree drops the arms
after it. With false edges every arm, guard included, is lowered and
reachable for borrowck.

### Temporary scopes (H)

`rustc_borrowck_array_disjoint_borrows_issue_135671` (known, a false
reject): rsc E0716 at 25:22 for `let slice = &mut [(0, 0)][..];`, whose
temporary rustc extends to the enclosing block.

### std-lite impls a derive needs (H)

Two false rejects since derive requirements are checked where the type is
defined (E, 8d5b207): `rustc_borrowck_borrowck_multiple_borrows_interior_boxes`
(derive(Clone) over `Option<Box<Foo>>` needs `impl<T: Clone> Clone for Box<T>`)
and `rustc_pattern_issue_110508` (derive(PartialEq, Eq) over `Vec<()>` needs
PartialEq/Eq for `Vec<T>`). Both go when std-lite has those impls.

## Borrowck's own

- E0713 (a borrow that is returned, or must outlive the function, out of a
  field of a value whose `Drop` runs at the end of the function) is not
  implemented: `rustc_nll_issue_52059_report_when_borrow_and_drop_conflict`
  (known: rsc gives its E0509 but not the E0713 at 15:5, 19:13, 23:21),
  `rustc_borrowck_borrowck_fn_in_const_c`, `rustc_nll_enum_drop_access`,
  `rustc_nll_issue_31567`. The parameter's drop at the exit is a use of the
  loan; drop-liveness has it for locals with a StorageDead, not for a loan
  that must outlive a universal region.
- A loan that must outlive a universal region when the function has no
  exit (`panic!()` or `loop {}` after it): rustc E0597, rsc nothing, since
  rsc checks it at a StorageDead or the return, neither reached.
  `rustc_borrowck_borrowck_local_borrow_with_panic_outlives_fn` (rustc's
  error is on the unwind path, which rsc doesn't have: panic=abort) and
  `rustc_nll_issue_46036` (`loop {}`).
- Casts of fn items and fn pointers (`rustc_nll_mir_check_cast_reify`,
  `rustc_nll_mir_check_cast_unsafe_fn`): fn pointer types have no region
  slots, like the variance misses below.

- `rustc_lifetimes_lifetime_errors_ex1_return_one_existing_name_if_else_using_impl`
  (known): rsc E0621, rustc the general error. rustc gives no E0621 in a
  method of a trait impl; `FnDef` doesn't say a fn is one (not wanted for
  now: a wrong code only).
- Misses, borrowck's: variance through fn-pointer fields (fn pointer types
  have no region slots: `rustc_regions_regions_variance_*`, four, staying
  misses); well-formedness requirements of callee types (an impl's self
  type's bounds, `regions_creating_enums3/4`,
  `regions_free_region_ordering_caller`). `T: 'a` at calls is in borrowck
  (`SigRegions.param_bounds`, b91e797), waiting for sema to fill it.
