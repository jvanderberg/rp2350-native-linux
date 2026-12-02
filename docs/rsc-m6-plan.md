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

### 3.4 `dyn Trait` (frozen 2026-11-29: docs/rsc-m6-dyn-draft.md)

**Frozen** as docs/rsc-m6-dyn-draft.md (S's draft with the coordinator's
and C's changes; budget S 4.5 KB, C 1.2 KB). The original brief:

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

### 3.5 Input, files, args, Rc and the cells (frozen)

Added 2026-11-29 at the user's request, so that programs can take input.
`std::process::exit` is already built into sema (`Def::Exit`), and nothing
changes there. Every shape below matches rustc's, so a program that uses
them compiles under both compilers.

**3.5.1 Runtime (C, runtime/io.c or a new runtime/sys.c).** These are new
C functions in librsrt.a. They follow one convention: a result of zero or
more means success, and `-errno` means failure. Each one retries on
EINTR. The board's libc and the oracle's target
(armv7-unknown-linux-musleabi) are both musl, so the strerror text matches.

| C symbol and signature | Meaning |
|---|---|
| `int32_t rs_read(int32_t fd, uint8_t *p, size_t n)` | bytes read; 0 at EOF |
| `int32_t rs_write_fd(int32_t fd, const uint8_t *p, size_t n)` | writes all n bytes; returns n |
| `int32_t rs_open(const uint8_t *path, size_t len, uint32_t mode)` | fd. mode 0 is read (`File::open`); 1 is write, create and truncate (`File::create`); 2 is write, create and append. Or (amended 2026-11-29, for `OpenOptions`) `0x100 \| bits`, one bit per OpenOptions field: read 1, write 2, append 4, truncate 8, create 16, create_new 32, mapped to open(2) flags as std's unix fs.rs does (`get_access_mode`, `get_creation_mode`). A combination std rejects (no access mode; truncate, create or create_new without write or append; truncate with append but not create_new) gives -EINVAL, as does any other mode; std raises its own InvalidInput error for these before calling, so this is a backstop. Files get permissions 0666 and O_CLOEXEC. path has no NUL and isn't NUL-terminated, at any length |
| `int32_t rs_close(int32_t fd)` | 0 |
| `int32_t rs_unlink(const uint8_t *path, size_t len)` | 0 |
| `const uint8_t *rs_stdin_fill(size_t *len)` | BufRead::fill_buf for stdin: the buffered bytes, refilling the buffer (at least 1 KiB) when it's empty. `*len` is 0 at EOF. On an error it returns NULL with `*len` set to the errno |
| `void rs_stdin_consume(size_t n)` | BufRead::consume |
| `int32_t rs_stdout_write(const uint8_t *p, size_t n)` | writes into print!'s line buffer, so the two interleave in order. Returns n. Never panics |
| `int32_t rs_stdout_try_flush(void)` | 0; never panics |
| `int32_t rs_stderr_write(const uint8_t *p, size_t n)` | n |
| `uint32_t rs_args_len(void)` | already exists |
| `const uint8_t *rs_arg(uint32_t i, size_t *len)` | argv[i]. This **replaces** the current `uint64_t rs_arg(uint32_t)`, which nothing in the compiler calls. C updates runtime/tests to match |
| `const uint8_t *rs_strerror(int32_t code, size_t *len)` | musl's strerror text |
| `intptr_t rs_getenv(const uint8_t *name, size_t len, const uint8_t **out)` | (amended 2026-11-29, for `env::var` and `var_os`) the value's length, with `*out` its bytes (environ's, not NUL-terminated for the caller); **-1 when unset**, which is not an error and so the one exception to the -errno convention. A name that is empty or holds `=` or a NUL is unset. In its own object, runtime/env.c, so only programs that read the environment link getenv |

Amended 2026-11-30 (G195, for L's G167, G170 and G186): eight more,
same convention (`setenv`/`unsetenv` in env.c, the rest in sys.c):

| C symbol and signature | Meaning |
|---|---|
| `int32_t rs_setenv(const uint8_t *k, size_t klen, const uint8_t *v, size_t vlen)` | `env::set_var`: 0; -EINVAL for a key that is empty or holds `=` or a NUL, or a value with a NUL (std panics on those before calling). rs_getenv sees the change |
| `int32_t rs_unsetenv(const uint8_t *k, size_t klen)` | `env::remove_var`: 0; -EINVAL as rs_setenv |
| `int32_t rs_mkdir(const uint8_t *path, size_t len, uint32_t mode)` | `fs::create_dir`: 0 (std's mode is 0777) |
| `int32_t rs_rmdir(const uint8_t *path, size_t len)` | `fs::remove_dir`: 0 |
| `int32_t rs_opendir(const uint8_t *path, size_t len)` | `fs::read_dir`: a directory fd (O_RDONLY, O_DIRECTORY, O_CLOEXEC) for rs_getdents, closed with rs_close |
| `int32_t rs_getdents(int32_t fd, uint8_t *buf, size_t cap)` | getdents64: the bytes of whole records (u64 d_ino, i64 d_off, u16 d_reclen, u8 d_type, the name NUL-terminated, padded to 8), 0 at the end, -EINVAL when one record doesn't fit. `.` and `..` are among them (std skips them) |
| `int32_t rs_readlink(const uint8_t *path, size_t len, uint8_t *out, size_t cap)` | readlink(2): the target's length, truncated to cap, not NUL-terminated (`Debug for File`: `/proc/self/fd/N`) |
| `int32_t rs_fcntl(int32_t fd, int32_t cmd, int32_t arg)` | fcntl(2) with an int argument: its result (`Debug for File`: F_GETFL, 3) |

armrun has getdents64 (a host DIR per fd) and `/proc/self/fd/N`
(F_GETPATH) for the native runner; runtime/tests/cases/cg_env_dir checks
all eight against rustc's std.

**3.5.2 Intrinsics (S, src/sema/stdsrc.rs and rt.rs).** These are added
to the end of `INTRINSICS`, in this order, so existing indexes don't move.
Each one becomes a new `RtFn` that calls the C symbol of the same name,
with `usize` as `size_t`:

```rust
pub unsafe fn rs_read(fd: i32, p: *mut u8, n: usize) -> i32 { loop {} }
pub unsafe fn rs_write_fd(fd: i32, p: *const u8, n: usize) -> i32 { loop {} }
pub unsafe fn rs_open(path: *const u8, len: usize, mode: u32) -> i32 { loop {} }
pub fn rs_close(fd: i32) -> i32 { loop {} }
pub unsafe fn rs_unlink(path: *const u8, len: usize) -> i32 { loop {} }
pub unsafe fn rs_stdin_fill(len: *mut usize) -> *const u8 { loop {} }
pub fn rs_stdin_consume(n: usize) { loop {} }
pub unsafe fn rs_stdout_write(p: *const u8, n: usize) -> i32 { loop {} }
pub fn rs_stdout_try_flush() -> i32 { loop {} }
pub unsafe fn rs_stderr_write(p: *const u8, n: usize) -> i32 { loop {} }
pub fn rs_args_len() -> usize { loop {} }
pub unsafe fn rs_arg(i: usize, len: *mut usize) -> *const u8 { loop {} }
pub unsafe fn rs_strerror(code: i32, len: *mut usize) -> *const u8 { loop {} }
pub unsafe fn rs_getenv(name: *const u8, len: usize, out: *mut *const u8) -> isize { loop {} }
```

L adds host versions of the same functions to std/host/intrinsics.rs,
built on libc, for std-tests.

Amended 2026-11-30 (G195): after `rs_getenv`, before `is_copy` (the
runtime calls stay one run from `Intr::Read`; std.rmeta is rebuilt with
rsc, so the indexes that move are no format change); their host versions
are in std/host/intrinsics.rs (C's):

```rust
pub unsafe fn rs_setenv(k: *const u8, klen: usize, v: *const u8, vlen: usize) -> i32 { loop {} }
pub unsafe fn rs_unsetenv(k: *const u8, klen: usize) -> i32 { loop {} }
pub unsafe fn rs_mkdir(path: *const u8, len: usize, mode: u32) -> i32 { loop {} }
pub unsafe fn rs_rmdir(path: *const u8, len: usize) -> i32 { loop {} }
pub unsafe fn rs_opendir(path: *const u8, len: usize) -> i32 { loop {} }
pub unsafe fn rs_getdents(fd: i32, buf: *mut u8, cap: usize) -> i32 { loop {} }
pub unsafe fn rs_readlink(path: *const u8, len: usize, buf: *mut u8, cap: usize) -> i32 { loop {} }
pub fn rs_fcntl(fd: i32, cmd: i32, arg: i32) -> i32 { loop {} }
```

Amended 2026-11-30 (G125, for G123): one compile-time intrinsic, not a
runtime call, appended after `rs_getenv`:
`pub fn is_copy<T>() -> bool { loop {} }`, true exactly when `T: Copy`.
It's `NullOp::IsCopy` in the IR (ir/mod.rs, S, one-time OK; print and
validate get an arm), answered like `SizeOf` (amended at S's measurement,
2026-11-30: +96 B, against +416 B for folding it in the build and mono):
the build always emits `NullaryOp(IsCopy, T)`, mono substitutes T as it
does for SizeOf, and codegen's `null_op` answers `tcx.is_copy(t)` (an
unsized T is false, not an error). std.rmeta and every generic body carry
it as body.rs tag `RV_ISCOPY = 25` (S, one-time OK), under G57's
FORMAT 17 (3.10). std uses
it so that vec::IntoIter and array::IntoIter are TrustedRandomAccessNoCoerce
exactly as core's (`T: Copy`). The host build answers it with a
`Copy`-bounded helper trait or core's equivalent.

**3.5.3 `write!`/`writeln!` into an `io::Write` (S, a hook).** Today
sema lowers `write!(w, ...)` only when w's type implements `fmt::Write`.
The new rule:
- If w's type implements `fmt::Write`, nothing changes.
- Otherwise, if it implements `std::io::Write` (found by path, like
  `vec::Vec`), sema lowers the call as follows, and its value has type
  `io::Result<()>`:

```rust
{ let mut a = std::io::FmtAdapter::new(&mut *w);   // or `w` when it is already `&mut W`
  let r: fmt::Result = /* today's write! lowering, into `a` as a fmt::Write sink */;
  a.finish(r) }
```

L writes `FmtAdapter` in std/io.rs, exactly as follows:
`pub struct FmtAdapter<'a, W> { .. }` (the `W: Write` bound sits on its
impls, not the struct), `pub fn new(inner: &'a mut W)
-> Self`, `pub fn finish(self, r: fmt::Result) -> Result<()>`, and `impl
fmt::Write for FmtAdapter<'a, W>`. Its write_str calls write_all and keeps
the first io::Error. finish returns that error. If the format failed with
no io error, finish panics, as rustc 1.97 does: "a formatting trait
implementation returned an error when the underlying stream did not". The two new lang
ids (`io::Write` and `io::FmtAdapter`) go at the end of `LANG_IDS`, and
S bumps rmeta `FORMAT` to the next number (a one-line edit to
src/meta/rmeta.rs, as with FORMAT 7). Explicit `.write_fmt(...)` calls
aren't supported: there's no `fmt::Arguments`.

**3.5.3a Type aliases (S, G21).** `type Name<P..> = Ty;` is expanded where
it's used, for std's `io::Result<T>` and for user aliases. No new type kind
is needed. io.rs joins STD_FILES once this is in.

**3.5.4 The std API (L).** New flat files: std/io.rs, fs.rs, env.rs,
cell.rs and rc.rs. L adds their STD_FILES lines, as in 3.2. None of these
items go in the prelude, matching rustc.
- **`io`:**
  - `Error`, with `kind()`, `raw_os_error()`, Display, Debug and
    `From<ErrorKind>`. Display and Debug print exactly what rustc prints,
    for example `Os { code: 2, kind: NotFound, message: "No such file or
    directory" }`.
  - `ErrorKind`: all 42 of rustc 1.97's variants, in rustc's order, with
    rustc's errno mapping. Derive what rustc derives.
  - `type Result<T> = result::Result<T, Error>`.
  - `Read`: `read`, `read_to_end`, `read_to_string`.
  - `BufRead`: `fill_buf`, `consume`, `read_until`, `read_line`,
    `lines`.
  - `Write`: `write`, `write_all`, `flush`.
  - `stdin()`: `Stdin` (`read_line`, `lines`, `lock`) and `StdinLock`
    (BufRead and Read).
  - `stdout()` and `stderr()`: `Stdout`, `StdoutLock` and `Stderr`, all
    implementing Write.
  - `BufReader<R: Read>`, with `new` and BufRead plus Read.
  - `BufWriter<W: Write>`, with `new` and Write. It flushes on drop.
  - `read_to_string(r)`.
  - `Lines<B>`: an `Iterator<Item = Result<String>>` that strips `\n` and
    `\r\n`.
  - read_line and read_to_string return InvalidData on input that isn't
    UTF-8 and leave the String as it was, as rustc does.
- **`fs`:**
  - `File` (`open`, `create`, Read, Write, Drop closes it), plus
    `read_to_string`, `read`, `write` and `remove_file`.
  - Path arguments take `P: AsPath`. `AsPath` is a std trait implemented
    for `&str`, `String` and `&String`. There's no `Path`/`PathBuf` in M6,
    because rsc has no custom DSTs. A user's own `P: AsRef<Path>` bound
    therefore fails with "not supported"; write it in KNOWN.md.
  - fs::write's contents take `C: AsRef<[u8]>` if std has that impl, and
    a similar std trait if it doesn't.
  - A path containing NUL gives rustc's InvalidInput error without calling
    the runtime.
- **`env`:** `args() -> Args`, which is an
  `Iterator<Item = String>` and an `ExactSizeIterator`. An argument that
  isn't UTF-8 panics, as rustc does.
- **`cell`:**
  - `UnsafeCell`: `new`, `get`, `get_mut`, `into_inner`.
  - `Cell`: `new`, `get` (T: Copy), `set`, `replace`, `take`,
    `into_inner`, `get_mut`.
  - `RefCell`: `new`, `borrow`, `borrow_mut`, `try_borrow`,
    `try_borrow_mut`, `replace`, `take`, `into_inner`, `get_mut`.
  - `Ref` and `RefMut`, with Deref (plus DerefMut for RefMut) and Drop.
  - `BorrowError` and `BorrowMutError`.
  - Debug, Clone, PartialEq and Default where rustc has them. The panic
    messages are blessed from the oracle.
- **`rc`:**
  - `Rc<T>` for sized T only, until 3.4: `new`, Clone, Deref, Drop,
    `strong_count`, `weak_count`, `ptr_eq`, `get_mut`, `try_unwrap`,
    `make_mut` (T: Clone) and `downgrade`. Debug, Display, the comparison
    traits, Hash and Default all delegate to T.
  - `Weak<T>`: `new`, `upgrade`, Clone, Drop.
  - The layout is `{strong, weak, value}`, as in rustc's RcBox.

**3.5.5 UnsafeCell needs no hook unless C or B finds one.** C confirms
that no codegen optimization assumes that memory behind a `&T` stays the
same across a call or a raw-pointer write. B confirms that borrowck
doesn't either. Either one reports any such assumption to the coordinator
instead of changing it.

**3.5.6 Tests (the coordinator's harness).** Three run-pass changes:
- A test may have `NAME.stdin`, which is fed to both the oracle and rsc.
- A `//@ run-args: a b c` line passes arguments.
- Each program runs in its own fresh, empty working directory, with argv[0]
  set to NAME for both compilers. File tests create their own files.

Test name prefixes:
- `std_io_`, `std_fs_`, `std_env_`, `std_cell_`, `std_rc_` (L);
- `cg_io_` (C, for the runtime);
- S's tests for the write! hook use `io_`.

**3.5.7 Threads: the runtime (C, runtime/thread.c; added 2026-12-01, G244).**
For L's std::thread and std::sync (G245-G247; design: A's G236,
`~/.cache/rsc-share/threads-design`). Each is an intrinsic of the same
name after `rs_fcntl` in `Intr` (the runtime calls stay one run from
`Intr::Read`), with a host version in std/host/intrinsics.rs (C's: std's
threads, one condvar for every futex):

| C symbol and signature | Meaning |
|---|---|
| `int32_t rs_thread_spawn(rs_thread_fn f, uint8_t *arg, size_t stack, const uint8_t *name, size_t nlen, uint32_t *h)` | `f(arg)` on a new thread (`rs_thread_fn` is `void (*)(uint8_t *)`, rsc's `fn(*mut u8)`); `stack` 0 is 64 KiB, at least 16 KiB, allocated by the runtime (never musl's mmap and guard); `name` for its panics (`nlen` 0: `<unnamed>`); `*h` its handle; 0 or the errno |
| `int32_t rs_thread_join(uint32_t h)` | `JoinHandle::join`: waits and frees the thread; 0 or the errno |
| `void rs_thread_drop(uint32_t h)` | a dropped JoinHandle: never detached (a detached thread unmapping its own stack could let the ATRANS block shrink below its sp); the next spawn reaps it with pthread_tryjoin_np |
| `uint32_t rs_futex_wait(const uint32_t *a, uint32_t expect, uint64_t timeout_ns)` | FUTEX_WAIT_PRIVATE while `*a == expect`, at most `timeout_ns` (`u64::MAX`: no limit): 0 (woken, or spuriously), else Linux's EAGAIN (11) or ETIMEDOUT (110) |
| `void rs_futex_wake(const uint32_t *a, uint32_t n)` | FUTEX_WAKE_PRIVATE: up to `n` waiters |
| `uint32_t rs_atomic_cas(uint32_t *p, uint32_t old, uint32_t new)` | the previous value (`== old`: it stored `new`) |
| `uint32_t rs_atomic_rmw(uint32_t *p, uint32_t op, uint32_t v)` | the previous value, `*p = op(prev, v)`; op 0 xchg, 1 add, 2 sub, 3 and, 4 or, 5 xor, 6 nand, 7 max (signed), 8 min (signed), 9 umax, 10 umin (rsrt.h's `RS_RMW_*`) |
| `uint32_t rs_atomic_load(const uint32_t *p)`, `void rs_atomic_store(uint32_t *p, uint32_t v)` | |
| `rs_atomic_cas8`, `rs_atomic_rmw8`, `rs_atomic_load8`, `rs_atomic_store8` | the same on one byte (`*mut u8`; AtomicBool, AtomicU8, AtomicI8: 7 and 8 compare as i8); values pass as u32 |
| `void rs_sleep(uint64_t secs, uint32_t nanos)` | `thread::sleep` (EINTR resumed) |
| `void rs_yield(void)` | `thread::yield_now` |

Every atomic is SeqCst whatever the Ordering (one core: right for each).
They use only `__atomic_load`, `__atomic_store` and
`__atomic_compare_exchange`: tcc calls libtcc1's ARMv7-M helpers for
those (it has no `__atomic_fetch_*` or exchange ones), gcc inlines
LDREX/STREX. thread.o is linked only into programs that use these.

Not intrinsics: rsc brackets each `print!`, `println!`, `eprint!` and
`eprintln!` with `rs_out_lock()`/`rs_out_unlock()` (RtFns, io.c) once its
arguments are evaluated, as rustc's stdout lock: one lock for both
streams, reentrant, a no-op until the first spawn; io::Stdout's writes take
it too, and exit's flush skips it rather than wait for a thread that is
mid-print. stdin's buffer locks once threads exist. A panic's header names
its thread (`main`, `<unnamed>` or the Builder's name) and gettid; a panic
in a spawned thread ends the process with 101 (no unwinding: `join()`
never returns `Err`, and no lock is poisoned).

Tests: runtime/tests/cases/cg_atomics (one thread: every op, the futex
results, sleep, yield) against rustc's std.

### 3.6 Methods on the primitive types (G4, L)

Added 2026-11-29. Integer, char and float methods (`x.abs()`, `n.pow(2)`,
`a.checked_add(b)`, `c.is_digit(10)`) go in std the way `str`'s already
do: as prelude extension traits (see `StrExt` in std/str.rs), not as
inherent impls. That needs no compiler hook. Where several types share a
method, one generic helper does the work, to keep std.rmeta small.
- **Integers, all ten types:**
  - abs (signed), pow, signum, is_positive and is_negative, abs_diff;
  - checked_, wrapping_, saturating_ and overflowing_ forms of add, sub
    and mul, plus checked_div and checked_rem;
  - rem_euclid and div_euclid;
  - count_ones, leading_zeros, trailing_zeros, is_power_of_two;
  - min, max and clamp, if Ord doesn't already provide them.
- **char:** is_digit, to_digit, is_alphabetic, is_numeric,
  is_alphanumeric, is_whitespace, is_uppercase and is_lowercase, the
  is_ascii_* family, to_ascii_uppercase and to_ascii_lowercase, len_utf8.
- **f32 and f64:** whatever can be written exactly in Rust: abs, min, max,
  floor, ceil, round, trunc, signum, powi, is_nan. sqrt, powf and the
  transcendental functions need libm in the runtime, so they're a later
  item.
- **The rule:** each method's results, including overflow and NaN
  behaviour, match rustc's, checked by a host comparison.
- **For S, if needed:** associated-fn paths such as `i32::abs(x)` and
  `char::from_digit(d, 10)` need path resolution through a trait on a
  primitive. If rsc rejects them, that's a gap for S, not a reason to
  change std's shape.

### 3.7 Filling in the common API (L)

Added 2026-11-29, after B's and Z's hunts found gaps that real programs
hit. It comes after io/fs/env, in this order:
1. **str:** chars, char_indices, bytes, lines, split_whitespace; split,
   splitn, rsplit and split_once with Pattern (char, &str, &String and &&str;
   closures after G25); strip_prefix and strip_suffix, trim_matches,
   replace. String gets the same methods, plus retain and from_utf8.
   PartialEq works across String, &str, str and &String, as in rustc.
2. **Option and Result:** the rest of the common combinators (map_or,
   filter, zip, is_some_and, get_or_insert_with, iter; is_ok, is_err, ok,
   err, and_then, or_else, unwrap_err and the rest).
3. **Iterator:** inspect, plus any of zip, chain, step_by, skip, nth, last,
   unzip, and sum, product, min and max over references, that are missing.
4. **RangeInclusive** in iter.rs, with rustc's `exhausted` semantics. `a..=b`
   as a value needs an S hook shaped like 3.2.3's (`RangeInclusive::new`).

L reports the std.rmeta size for each item.

### 3.8 Calling C: `extern "C"` declarations (S, C)

Added 2026-11-29, so that on-device programs can reach the OS (terminal
raw mode, poll, clocks) through a small C helper, as the stackfall port
needs. It stays valid Rust, so the same source builds with rustc and libc.
- **The syntax:** `extern "C" { fn name(a: T, ..) -> R; }` blocks, and
  `unsafe extern "C" { .. }` (2024). Every parameter and the result are
  scalars: integers, bool, char, f32, f64, raw pointers (`*const T`,
  `*mut T`) or `()`. Other types are "unsupported" (no `#[repr(C)]`
  structs in M6). No variadics, no statics, and no `#[link]` (ignored).
- **Sema (S):** each one becomes a FnDef with `FnSrc::Extern`. Its symbol is
  the name, unmangled, and `#[link_name = ".."]` overrides it. A call needs
  `unsafe`, or it's E0133.
- **Codegen (C):** a call to the symbol with the same AAPCS lowering that
  runtime calls use (i64 in r0:r1, and so on), and an undefined symbol in
  the object. The fn takes no part in mono or .rmeta.
- **The driver (C):** `rsc prog.rs helper.c other.o -o prog` passes the extra
  `.c` and `.o` inputs to the board's cc at link time, and rsc-host passes
  them to the cross cc the same way.
- **Tests:** run-pass `ffi_*` calls libc's own functions (`abs`, `strlen`
  over a `*const u8`, `getpid` as a value only), so the oracle needs no
  helper. The driver test links a `.c`.

### 3.9 Minimal const generics (G3: S; B and C audit) (frozen 2026-11-29, after B's and C's audits)

Added so that std can write `impl<T, const N: usize> Tr for [T; N]`:
`Vec/VecDeque/HashMap/BTreeMap::from([..])`, `Hash` for arrays,
`Vec<T> == [T; N]` (G76) and `[[T; N]].concat()`.
- **In scope:** `const N: usize` parameters on impls, with N used as an
  array length in types (`[T; N]`), and (amended 2026-11-30, G153) as a
  `usize` value in a body and a repeat count (`[x; N]`). The value is built
  as `size_of::<[u8; LENP + i]>()`, which mono's substitution sizes; a
  Repeat's marker count is substituted by mono as the array type's length.
  Everything else with N is "unsupported": an associated const's value
  (`const LEN: usize = N`, consts are evaluated before mono), const
  expressions in types (`[T; N + 1]`), const-generic fns and structs,
  explicit `::<3>` arguments and defaults. std's impls use `a.len()` or
  iteration, never N.
- **The encoding (ty.rs, S, one-time OK):** no new TyKind and no FORMAT
  bump. A const param takes a generic slot like a type param. `[T; N]` in a
  generic signature is `Array(T, LENP + i)`, with LENP a reserved high u32
  marker and i the param's slot. A concrete N is bound as a carrier in
  that slot: the matched array type `[_; n]` itself (amended at S's G3,
  2026-11-30; the draft had `Array(!, n)`), and `subst` of `Array(x, LENP + i)` reads
  args[i]'s length. `match_ty`/`impl_at` bind const params by matching,
  before any infer vars are made (an array length is never an infer var).
- **The invariant (everyone):** a marker length never reaches layout or
  codegen; mono substitutes it first. std.rmeta carries markers as they are
  in generic signatures and bodies (a length is a LEB u32, so they
  round-trip), so user crates can mono them. The assert is in `Tcx::subst`'s
  Array arm (S): `args[i]` must be a carrier `Array(_, n)` with `n < LENP` or, in a
  generic caller passing its own N on, a marker; or a Param or a typeck
  variable still being inferred (then the marker is kept).
  C adds `debug_assert!(n < LENP)` in layout's Array arm as a backstop. Inside a
  generic body, the IR build must not fold a marker length (`len_of`,
  bounds checks, `for` over an array, index folding); it uses
  `Rvalue::Len`, which codegen sizes after mono. Symbols differ per N
  through the carrier.
- **Audit results (B, C):**
  - Sema rejects, as "unsupported", any by-value array pattern or slice
    pattern on a `[T; N]` with a marker length (`let [a, ..] = arr`): drop
    elaboration would unroll a partial move over N elements, and validate
    checks ConstIndex lengths. rustc rejects slice patterns there too
    (E0730). std's impls iterate instead.
  - B adds a backstop at elab.rs's partly-moved-array arm (`n >= LENP`
    gives the existing "elaboration incomplete" error; ~30 B).
  - ir/validate.rs's `substs_to` (debug builds only, 0 B): an Array length
    matches a marker when `args[k - LENP]` is a carrier with that length
    (S, with G3). Its Subslice and Repeat checks need nothing.
  - Nothing else in borrowck, codegen or rmeta reads a pre-mono length.
    Instances are keyed by `(f, args)`, so `[T; 3]` and `[T; 4]` get their
    own symbols. A carrier is never laid out (only its length is read).
- **Known limits:** two-way inference through a const param is E0282 (a
  false reject, rare in std-style impls). Overlap between `impl for [T; N]`
  and `impl for [u8; 4]` isn't checked (a missed error).
- **Budget:** S 2.3 KB (estimate 2.0–2.8 KB), check-in over 2.8 KB.

### 3.10 Niche layout (G57: C; S's two lang lines) (frozen 2026-11-29)

Added because rsc laid out every enum with a tag, so `size_of::<Option<&T>>()`
and friends printed rustc-different values (a silent wrong output).
- **Lang items (ty.rs, beside `boxed`):** `vec: Option<AdtId>` and
  `rc: Option<AdtId>`, std's `Vec<T>` and `Rc<T>`, whose field 0 (a raw
  pointer) is never null. std-lite keeps that invariant: rs_alloc and
  rs_realloc never return null (a zero-sized block is `align`; OOM aborts),
  and nothing writes a null into those fields. Sema sets them when it
  collects std (collect.rs's lang loop: `vec` sets both `vec` and the
  existing item, and a new `(b"rc", b"Rc")` arm); a library's come from its
  .rmeta lang section. None without std (then no niche for them).
- **Where a niche comes from:** the invalid values of one scalar: 0 for a
  reference, a fn pointer, the data word of `&[T]`/`&str`/`&dyn`, and field
  0 of Box, Vec and Rc; 2..=255 for bool; 0x110000.. for char; tag values
  n.. of a tagged enum with discriminants 0..n−1; and what's left of the
  niche of an enum that is itself niche-laid-out. A struct, tuple, closure
  environment or non-empty array carries its fields' largest niche.
- **When an enum uses one:** implicit discriminants (0..n−1), exactly one
  variant with non-ZST fields (the dataful one), and the other variants'
  indices first..=last fit in that variant's largest niche. Then the enum is
  the dataful variant's layout, with no tag. Variant v is stored as
  `start + (v − first)` at the niche's offset and size; reading back,
  `rel = x − start` (mod 2^bits) gives `first + rel` if `rel ≤ last − first`,
  else the dataful variant. Otherwise the enum keeps a tag, as before.
- **Checks:** rustc's 32-bit sizes: Option<&T>, Option<Box<T>> and
  Option<fn()> 4; Option<bool> 1; Option<char> 4; Option<Option<bool>> 1;
  Option<Ordering> 1; Option<Vec<T>> and Option<String> 12;
  `enum { A(Box<i32>), B }` 4. Run-pass `cg_niche_*`, against the oracle.
- **std.rmeta:** the lang section gains the two slots. S's G14 (std
  consts) landed first, at FORMAT 16, so G57 takes **FORMAT 17** (FORMAT only
  increases; 15 is skipped). The same bump carries G125's `NullOp::IsCopy`
  tag (`RV_ISCOPY = 25`, added by S with G125) in meta/body.rs (3.5.2).
- **Budget:** C ~1.2 KB (0.9–1.5 KB). C has a one-time OK for the
  collect.rs lines (~4), so G57 lands in one commit.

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
| S: 3.5 intrinsics, the write!-into-io::Write hook, type aliases (G21) | about 2.5 KB | 3 KB |
| C: 3.5 runtime | 0 B (librsrt.a is on the SD card) | — |
| S: 3.8 extern "C" | about 600 B | 1 KB |
| C: 3.8 extern calls and the driver's extra inputs | about 300 B | 600 B |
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
  - 3.5 (I/O, args, Rc, the cells). L does cell and rc first, since they
    need no hooks, then the closure adapters, then io, fs and env once S's
    3.5.2 and C's 3.5.1 merge. S does 3.5.2 right after G1 and G2, and
    3.5.3 after `for`. C does 3.5.1 after perf fix 2.
- **Phase 3:** `dyn Trait` (S, C, then B for its few borrowck items).

The coordinator merges and gates in batches, then runs board smoke tests.
