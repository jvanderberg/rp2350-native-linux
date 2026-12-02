# Working on rsc

How the compiler is laid out, the interfaces between its parts, the
conventions it follows, and where it differs from rustc on purpose. For an
overview, see [README.md](README.md). The design and its decisions are in
[docs/rust-compiler-plan.md](../docs/rust-compiler-plan.md).

```sh
cd rsc
cargo test                                     # host: library unit tests
cargo build --lib --target thumbv7m-none-eabi  # the library builds for the board too
```

The differential suites, fuzzer and memory check are described in
[harness/README.md](harness/README.md).

## Source layout

| Path | What it is |
|---|---|
| `src/syntax/` | Lexer, parser, arena AST, the interner |
| `src/sema/` | Name resolution, type checking, trait solving, monomorphization |
| `src/ty.rs` | Types and the crate's tables (`Tcx`), shared by every pass |
| `src/ir/` | The CFG IR (`mod.rs`), its builder, printer and validator |
| `src/borrowck/` | Moves, initialization, NLL loans, drop elaboration |
| `src/codegen/` | Layout, lowering to Thumb-2, register allocation, the ELF writer |
| `src/meta/` | The `.rmeta` format for std-lite |
| `src/driver.rs` | Command-line options, the pass pipeline, linking |
| `src/sys.rs`, `src/bin/` | Host and board system interfaces; `rsc-host` and the board `rsc` |
| `std/`, `std-tests/` | std-lite (subset Rust source) and its tests under rustc |
| `runtime/` | `librsrt.a`, the C runtime; its header is the codegen ABI |
| `tests/`, `harness/` | Test corpora and the differential harness |

## Install layout (on the board)

`rsc` finds its runtime and linker like this (`src/driver.rs`):

| What | Where |
|---|---|
| Runtime and std | `std.rmeta`, `libstd.a` and `librsrt.a`, all from one directory: `RSC_LIB/` if `RSC_LIB` is set. Otherwise, for `PREFIX/bin/rsc`, `PREFIX/lib/rsc/` (`/usr/bin/rsc` → `/usr/lib/rsc/`); for `rsc` anywhere else, `lib/` beside it (`/mnt/sd/extras/rsc/lib/`). Without its own path, `/mnt/sd/extras/rsc/lib/`. |
| std | `LIB/std.rmeta`, read at every compile. It's an error if it is missing or from another rsc build. `rsc-host -Z build-std -o LIB` makes it and `libstd.a`; `-Z std=source` uses the std embedded in `rsc-host` instead ([docs/rsc-m5-rmeta.md](../docs/rsc-m5-rmeta.md)). |
| Linker | `/usr/bin/cc` (tcc), or `RSC_CC`: `cc -o OUT OBJ LIB/libstd.a LIB/librsrt.a [-g]` |
| Scratch (the object before linking) | `RSC_TMP`; then `/mnt/sd/.rsc-tmp` (created) when `/mnt/sd` is mounted; then the output's directory. Never `/tmp` (a 512 KiB RAM tmpfs). |
| Big links | `TCC_LINK_SCRATCH` is set to the scratch directory when the object is over 256 KiB |

`harness/pack-board.sh` packs `rsc/` for `/mnt/sd/extras/` with
`lib/librsrt.a`, and `lib/std.rmeta` and `lib/libstd.a` from the same
tree's `rsc-host`. The harness (`run.sh`, `bench.sh`, the fuzzer) builds std
into each run's `std/`.

## Interfaces

- **Bodies stream.** sema hands each finished `Body` to a `BodySink`. The
  driver's sink prints it (`--emit=ir`), borrow-checks it, passes it to
  `codegen::lower::Session::add_body` and drops it. Codegen declares, as
  bodies arrive, any fns and data added to `Tcx` since the last body. This
  keeps memory flat: a whole program's IR is never held at once.
- **Generics.** sema type-checks and builds each generic body once, and
  borrowck checks it once (with opaque `Param`s; `FnDef.copy_params` says
  which are `Copy`). sema then makes instances: concrete FnDefs with
  `instance_of`, substituted copies of the generic body, which skip
  borrowck. Design: [docs/rsc-m5-sema.md](../docs/rsc-m5-sema.md).
- **Drops.** Drop elaboration is an IR rewrite (`borrowck::elaborate`, run
  after `check_body`, before a body is stored or lowered). Drop glue is IR
  that sema synthesizes, and codegen lowers a `Drop` as a call to the
  type's glue.
- **The runtime ABI is `runtime/rsrt.h`.** The entry point is
  `int rs_user_main(void)`; the runtime defines `main`.
- **`FnKind`.** `Foreign` is a Rust-ABI fn defined in another object (a
  library's non-generic fn): called like `Local` (8-byte results in
  r0/r1), declared as an undefined global, with no body here. `Extern` is
  for C and runtime fns only (AAPCS: such results go through a hidden r0
  pointer). Generic library fns stay `Local` (`generics > 0`) with their IR
  blob, instantiated by the user crate.
- **String and `Vec<u8>` layout** is `{ptr, cap, len}`. std-lite must use
  it, because `rs_string_sink` relies on it.
- **Constants** (string literals, panic `loc` records, vtables) each get
  their own local symbol; `Asm::mov_addr` addends are limited to i16.
- **Calls to functions defined later** in the same object stay relocations.
- **`rs_arg` returns raw bytes.** std-lite's `env::args()` checks UTF-8 and
  panics on invalid input, as std does.
- **Panic output** matches rustc's `thread 'main' (TID) panicked at
  F:L:C:`. The harness compares only `F:L:C`.
- **The interner** lives in `syntax::intern`, and every pass uses it from
  there.
- **Items inside a function body** (fn, struct, enum, const, `impl`) are
  collected when type checking enters their block, so collection never
  looks inside bodies. Their scope is the body, and an `impl` there is
  visible from that point on. An impl in a body for a type declared outside
  it (`impl Display for Outer`) isn't seen by code checked earlier, where
  rustc's impls are global. That is rare, and it can be a false reject
  (E0277, E0599).
- **Slice patterns** use `Proj::ConstIndex` (MIR's ConstantIndex);
  `rest @ ..` uses `Proj::Subslice` (MIR's Subslice).
- **Not implemented:** Ryu-style float formatting, `{:p}`,
  `RUST_BACKTRACE`.

## Conventions

- **`no_std` + `alloc` in the library.** `std` only in `src/bin/host.rs`
  and tests. No dependencies from crates.io.
- **Write in the subset's dialect where it costs nothing**: no
  `macro_rules`, no structs with lifetime parameters (use `u32` indexes
  into arenas), no trait objects with lifetimes, derives limited to Debug,
  Clone, Copy, PartialEq (and Eq, Hash, PartialOrd, Ord where needed).
- **Small text.** The board binary has a 768 KiB text budget: no
  `core::fmt` in hot paths, few generic instantiations.
- **Tests run on the host**: `cargo test` and the differential harness
  ([harness/README.md](harness/README.md)). `harness/board-smoke.sh` is a
  short smoke test on real hardware.

## Known differences from rustc (accepted)

Places where rsc's observable behaviour differs from rustc's on purpose,
because matching it would cost more board text than it's worth. Each has a
fuzz gate or a test note pointing here.

- **Panic location column with wide characters.** rsc counts a location's
  column in chars; rustc counts display width, so an East Asian Wide
  character earlier on the same line moves rustc's column by 2 and rsc's by
  1. Matching it needs a Unicode width table (1 KB or more of text).
- **`Range<u64>`/`Range<i64>` `.len()` is accepted** by std-lite, because
  rsc doesn't fall back to `i32` for `(0..3).len()`. rustc rejects it on
  32-bit targets.
- **`array.into_iter()` and `for x in array` go through a
  `vec::IntoIter`**, one heap allocation. The output and drop order are
  rustc's; only the type's name and the allocation differ.
- **HashMap and HashSet iterate in a different order** (FNV-1a and open
  addressing, not SipHash). rustc's order is randomized anyway.
- **A fn returning `impl Trait` shows callers its body's type.** rsc checks
  the bound on the hidden type, then lets callers see the concrete type. A
  caller can use that type's inherent methods and other traits, or assign
  it to a variable of the concrete type; rustc rejects those. Two such fns
  with the same hidden type also unify. A `Copy` bound on it
  (`-> impl Copy`) isn't checked. These are missed errors only. The
  returned value borrows from the lifetimes rustc's edition rule captures:
  every input lifetime under 2024, and under 2021 only those its bounds
  name (`+ 'a`, `Item = &'a T`, `'_` or `&` for the elided one). A 2021
  body whose hidden type uses another lifetime is accepted (rustc: E0700).
- **`dyn Trait`** has these limits. Each says "unsupported", or is a missed
  error only:
  - trait upcasting (`&dyn Sub` to `&dyn Super`);
  - a by-value `self` call on a dyn, `Box<dyn FnOnce>` included;
  - a fn item or fn pointer as a `dyn Fn`;
  - an `impl Tr for dyn Other`.

  A missing `= Self` default parameter reports E0107, where rustc says
  E0393. Missed errors, for board text: E0038 for a `trait T: Sized`, and
  E0224 for a `dyn` with no trait (`dyn 'a`). A dyn prints as `dyn Tr`,
  without its arguments.
- **`fmt::Formatter`'s fields are reachable** (`f.spec`, `f.out`): rsc's
  Formatter is a compiler-built struct whose fields std's accessors read.
  rustc says E0616 (private field). A missed error only.
