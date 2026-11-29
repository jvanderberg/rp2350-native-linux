# Known borrowck-corpus bugs

Bugs the borrowck corpus shows, mostly from the `rustc_*` programs (imported
from rustc's UI tests by `harness/import-rustc-tests.py`). A test rsc gets
wrong carries `//@ known: OWNER: REASON`: `harness/run.sh borrowck` prints it
as `KNOWN` and doesn't fail on it; once it passes it prints `FIXED` and
fails, so the line gets removed (and the entry here). Line numbers are those
of the files in `tests/borrowck/`; `rustc tests/ui/...` names the original
for those not imported.

## Missed errors (sema's IR)

### IndexMut's autoref after the index (E)

(The Box, Vec and String deref misses are gone: std's Deref/Index impls are
real calls since H's std-deref, and a Box's contents are `(*_b)` since M5
step 5b, f4f6efd.)

`rustc_borrowck_suggest_local_var_for_vector` and
`rustc_borrowck_suggest_storing_local_var_for_vector` (E0502):
`vec[vec.len() - 1] = 123`. Sema evaluates the index, `vec.len() - 1`, and
then takes `&mut vec` for `IndexMut::index_mut`. rustc takes the `&mut`
first (no two-phase for an index autoref), so its `vec.len()` borrows
`vec` while that `&mut` lives.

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

## Borrowck's own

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
