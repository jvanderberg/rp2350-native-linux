# rsc/tests: the corpus

Run by [`../harness/run.sh`](../harness/README.md). Owner: the infra
workstream. Cargo doesn't build anything here: it only looks for
`tests/*.rs` and `tests/*/main.rs`, and there are none (don't name a
corpus file `main.rs`).

## run-pass/

Tier 1 programs, each small and about one thing, plus a few larger ones
(`big_*`: a tokenizer, a calculator, life, sorts, a bank, matrices, an
RNG with statistics). Each starts with

```rust
//@ milestone: M1
```

the milestone that first has everything it uses (plan section 9). M1 is
`fn`, `let`, `mut`, `i32`, bool, `&str` literals, `if`/`while`/`loop`
(with labels and `break` values), calls and `println!`/`print!`/`eprintln!`
with `{}` and `{:?}` on integers, bool and `&str`. M2 adds the rest of
Tier 1: structs, tuples, arrays and slices, `for` over ranges, impl
methods, enums, `match`, Option/Result and `?`, the integer types, floats,
casts, consts, format specs, and the panics (overflow, bounds, division
by zero, `panic!`, `assert!`).

Beside each `NAME.rs`, the oracle's results: `NAME.stdout`, and
`NAME.outcome`, one of

```
class=0
class=101 panic=LINE:COL
class=other status=N
```

Regenerate them with `harness/run.sh run-pass --bless` after changing a
test, and check the diff.

A test can also bound the text of rsc's object (its executable
sections), so that a lowering that grows faster than the program fails:

```rust
//@ max-text: 65536
//@ max-text-v0: 131072
```

the first for the default lowering, the second under `-Z regalloc=off`.

The comparison is of outcomes (`harness/compare.py`): stdout with
integers and text exact but floats compared as values, equal as f64 or
after rounding both to f32. It doesn't know a number's type, so an f64
printed with only f32 precision passes too: a known leniency, accepted.
The status is compared by class and a panic by `LINE:COL`, not wording.

The M1 to M3 programs keep to what Tier 1 will have: no generics, traits,
closures, iterators other than ranges, `Vec` or `String`, no derives, and
no structs with lifetime parameters (indexes instead). From `&str`: `len`,
`is_empty`, `as_bytes`, slicing and `==`. Primitive associated consts
(`i32::MAX`) are used; primitive methods (`wrapping_mul`, `abs`) are not.
`debug_compound` prints tuples, arrays, slices, Option and Result with
`{:?}`, which needs built-in Debug for them.

The M5 programs add generics, traits and `impl Drop` (trait_*, generic_*,
drop_*). The `std_*` group, from std-lite's workstream (rsc/std,
rsc/std-tests), uses std-lite: `Box`, `Vec`, `String`, `Option`/`Result`
methods, and panics from inside std (their `LINE:COL` is the caller's,
through `#[track_caller]`). rsc/std-tests/run.sh also runs them against
std-lite under rustc.

Values that rustc would reject at compile time (`i32::MAX + 1`, a
constant index out of bounds) come in through function parameters.

## borrowck/

Accept/reject cases from plan 5.2, each with

```rust
//@ milestone: M3
//@ expect: E0502        (or: accept; reject for an error without a code; E0499, E0506)
```

checked against `rustc --emit=metadata`. Two of them (`vec_index_then_push`
and `two_phase_push_len`, the plan's textbook cases) use `Vec` and are M5;
`two_phase_method_ok` is the same two-phase case with a user method, for M3.

On top of the textbook cases, `ok_*` programs are accepted ones (NLL
patterns that must not be false rejects: borrows ending before a
reassignment, borrows in loop bodies, early returns of borrows, match arms
borrowing different fields, `if let` on `&mut` Options, two-phase method
calls, reborrows through fields, slices) and `err_*` programs each give one
of rustc's borrowck codes. Their `//@ expect:` lines come from the oracle.
`*_lt_*` programs use structs and enums with lifetime parameters (M3):
borrows held by a struct, slices handed out by a tokenizer struct,
`Tok<'a>` matched, and the errors a struct's borrow causes.
`generic_copy_param_ok` and `err_generic_param_moved_twice` (M5) are
borrowck on a generic body: a `T: Copy` value used twice is copied, a
plain `T` is moved.
`rustc_*` programs come from rustc's own UI tests (rust-lang/rust at the
pinned toolchain's commit, MIT/Apache-2.0), imported by
`harness/import-rustc-tests.py` from a checkout made by
`harness/fetch-rustc-tests.sh` (`tests/ui/borrowck`, `nll`, `moves`,
`regions`, `lifetimes`, `pattern`, `mir` and other directories of plain
programs): those rsc's subset can express, with rustc's `//@` directives
and `//~` annotations removed, blessed against the oracle. Re-running the
import rewrites them all; its report (`target/rustc-import/report.txt`)
lists what was skipped and why.
`stress_1k.rs` is a generated 1,000-line, function-heavy accepted program
for borrowck's time and memory (`cargo test --release --lib
borrowck::tests::measure_files -- --ignored --nocapture`).
