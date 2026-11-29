# Known borrowck-corpus bugs

Bugs the borrowck corpus shows, mostly from the `rustc_*` programs (imported
from rustc's UI tests by `harness/import-rustc-tests.py`). A test rsc gets
wrong carries `//@ known: OWNER: REASON`: `harness/run.sh borrowck` prints it
as `KNOWN` and doesn't fail on it; once it passes it prints `FIXED` and
fails, so the line gets removed (and the entry here). Line numbers are those
of the files in `tests/borrowck/`; `rustc tests/ui/...` names the original
for those not imported.

## False rejects (sema's IR)

### @-binding order (H)

`rustc_pattern_bindings_after_at_bind_by_copy` (known): rsc says E0382 at
67:25 and 76:28/76:40; rustc accepts.

`x @ B { b, .. }` with `B` not Copy and its field type `C` Copy. The IR moves
the whole value into `x` first and then copies `b` out of the moved place:

```
_5 = move (_1 as Some).0;     // x
_6 = copy (_1 as Some).0.1;   // b: use after move
```

rustc binds the subpattern's bindings (copies, or borrows) before the
by-value @-binding. Fix in `ir/build/matches.rs`: bind the subpattern first.
`rustc_pattern_bindings_after_at_copy_and_move_mixed` (a MISS: rustc says
E0382) probably has the same cause seen from the other side.

### Match-guard fake borrows (H)

`rustc_nll_match_guards_partially_borrow` (known; its code set happens to
overlap rustc's, but per line):

- rsc only (false rejects, in functions rustc accepts): E0510 at 15, 23, 80,
  91; E0502 at 147, 160;
- rustc only (missed): E0510 at 199, 215 (a mutable borrow of `x.0` in a
  guard), 316, 327;
- 227, 237: rsc E0510 where rustc says E0506.

The contract (f50ebf0) has sema emit `_t = &fake scrutinee` before the first
guard, unconditionally. rustc fake-borrows only the places the arm's
patterns have tested before its guard (and their Deref prefixes, shallow):

- `match q { _ if { q = 1; false } => (), _ => () }`: nothing is tested, no
  fake borrow, accepted;
- `let h = &mut s; match s { _ if { *h = !*h; false } => (), true => (),
  false => () }`: `s` is not read until after that guard, accepted.

So the fake borrows need to be per arm: the places tested on the way to
that arm's guard.

### Pattern complexity (H)

`rustc tests/ui/pattern/complexity_limit.rs` (not imported: rustc rejects
it): the release `rsc-host` does not finish (over 10 s; the importer now
gives rsc 60 s). rustc stops with "reached pattern complexity limit"; sema's
match lowering needs a limit of its own.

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

### `let _ = place` emits nothing

`rustc_match_privately_uninhabited_issue_137999` (a MISS: rustc says E0503
at 26:30 and 37:11, both this). In `f2`, `let r = &mut *x; match x {
Test::A(_, _) => {} _ => {} } let _ = r;`: the IR has no statement for
`let _ = r;`, so `r` is dead before `discriminant((*_1))` is read and the
loan has ended. rustc emits `PlaceMention(r)` there, a use for liveness
(and no init or access check). In `f1`, `let _ = *r1;` likewise. With `let
_u = *r1;` and `drop(r)` instead, rsc gives both of rustc's errors. Fix in
sema: lower `let _ = PLACE;` (and `_ = PLACE;`) to `FakeRead(PLACE)`,
which borrowck already treats that way (a use for liveness, no init check
since 31398b9).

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

## Sema crashes (E)

In the debug build (IR validation); the release build compiles them anyway:

- `rustc tests/ui/borrowck/borrowck-freeze-frozen-mut.rs`: "invalid IR for
  rs.main: bb1[0]: type mismatch: checked operands". `slice.data[0] += 4`
  with `slice: MutSlice<'_, i32>` (a generic struct's `&mut [T]` field):
  the checked add's operand keeps `T` unsubstituted.
- `rustc tests/ui/nll/user-annotations/adt-tuple-struct-calls.rs`: "an
  aggregate with the wrong number of fields".

## Borrowck's own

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
