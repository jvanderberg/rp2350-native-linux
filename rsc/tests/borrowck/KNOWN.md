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

### Type annotations sema doesn't ascribe (E)

`rustc_nll_user_annotations_inherent_associated_constants` and
`rustc_nll_user_annotations_wf_self_type`: rustc rejects. Lifetimes written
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

### No false edges between match arms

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

## Borrowck's own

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
