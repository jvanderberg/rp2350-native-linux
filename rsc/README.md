# rsc

A compiler for a subset of Rust that runs on the board and builds ATRANS
programs. The design is [docs/rust-compiler-plan.md](../docs/rust-compiler-plan.md);
read its "Decisions" list and the sections named below before changing
anything here.

```sh
cd rsc
cargo test                                   # host: library unit tests
cargo build --lib --target thumbv7m-none-eabi  # the library builds for the board too
```

## Workstreams and ownership

The work runs as parallel threads, each on its own branch, coordinated
from the plan's branch (`t3/rust-subset-compiler-plan`). Each workstream
owns the paths listed for it and changes nothing else without asking the
coordinator. Shared files (`src/lib.rs`, `src/diag.rs`, `Cargo.toml`)
change only by agreement: a workstream that needs a change there says so
in its report, keeping the change as small as it can (adding its own
`pub mod` line to `src/lib.rs` is fine).

| Workstream | Owns | Plan sections | Phase 1 goal |
|---|---|---|---|
| **A. Front end** | `src/syntax/` | 3.1 | Lexer and parser for the Tier 1 grammar into an arena AST, with spans and parse errors |
| **B. Backend** | `src/codegen/` | 3.3, 3.4, appendix spike 1 | Thumb-2 encoder, label and branch relaxation buffer, ELF `.o` writer; an object it writes links with the board's `cc` and runs |
| **C. Runtime** | `runtime/` | 7 | `librsrt.a` in C: panic, stdout, integer and `&str` formatting, allocation; its header is the codegen ABI |
| **D. Infra and tests** | `src/sys.rs`, `src/bin/`, the board binary, `tests/`, `harness/` | 6.2, 8 | Board and host `sys`, the board build of `rsc`, the differential harness (rustc oracle, qemu) and the Tier 1 corpus |
| Coordinator | `src/lib.rs`, `src/diag.rs`, `Cargo.toml`, this file, the plan | | Merges, interfaces, later phases |

Phase 1 (A–D) is merged. Phase 2 meets at the contract the coordinator
owns: `src/ty.rs` (types and the crate's tables, `Tcx`) and `src/ir/mod.rs`
(the CFG IR). Each workstream asks before changing either.

| Workstream | Owns | Plan sections | Phase 2 goal |
|---|---|---|---|
| **E. Semantic analysis** | `src/sema/`, `src/ir/` apart from `mod.rs` (the IR builder, printer and validator), `--emit=ir` in the driver | 3.1, 3.2 | AST → resolved, type-checked → IR for M1, then M2 |
| **F. IR to object** | `src/codegen/` (now including lowering and layout), `-c`/`-o` in the driver | 3.3, 3.4 | IR → Thumb-2 → `.o` → `cc` link; the M1 demo, then M2 |
| **G. Move and borrow checking** | `src/borrowck/` | 5 | Dataflow framework, liveness, initialization and move errors on the IR, then NLL loans (M3) |

M5 adds two workstreams and re-tasks two:

| Workstream | Owns | Goal |
|---|---|---|
| **E** | as above | M5 steps 1-5 (generics, traits, Drop, std-lite, derives) |
| **F** | as above, plus `src/meta/` | Drop lowering; the `.rmeta`/IR blob format and the SD store (step 6) |
| **G** | as above, plus `harness/import-rustc-tests.py` | M5 borrowck; rustc's borrowck/nll UI tests imported into the corpus |
| **H. std-lite** | `std/`, `std-tests/` | Box, Vec, String, Option/Result methods as subset Rust source, tested under rustc first |
| **I. Fuzzer** | `harness/fuzz/`, `harness/fuzz.sh` | Random valid programs, rsc against rustc, minimized reproducers routed to owners |

The M1 demo is `rsc hello.rs -o hello` running on the board.

## Install layout (on the board)

`rsc` finds its runtime and linker like this (workstream F, `src/driver.rs`):

| What | Where |
|---|---|
| Runtime and std | `std.rmeta`, `libstd.a` and `librsrt.a`, all from one directory: `RSC_LIB/` if `RSC_LIB` is set. Otherwise, for `PREFIX/bin/rsc`, `PREFIX/lib/rsc/librsrt.a` (`/usr/bin/rsc` → `/usr/lib/rsc/`); for `rsc` anywhere else, `lib/librsrt.a` beside it (`/mnt/sd/extras/rsc/lib/`). Without its own path, `/mnt/sd/extras/rsc/lib/`. |
| std | `LIB/std.rmeta`, read at every compile (an error if it is missing or from another rsc build: `rsc-host -Z build-std -o LIB` makes it and `libstd.a`; `-Z std=source` uses the std embedded in rsc, for one step: docs/rsc-m5-rmeta.md) |
| Linker | `/usr/bin/cc` (tcc), or `RSC_CC`: `cc -o OUT OBJ LIB/libstd.a LIB/librsrt.a [-g]` |
| Scratch (the object before linking) | `RSC_TMP`; then `/mnt/sd/.rsc-tmp` (created) when `/mnt/sd` is mounted; then the output's directory. Never `/tmp` (a 512 KiB RAM tmpfs). |
| Big links | `TCC_LINK_SCRATCH` is set to the scratch directory when the object is over 256 KiB |

`harness/pack-board.sh` packs `rsc/` for `/mnt/sd/extras/` with `lib/librsrt.a`, and
`lib/std.rmeta` and `lib/libstd.a` from the same tree's rsc-host. The harness
(`run.sh`, `bench.sh`, the fuzzer) builds std into each run's `std/`.

## Interface decisions from phase 1

- **Constants** (string literals, panic `loc` records, vtables) each get
  their own local symbol; `Asm::mov_addr` addends are limited to i16.
- **Calls to functions defined later** in the same object stay relocations.
- **The runtime ABI is `runtime/rsrt.h`.** The entry point is
  `int rs_user_main(void)`; the runtime defines `main`.
- **String and `Vec<u8>` layout** is `{ptr, cap, len}`, which std-lite
  must use, because `rs_string_sink` relies on it.
- **`rs_arg` returns raw bytes.** std-lite's `env::args()` checks UTF-8
  and panics on invalid input, as std does.
- **Panic output:** rustc 1.97 prints
  `thread 'main' (TID) panicked at F:L:C:`. The runtime matches it, and
  the harness compares only `F:L:C`.
- **The interner** stays in `syntax::intern`, and every pass uses it from
  there.
- **Items inside a function body** (fn, struct, enum, const, and `impl`
  since G98) are collected when type checking enters their block, so
  pass 1 never has to look inside bodies. Their scope is the body. An
  `impl` there is visible from that point on. An impl in a body for a type
  declared outside it (`impl Display for Outer`) isn't seen by code
  checked earlier, where rustc's impls are global. That is rare, and it
  may be a false reject (E0277, E0599).
- **No `TyKind::Name` fast path** in the AST. 31.6 B/line for the crate
  index is close enough to the plan's 30.
- **Bodies stream (phase 2).** sema hands each finished `Body` to a
  `BodySink`. The driver's sink prints it (`--emit=ir`), borrow-checks it,
  passes it to `codegen::lower::Session::add_body` and drops it. Codegen
  declares, as bodies arrive, any fns and data added to `Tcx` since the
  last body. Measured before streaming: 14.9 MiB of IR for an 11k-line
  program.
- **Slice patterns** use `Proj::ConstIndex` (MIR's ConstantIndex);
  `rest @ ..` uses `Proj::Subslice` (MIR's Subslice).
- **M5 (design: docs/rsc-m5-sema.md on rsc/sema).** Sema type-checks and
  builds each generic body once, borrowck checks it once (with opaque
  `Param`s; `FnDef.copy_params` says which are `Copy`), and sema makes
  instances: concrete FnDefs with `instance_of`, substituted copies of the
  generic body, which skip borrowck. Drop elaboration is an IR rewrite
  (`borrowck::elaborate`, run after `check_body`, before a body is stored
  or lowered); drop glue is IR that sema synthesizes, and codegen lowers a
  `Drop` as a call to the type's glue. std-lite is Rust source, embedded
  at first, then `.rmeta` on SD (moved earlier if embedded headers cost
  hello more than 300 ms on the board). Measured 2026-11-28 (E's eed390d):
  std-lite embedded adds about 180 ms to hello's analysis on the board
  (209 ms against 29), 244 KiB heap peak and 42 KiB text, so embedding
  stays and `.rmeta` keeps its place.
- **`FnKind::Foreign`** is a Rust-ABI fn defined in another object: an
  imported library's non-generic fn. It is called exactly like `Local`
  (8-byte results in r0/r1), declared as an undefined global, with no
  body here. `Extern` is for C/runtime fns only (AAPCS: such results go
  through a hidden r0 pointer). Generic library fns stay `Local`
  (`generics > 0`) with their IR blob, instantiated by the user crate.
- **Later, not now:** Ryu-style float formatting (about 10× faster, about
  3–4 KB more text), `{:p}`, `RUST_BACKTRACE`.

## Conventions

- **`no_std` + `alloc` in the library.** `std` only in `src/bin/host.rs`
  and tests. No dependencies from crates.io.
- **Write in the subset's dialect where it costs nothing** (plan 6.2): no
  `macro_rules`, no structs with lifetime parameters (use `u32` indexes
  into arenas), no trait objects with lifetimes, derives limited to Debug,
  Clone, Copy, PartialEq (and Eq, Hash, PartialOrd, Ord where needed).
- **Small text.** The board binary has a 768 KiB text budget: no
  `core::fmt` in hot paths, few generic instantiations.
- **Tests run on the host**: `cargo test`, plus qemu-arm in the
  `rp2350-native-tcc` image through `tcc/run-host.sh` (see
  `spikes/rsc-backend/run.sh` for how to get the board's tcc under qemu).
- **The board:** workstreams don't run anything on it. The coordinator
  runs light smoke tests there after merges (`harness/board-smoke.sh`:
  copied to `/mnt/sd/rsc-smoke` over ssh, a few seconds, no stress
  tests), so what we build is known to work on the hardware and not only
  under qemu. Nobody reflashes, reboots or attaches a debugger.
- **Git:** commit on your own branch. Don't push or open PRs; the
  coordinator merges. Commit messages end with the attribution line the
  session gives you.
- **Report back through T3** when you finish or are blocked on a question
  only the coordinator can answer. Send the report to the coordinator
  thread (`t3_thread_send`, threadId
  `mcp:6000273a-405e-45b1-9ba0-f950ae26f7c5`, mode `queue`) with: branch,
  head SHA, what works, the tests you ran with their results, any change
  you need in a shared file, and open questions.

## Known differences from rustc (accepted)

Places where rsc's observable behaviour differs from rustc's on purpose,
because matching it would cost more board text than it's worth. Each has a
fuzz gate or a test note pointing here.
- **Panic location column with wide characters.** rsc counts a
  location's column in chars; rustc counts display width, so an East Asian
  Wide character earlier on the same line moves rustc's column by 2 and
  rsc's by 1. Matching it needs a Unicode width table (1 KB or more of
  text). Fuzz: found/rsc-wrong-outcome-wide-char-column (M6).
- **Range<u64>/Range<i64> `.len()` is accepted** (std-lite, G30's
  workaround, until sema's integer fallback lands). rustc rejects it on
  32-bit targets.
- **`array.into_iter()` and `for x in array` (once G3a lands) go through a
  `vec::IntoIter`**, one heap allocation. The output and drop order are
  rustc's; only the type's name and the allocation differ.
- **HashMap and HashSet iterate in a different order** (FNV-1a and open
  addressing, not SipHash). rustc's order is randomized anyway.
- **No niche layout for Option yet** (G57, until it lands). `Option<Box<T>>`,
  `Option<&T>`, `Option<Vec<T>>`, `Option<String>`, `Option<bool>` and
  `Option<char>` carry a separate tag, so `size_of` reports 8/8/16/16/2/8 on
  the board where rustc reports 4/4/12/12/1/4. Only `size_of` shows it in
  output; it also costs heap per link in Box-linked lists and trees.
  Coverage: tests/coverage (size_of probe).
- **A fn returning `impl Trait` (G35) shows callers its body's type.**
  rsc checks the bound on the hidden type, then lets callers see the
  concrete type. A caller can use that type's inherent methods and other
  traits, or assign it to a variable of the concrete type; rustc rejects
  those. Two such fns with the same hidden type also unify. A `Copy`
  bound on it (`-> impl Copy`) isn't checked. These are missed errors
  only. The returned value borrows from the lifetimes rustc's edition
  rule captures: every input lifetime under 2024, and under 2021 only
  those its bounds name (`+ 'a`, `Item = &'a T`, `'_` or `&` for the
  elided one). A 2021 body whose hidden type uses another lifetime is
  accepted (rustc: E0700).
- **`dyn Trait` (contract 3.4)** has these limits. Each says
  "unsupported", or is a missed error only:
  - trait upcasting (`&dyn Sub` to `&dyn Super`);
  - a by-value `self` call on a dyn, `Box<dyn FnOnce>` included;
  - a fn item or fn pointer as a `dyn Fn`;
  - an `impl Tr for dyn Other`.

  A missing `= Self` default parameter reports E0107, where rustc says
  E0393. Missed errors, for board text: E0038 for a `trait T: Sized`,
  and E0224 for a `dyn` with no trait (`dyn 'a`). A dyn prints as
  `dyn Tr`, without its arguments.
- **`fmt::Formatter`'s fields are reachable** (`f.spec`, `f.out`): rsc's
  Formatter is a compiler-built struct whose fields std's accessors read
  (G81). rustc says E0616 (private field). A missed error only.
