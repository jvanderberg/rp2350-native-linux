# rsc M6: plan, contract and working rules

M6 is Tier 2b (plan section 9): closures (Fn, FnMut, FnOnce, captures and
their borrow checking), `dyn Trait` and `Box<dyn Trait>`, HashMap,
`Iterator`, and `for` over iterators.

The base is plan commit 5d7cc70: M5 complete, with G's closures contract merged on top.
- every gate is green;
- board text is 554,020 B (541 KiB of 768). M5 alone was 549,800 B; the closures contract's borrowck and ty.rs arms add 4.2 KB;
- budgets in section 4 count from 554,020 B.

This note is the coordinator's. Workers read it before they start, and only
the coordinator changes it.

## 1. Working rules (every worker)

These come from M5, where most of the churn was workers negotiating shared
pieces directly and building on each other's stale messages.

1. **Own your files only** (section 2). If you need something in another
   worker's files, ask the coordinator. Never ask the other worker.
2. **Never message another worker.** All requests and reports go to the
   coordinator, who routes each one once.
3. **Contract files** (`src/ty.rs`, `src/ir/mod.rs`, `src/ir/print.rs`,
   `src/ir/validate.rs`) change only for an item in section 3.
   - Name the item in the commit message ("contract 3.1.4").
   - Anything else in them needs the coordinator's OK first.
4. **Branches.**
   - Keep one branch, named in your brief.
   - Base it on the plan head the coordinator names. Merge a newer plan
     head when told to; don't rebase.
   - Never rewrite a commit once you've reported it, never delete or
     recreate a branch, never push.
   - Report SHAs read from `git log -1 --format=%h`.
5. **Size.**
   - Each worker has a board-text budget (section 4).
   - Inside it, build without asking.
   - Before landing anything more than 500 B over its own estimate, tell the
     coordinator.
   - Report board text with every SHA (`build.sh --board`, the "text
     segment" line).
6. **Gates before every SHA you report.**
   - `cargo test`.
   - The thumbv7m lib build, with and without default features.
   - `harness/run.sh` (run-pass and borrowck), plus
     `harness/run.sh run-pass --regalloc=off`.
   - `std-tests/run.sh`.
   - If Docker is down, say which gates you couldn't run. Never restart
     colima or remove containers.
7. **Tests.**
   - Bless expected output from the harness oracle (`harness/run.sh
     run-pass --bless --only NAME`), never from a host rustc: the oracle is
     32-bit, so usize and isize differ.
   - Name new run-pass tests with your area's prefix (section 2) so names
     don't collide.
8. **Policy.** A false reject is worse than a missed error. Unsupported
   features say "unsupported" plainly. A known divergence from rustc is
   written down (KNOWN.md, or a comment at the site).
9. **Never touch the board.** No ssh, no flashing. Board runs are the
   coordinator's.

## 2. Workers and file ownership

| Worker | Branch | Owns | Test prefix |
|---|---|---|---|
| S (sema) | rsc6/sema | `src/sema/**`, `src/ir/build/**`, `src/syntax/**` | `closure_`, `dyn_`, `for_`, `iter_` |
| B (borrowck) | rsc6/borrowck | `src/borrowck/**`, `tests/borrowck/**`, `harness/import-rustc-tests.py` | `bc_` |
| C (codegen and runtime) | rsc6/codegen | `src/codegen/**`, `src/meta/**`, `runtime/**`, `src/driver.rs`, `src/bin/**`, `build.sh`, `harness/pack-board.sh`, `harness/bench*` | `cg_` |
| L (std-lite) | rsc6/std | `std/**`, `std-tests/**` | `std_` |

- Nobody else edits those files.
- `harness/run.sh`, `compare.py` and `in-container.sh` are the coordinator's.
  Ask for changes there.
- The fuzzer (`harness/fuzz/**`) belongs to worker Z (branch `rsc6/fuzz`,
  started at plan d6f011b). Z reports bugs to the coordinator, who routes them.
- L never edits compiler files. When std needs a hook (a lang item, a
  compiler-known trait, a derive), L asks the coordinator, who gives it to S
  with the exact shape.

## 3. The contract

### 3.1 Closures (frozen)

This is docs/rsc-m6-closures-borrowck.md section 4, items 1 to 13, merged
in 5d7cc70. Its ty.rs and ir parts are in the tree:
- `TyKind::Closure(ClosureId, parent args)`;
- `Tcx.closures` with `ClosureDef { upvars, kind, body, pending }`;
- `AggKind::Closure`;
- `BorrowKind::Unique`.

Owners:
- **S:** items 3, 4 (sema's side and the FnOnce shim), 5, 6, 9 to 13.
- **B:** item 2's checks, and section 2 and 3 of that note (creator and
  body).
- **C:** item 7 (layout, ZST, drop glue, and the shims as ordinary fns) and
  item 8 (the closure table in `.rmeta`, a FORMAT bump).

### 3.2 Iterators and `for` (frozen)

**std (L), in `std/iter.rs`, exported from the prelude:**
```rust
pub trait Iterator {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    // provided methods: see 3.2.3
}
pub trait IntoIterator {
    type Item;
    type IntoIter: Iterator<Item = Self::Item>;
    fn into_iter(self) -> Self::IntoIter;
}
impl<I: Iterator> IntoIterator for I { type Item = I::Item; type IntoIter = I; fn into_iter(self) -> I { self } }
```
L also provides:
- `std::slice::{Iter, IterMut}`, with `<[T]>::iter` and `iter_mut`, and
  IntoIterator for `&[T]`, `&mut [T]`, `&Vec<T>` and `&mut Vec<T>`;
- `std::vec::IntoIter<T>`, with IntoIterator for `Vec<T>`;
- `Range<T>`, an `{ start, end }` struct with Iterator for the integer
  types, written as one generic impl over a sealed `Step` trait in std.
  It's defined in std/iter.rs, and the compiler-bound `std::ops` source
  re-exports it as `std::ops::Range` with `pub use super::iter::Range;`.
  The Range lang id names that item. `RangeInclusive` comes later, if the
  corpus needs it. (Decided 2026-11-29, L's H2.)

std's files are flat: rsc embeds `std/*.rs` (stdsrc.rs STD_FILES), so the
new modules are std/iter.rs, std/hash.rs, std/borrow.rs and
std/collections.rs. L adds their four STD_FILES lines and the one OPS_SRC
line itself; that's its only exception to section 2.

**Compiler side (S):**
1. Lang ids for Iterator, `Iterator::next`, IntoIterator,
   `IntoIterator::into_iter` and Range: five ids after the current ones.
   S adds them, along with the FORMAT bump and format_pinned. The meta
   files are C's, so S sends C's part through the coordinator, or makes the
   mechanical bump itself when the coordinator says so.
2. `for pat in e { body }`:
   - When `e` is a range expression `a..b`, it stays as it is today:
     compiler-lowered, no std calls. The benchmarks depend on this. Keep
     it.
   - Anything else becomes rustc's desugaring: `match IntoIterator::into_iter(e)
     { mut it => loop { match Iterator::next(&mut it) { Some(pat) => body,
     None => break } } }`. Labels, `break` and `continue` behave as they do
     in today's range loop.
3. A range expression outside `for` and slicing, such as `(0..n).rev()` or
   `let r = 0..n;`, becomes `Range { start: a, end: b }` of std's Range
   type. Today that's unsupported.

**3.2.3 Provided Iterator methods (L):**
- Phase 1, with no closures: `count`, `last`, `nth`, `enumerate`, `zip`,
  `skip`, `take`, `step_by`, `chain`, `rev` (with a `DoubleEndedIterator`
  for slices, Range and vec's IntoIter), `sum` and `product` (with std's
  `Sum` and `Product` for the int and float types), `collect` into a Vec
  (`FromIterator` for `Vec<T>` and `String`), `min`, `max`, and
  `peekable`.
- Phase 2, once S's closures land: `map`, `filter`, `filter_map`, `fold`,
  `for_each`, `any`, `all`, `find`, `position`, `take_while`, `skip_while`,
  `flat_map`, `max_by_key`, `min_by_key`; and outside Iterator,
  `sort_by`, `sort_by_key`, `retain`, `Option::map`, `and_then`,
  `unwrap_or_else`, `ok_or_else`, `Result::map`, `map_err`.

Each method matches rustc's observable behaviour: which elements it visits,
its laziness, and in what order calls happen (a test with side-effecting
closures).

### 3.3 HashMap (frozen)

**std (L), in std/collections.rs, std/hash.rs and std/borrow.rs, as
`std::collections::HashMap` (and HashSet):**
- `std::hash::{Hash, Hasher}`, in core's shapes: `fn hash<H: Hasher>(&self,
  state: &mut H)`, `write`, `write_u8` … `write_usize`, `finish`.
- Hash impls for the ints, bool, char, str, String, `&T`, tuples up to 4,
  slices, Vec, Option and Box. Arrays wait for const generics, which are
  out of M6. `&a[..]` hashes as rustc's array does.
- One hasher, FNV-1a 64-bit with a fixed seed. Iteration order is not
  rustc's, so tests must not print it (plan section 7).
- HashMap with open addressing:
  - `new`, `with_capacity`, `insert` (returning the old value), `get`,
    `get_mut`, `contains_key`, `remove`, `len`, `is_empty`, `clear`;
  - the entry API: `entry().or_insert()`, `or_insert_with` (phase 2),
    `or_default`, and `and_modify` (phase 2);
  - `iter`, `iter_mut`, `keys`, `values`, `values_mut` and `into_iter`
    (phase 1, once 3.2's traits are in);
  - Index by `&K`, and Debug as `{k: v, ..}`.
- HashSet is a `HashMap<T, ()>`.
- Lookups by a borrowed form (`map.get("x")` on `HashMap<String, _>`) need
  `Borrow<Q>`. L writes `std::borrow::Borrow` with the impls `String: Borrow<str>`,
  `T: Borrow<T>`, and `Vec<T>: Borrow<[T]>`.

**Compiler side (S):** `#[derive(Hash)]` for structs and enums, as rustc
derives it (fields in order, and an enum's discriminant first as an isize),
synthesized like derive(PartialEq). That's lang ids for Hash and `Hash::hash`.

### 3.4 `dyn Trait` (drafted later, then frozen)

This comes after closures. S drafts its contract once closures are merged;
the coordinator reviews it, asks C for codegen review, then freezes it here.
It must cover:
- the type: `TyKind::Dyn` and what it names, with the trait and its
  arguments, and the vtable's method order including supertraits;
- object safety (E0038), with "unsupported" for the cases rsc leaves out;
- unsizing: `&T`, `&mut T` and `Box<T>` to `dyn`, as a CastKind and at
  coercion sites;
- the call: a virtual `Callee` with the receiver's data pointer and a
  method index;
- vtables, per plan section 3.4: `{drop, size, align, methods…}` in
  `.rodata`, made by mono per (concrete type, trait);
- drop of a `Box<dyn Trait>` through the vtable's drop and size;
- `Box<dyn Fn*>` and `&dyn FnMut`, the closures note's section 7;
- `.rmeta`, if std uses dyn.

## 4. Budgets (board text)

M5 left 537 KiB of the 768 KiB budget used.

| Worker | Estimate | Budget |
|---|---|---|
| S: closures (E's estimate) | 6–9 KB | 10 KB |
| S: for/IntoIterator, the range struct, derive(Hash) | 2–3 KB | 3 KB |
| S: dyn Trait | about 4 KB | set when the contract freezes |
| B: closures | about 3–4 KB | 5 KB |
| C: closure layout, shims, the rmeta closure table | about 2 KB | 3 KB |
| C: vtables, virtual calls, Box<dyn> drop | about 3 KB | set with 3.4 |
| L | 0 B (std is std.rmeta and libstd.a, on the SD card) | — |

L reports std.rmeta and libstd.a growth instead. Per-fn libstd.a members
keep that cost to programs that use the code.

## 5. Phases

- **Phase 1 (now, in parallel):**
  - S: closures (3.1), then `for` and IntoIterator (3.2.1–3), then
    derive(Hash).
  - B: closure borrowck (3.1), tested on testmir IR until S's closures
    merge, plus the rustc closure tests import (closures note section 5).
  - C: closure layout and ZST, the rmeta closure table, and the FORMAT bump
    (3.1.7–8). C can test these with hand-built IR and the testmir-style
    tests that lower_tests uses. Then C prepares the vtable and
    virtual-call lowering against the plan's section 3.4, without the type
    contract.
  - L: Iterator, IntoIterator, the slice, vec and Range iterators, phase-1
    adapters, Hash/Hasher, Borrow and HashMap (3.2, 3.3). L tests them in
    std-tests on the host first. They run through rsc in run-pass once S's
    `for` desugaring lands, which needs only `for`, not closures.
- **Phase 2 (after S's closures merge):**
  - L: the phase-2 adapters, plus sort_by and retain.
  - A fuzzer worker extends gen.py to closures and iterators.
  - S drafts 3.4.
- **Phase 3:** `dyn Trait` (S, C, then B for its few borrowck items).

The coordinator merges and gates in batches, then runs board smoke tests.
