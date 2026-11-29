# std-lite

The standard library rsc ships (plan section 7; M5 design note
`docs/rsc-m5-sema.md` on `rsc/sema`, section 3). It is Rust source in
rsc's subset. Each `NAME.rs` here is the module `std::NAME`, and the
files reach each other only through `super::` paths. `prelude.rs` is the
implicit prelude. rsc embeds `std/*.rs` and never reads `host/`. Owner: workstream H; the interface was agreed with E
(2026-11-28).

| File | Contents |
|---|---|
| `boxed.rs` | `Box<T>` (`T: Sized`): `new`, `into_raw`, `from_raw`; `Deref`/`DerefMut` (`*b` itself is built in) |
| `vec.rs` | `Vec<T>` `{ptr, cap, len}`: `new`, `with_capacity`, `push`, `pop`, `len`, `is_empty`, `capacity`, `reserve`, `reserve_exact`, `clear`, `truncate`, `get`, `get_mut`, `first`, `last`, `insert`, `remove`, `swap_remove`, `split_off`, `as_slice`, `as_mut_slice`, `as_ptr`, `as_mut_ptr`; `Deref`/`DerefMut` to `[T]`, `Index`/`IndexMut<usize>`; `extend_from_slice` for `T: Copy`; `Drop` |
| `string.rs` | `String` (a `Vec<u8>`): `new`, `with_capacity`, `from(&str)`, `push`, `push_str`, `pop`, `truncate`, `as_str`, `as_bytes`, `into_bytes`, `as_mut_vec`, `len`, `is_empty`, `capacity`, `reserve`, `clear`; `Deref` to `str`. `ToString` for every `Display` type (`format!("{}", self)`) |
| `option.rs` | `Option<T>`: `is_some`, `is_none`, `unwrap`, `expect`, `unwrap_or`, `ok_or`, `as_ref`, `as_mut`, `take`, `replace`, `insert`, `get_or_insert`, `and`, `or`, `xor`; `copied` on `Option<&T>` |
| `result.rs` | `Result<T, E>`: `is_ok`, `is_err`, `ok`, `err`, `as_ref`, `as_mut`, `unwrap_or`, `and`, `or`; `unwrap`, `expect` (`E: Debug`); `unwrap_err`, `expect_err` (`T: Debug`) |
| `mem.rs` | `drop`, `replace`, `swap`; `size_of`, `align_of` and `forget` re-exported |
| `slice.rs` | `SliceExt<T>` for `[T]`: `first`, `last`, `first_mut`, `last_mut`, `get`, `get_mut`, `swap`, `reverse`, `split_at`. `SliceCopyExt<T>` (`T: Copy`): `to_vec`, `fill`, `copy_from_slice` |
| `str.rs` | `StrExt` for `str`: `is_char_boundary`, `starts_with`, `ends_with`, `find`, `contains`, `trim`, `trim_start`, `trim_end`, `eq_ignore_ascii_case`, `to_ascii_uppercase`, `to_ascii_lowercase`, `repeat`, `to_owned` (`&str` patterns only); UTF-8 helpers |
| `prelude.rs` | `Box`, `Vec`, `String`, `Option`/`Some`/`None`, `Result`/`Ok`/`Err`, `drop`, `ToString`, the extension traits |
| `host/` | rustc only, never embedded: `lib.rs` (the `stdlite` crate root, core's trait modules, `vec!` as rsc lowers it, and `format!` into std-lite's String), `intrinsics.rs` (the shim), `fmt.rs` (core::fmt), `impls.rs` (host trait impls, String as `format!`'s sink) |

Behaviour follows std 1.97, including the observable details: panic
messages and caller locations, drop order, and `capacity()` (RawVec's
growth: `max(2·cap, needed, 8 / 4 / 1 by element size)`; exact for
`with_capacity`, `String::from` and `reserve_exact`; `usize::MAX` for a
zero-sized `T`).

## The subset it uses

- Generic fns and ADTs, `impl<T: Copy>`, `impl<T, E: Debug>`, and
  `impl<'a, T: Copy> Option<&'a T>`.
- Traits with a type parameter, implemented for the unsized types
  (`impl<T> SliceExt<T> for [T]`, `impl StrExt for str`).
- `impl<T> Drop`; Clone for String, `Vec<T: Clone>` and `Box<T: Clone>`;
  PartialEq for String (with `str` and `&str`, both ways), `Vec<T:
  PartialEq>` and `Box<T: PartialEq>`; Eq for String, `Vec<T: Eq>` and
  `Box<T: Eq>`; Default for String and `Vec<T>` (Option's is rsc's),
  `From<&str>` for String. The traits are rsc's compiler-bound
  `std::clone`, `std::cmp`, `std::default` and `std::convert`, named
  `super::clone::Clone`, `super::cmp::PartialEq` and so on.
- Deref and DerefMut for Vec (`[T]`) and Box, Deref for String (`str`),
  Index and IndexMut at `usize` for Vec: `std::ops`, with associated
  types (`type Target = [T];`).
- Raw pointers, with explicit casts only: `*mut u8 as *mut T`,
  `&mut T as *mut T` and `*mut T as *const T`, plus `&*p` and `&mut *p`.
  There are no integer/pointer casts.
- `unsafe {}`, `unsafe fn`, `#[track_caller]`, and `panic!` with
  arguments, `unreachable!()`.
- `pub use` re-exports, `use self::Option::{None, Some}`.
- Range patterns, tuples, and `for` over ranges.
- Not used: closures, iterators, trait objects, `impl Trait`,
  `macro_rules`, associated consts, `?`, `?Sized`, `mod NAME;`,
  `extern` blocks, arithmetic operator traits.

## What rsc provides

**`std::intrinsics`** is compiler-provided, std-only, and can't be named
by user code. These names and signatures were agreed with E.
`host/intrinsics.rs` maps each one for rustc. **`std::fmt`** is rsc's
built-in fmt module (Display, Debug, Formatter, Result, Error). The trait
modules (`std::clone`, `std::cmp`, `std::ops`, `std::default` and
`std::convert`) are compiler-bound too, with the impls for std-lite's types here;
`host/lib.rs` maps each to core's.

| Intrinsic | Lowers to |
|---|---|
| `size_of<T>() -> usize`, `align_of<T>() -> usize` | `Rvalue::NullaryOp(SizeOf/AlignOf, T)` |
| `unsafe ptr_add<T>(p: *mut T, n: usize) -> *mut T` | `BinOp::Offset` (in elements) |
| `unsafe ptr_read<T>(p: *const T) -> T` | a load of a `T` (a move out, no drop of the source) |
| `unsafe ptr_write<T>(p: *mut T, v: T)` | a store (no drop of the old value) |
| `forget<T>(v: T)` | nothing: `v` is moved and never dropped |
| `unsafe slice_from_raw_parts<'a, T>(p: *const T, len: usize) -> &'a [T]`, `slice_from_raw_parts_mut` (`*mut T`, `&'a mut [T]`) | builds the fat pointer |
| `unsafe str_from_utf8_unchecked(b: &[u8]) -> &str` | the same fat pointer, retyped |
| `unsafe char_from_u32_unchecked(c: u32) -> char` | a retype (String::pop) |
| `unsafe rs_alloc(size, align) -> *mut u8`, `rs_realloc(p, old, align, new) -> *mut u8`, `rs_dealloc(p, size, align)` | the rsrt.h externs (rsc has no `extern` blocks) |
| `panic_str(msg: &str) -> !` | `rs_panic_str` |
| `panic_bounds(index, len) -> !` | `rs_panic_bounds` |
| `panic_unwrap_none() -> !` | `rs_panic_unwrap_none` |
| `panic_unwrap_err<E: Debug>(e: &E) -> !` | `rs_panic_unwrap_err(e, E's Debug fmt, loc)` |
| `panic_unwrap_err_ok<T: Debug>(t: &T) -> !` | `rs_panic_unwrap_err_ok` |
| `panic_expect_err<E: Debug>(msg: &str, e: &E) -> !` | `rs_panic_expect_err` (Result `expect` and `expect_err`) |

`rs_alloc(0, align)` returns the dangling pointer `align`, so `Vec::new`
needs no integer-to-pointer cast.

**`#[track_caller]`.** The panic intrinsics, `panic!`, and `[]` on slices
inside a `#[track_caller]` fn take the location of that fn's caller
(transitively, as in rustc; rsc passes a hidden location argument). The
fns marked are Option/Result
`unwrap`/`expect`, Vec `insert`/`remove`/`split_off`/`index`/`index_mut`,
String `truncate` and slice `swap`/`split_at`/`copy_from_slice`. Without
this, the panic tests report a location inside std-lite, not the user's
`LINE:COL`.

**Also needed from the compiler:**

- **Option and Result.** rsc binds its lang items to the declarations in
  `option.rs` and `result.rs`, so there is one source of truth. Keep the
  variant order None, Some and Ok, Err. Their `#[derive]`s are the
  compiler's (Clone since step 5).
- **Deref.** `*b` of a Box is built in, a place through `ptr` (rustc's
  too), so Box's Deref impl doesn't recurse. `*v`, autoderef, deref
  coercion and `v[i]` of a Vec or String call the impls here (`deref_mut`
  and `index_mut` where the place is used mutably); `v[a..b]` goes through
  Deref to the slice.
- **Formatting.** Display and Debug for `String` (as `str`), Debug for
  `Vec<T>` (as a list) and Display and Debug for `Box<T>` (as `T`) are
  compiler-known. `host/impls.rs` has the rustc equivalents.

## Testing on the host

The corpus is `../tests/run-pass/std_*.rs` (milestone M5), plus
`../std-tests/str_slice_methods.rs`, which runs as the oracle only.
`../std-tests/run.sh` builds `host/lib.rs` as the `no_std` + `alloc` crate
`stdlite` with the pinned rustc. It runs each program against real std (the oracle) and against std-lite, with a
wrapper that glob-imports `stdlite::prelude` over std's. It compares
stdout, status, and the panic location and message. It also checks that
no heap block leaks; the shim catches double frees and size mismatches.
`--bless` writes `NAME.stdout`/`NAME.outcome` in `rsc/tests/run-pass`'s
format, ready for the step-4 corpus. `../std-tests/host/ext_check.rs`
tests the extension traits against core, which method syntax can't do
under rustc. `../std-tests/measure.py` gives the size. Hello's analysis
heap peak: 363,725 bytes with std-lite at the Deref/Index impls (on plan
ef40308; 359,115 before them).
