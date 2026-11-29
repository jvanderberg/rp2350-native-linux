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

### Type annotations without Ascribe (E)

`rustc_nll_user_annotations_pattern_substs_on_{brace,tuple}_{struct,enum_variant}`,
`rustc_nll_user_annotations_method_ufcs_inherent_{1,2}`,
`rustc_nll_user_annotations_cast_static_lifetime`,
`rustc_nll_user_annotations_inherent_associated_constants`,
`rustc_nll_user_annotations_wf_self_type`: rustc says E0597 (or the general
error); the lifetimes written in patterns (`Foo::<'static> { .. }`), UFCS
paths (`A::<'a>::new`) and casts (`x as &'static u32`) reach borrowck only
through `StmtKind::Ascribe`, which sema emits for `let` annotations only.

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

## Sema crashes (E)

In the debug build (IR validation); the release build compiles them anyway:

- `rustc tests/ui/borrowck/borrowck-freeze-frozen-mut.rs`: "invalid IR for
  rs.main: bb1[0]: type mismatch: checked operands". `slice.data[0] += 4`
  with `slice: MutSlice<'_, i32>` (a generic struct's `&mut [T]` field):
  the checked add's operand keeps `T` unsubstituted.
- `rustc tests/ui/nll/user-annotations/adt-tuple-struct-calls.rs`: "an
  aggregate with the wrong number of fields".

## Borrowck's own

- `rustc_pattern_bindings_after_at_copy_and_move_mixed` (a MISS: rustc says
  E0382 at 16:9). `let a @ NC(b, c @ NC(d, e)) = NC(C, NC(C, C));`: the IR
  is now rustc's order (`_9 = move _1.1; _10 = move _1;`, sema binds a
  subpattern's bindings first), but `_1` is the initializer's temporary,
  and `MovePaths::build` tracks a temporary only when it is dropped, so the
  move of the partly moved `_1` isn't seen. With a variable (`let x = ..;
  let a @ .. = x;`) rsc gives the E0382.

- `rustc_borrowck_borrowck_assign_to_andmut_in_borrowed_loc` (known): rsc
  E0503, rustc E0503 and E0506 for `*y.pointer += 1` (y mutably borrowed).
  rsc reports one access error per (place, span), as rustc's
  `access_place_error_reported`, which matches `x += 1`, `x.0 += 1` and
  `*r += 1` (one error each in rustc); for a deref after a field rustc gives
  both, with the same place and span in its MIR. The rule is not found.
- `rustc_lifetimes_lifetime_errors_ex1_return_one_existing_name_if_else_using_impl`
  (known): rsc E0621, rustc the general error. rustc gives no E0621 in a
  method of a trait impl; `FnDef` doesn't say a fn is one (not wanted for
  now: a wrong code only).
- Misses, borrowck's: variance through fn-pointer fields (fn pointer types
  have no region slots: `rustc_regions_regions_variance_*`, four, staying
  misses); lifetime and well-formedness requirements of callee types and
  `T: 'a` (about eight, with M5 step 2's `T: 'a`).
