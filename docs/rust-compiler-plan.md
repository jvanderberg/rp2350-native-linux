# A Rust-subset compiler on the board: plan

Status: a plan with feasibility spikes. No compiler exists yet. The working
name is `rsc`.

`rsc` runs on the board, compiles a subset of Rust (the tiers below) and
produces ATRANS v3 programs, as `cc` does for C. Host `rustc` stays the
authority: it decides what valid Rust means, and it builds anything the
subset can't (the `claude-remote/` route: `no_std`, `thumbv7m-none-eabi`,
`link-arm.x`).

Facts checked against the repository or by a spike carry a source. Anything
marked **(unverified)** is an estimate or recalled, not measured. The spikes
are in [`spikes/rsc-backend/`](../spikes/rsc-backend/README.md), a scratch
directory that builds nothing.

### Decisions (2026-11-28)

- `rsc` is written in `no_std` Rust (section 6.2).
- It ships in the SD extras until the language settles (section 6.1).
- Overflow checks are on by default (section 3.4). `-O` changes nothing:
  the register allocator always runs, and `-C overflow-checks=off` is the
  only switch that changes behaviour. `rsc` accepts `-O` and ignores it.
- Edition 2021 is the default. The 2024 subset turns out to be cheap, so
  `--edition 2024` comes with milestone 5 (section 3.5).
- The goal is the same operating outcome as a rustc build, not identical
  output in every detail (sections 7 and 8).
- tcc stays the linker. No linker of our own is planned (option 2 in
  section 1).
- Self-hosting stays an optional late milestone.
- Structs and enums with lifetime parameters (`struct Parser<'a>`,
  `impl<'a> Parser<'a>`) move from M6 to M3 (2026-11-28), treated as
  covariant (section 5.5); the type contract is `AdtRegions` in
  `rsc/src/ty.rs`.
- Moves out of a `Box` (`let v = *b`, `match *node`, field moves through a
  Box) come in M5, as step 5b after step 5's traits and before M6
  (2026-11-28): `*b` becomes a real place, with move paths, drop
  elaboration for a partly moved Box, and a free-only glue. Until then rsc
  reports them as not supported.
- Board text budget (2026-11-28, at 570 KiB of 768 after PartialOrd/Ord):
  the rest of M5 (associated types, Deref/Index, Default, From/Into, Box
  moves) gets about 25 KiB; M6 gets the remaining ~170 KiB. Reserves: v0 off
  the board build (~21 KiB; taken 2026-11-29, -24436 B: the board compiles
  through the LIR only, `-Z regalloc=off` is host only) and a second text
  audit at the end of M5.
  Of that 25 KiB, M4's gap 2 (range facts: codegen leaves out the bounds
  and overflow checks that can't fail) took 3.5 KiB (2026-11-28), against
  a 1 KiB target. It cuts 10-17% of the instructions on the matrix, life
  and sort benchmarks and makes compiled programs 2-31% smaller. Its isel
  glue and inlined `Facts::new` (0.6 KiB) are the first stop of the end-of-M5
  audit. Gap 5 (constant hoisting) has a hard 1 KiB.

## 1. Recommendation: the backend

**Generate Thumb-2 machine code directly from the CFG IR. Write it as an ELF
relocatable object, and use the board's `cc` (tcc) only to link it against
the crt files, `libc.a`, `libgcc.a` and a small runtime archive.** This is
option 3 below, without an assembler: tcc has none for Thumb-2, so `rsc`
emits encoded instructions, not assembly text.

There is one intermediate form, the CFG IR, which borrow checking, drops,
`match` and `?` need anyway. The backend works on a per-function machine
form (virtual registers, Thumb-2 operations), but that is scratch data for
one function at a time. It is never stored or exchanged, much as tcc's
value stack is not an IR.

### What the C step would buy, measured

The C route offers a code generator, a linker, libc integration and
readable output. Measured against this repository:

- **The code generator is the weakest available.** The armv7m tcc backend
  (`tcc/patches/0009-*`, `arm-thumb-gen.c`) allocates only r0–r3 and r12.
  Every value lives in a frame slot, and nearly every instruction uses a
  32-bit encoding. On C shaped like an IR-to-C backend's output (`gen_c.py`: one
  label per block, checked arithmetic, bounds checks, enum switches),
  tcc's `.text` is **229,464 bytes against 129,856 for gcc -O0 and 38,592
  for gcc -Os** (spike 4). A naive code generator of our own is about as
  good as tcc's, and it can be improved. tcc's can't, short of rewriting
  it.
- **Size is speed here.** User code is fetched from PSRAM through the 16 KiB
  XIP cache, and misses are about half the run time of a tight loop
  ([performance.md](performance.md)). CoreMark scores 850 with gcc -O2 and
  163 with tcc on the board.
- **Overflow checks are costly through C.** Rust's checked arithmetic is on
  every `+`, `-` and `*`. tcc has no `__builtin_*_overflow` (`tcctok.h`), so
  the C has to spell the check out. The spike's checked add compiles to 3
  instructions plus 9 for the check plus an inline 12-byte panic call. Emitted
  directly, it is `adds` and `bvs` to a cold block: 4 bytes on the hot path.
- **The linker and libc come with option 3 too.** The board's tcc linked a
  hand-written object (Thumb code with `R_ARM_THM_CALL`,
  `R_ARM_THM_MOVW_ABS_NC`/`MOVT_ABS` and `R_ARM_ABS32` relocations) together
  with a tcc-compiled C file and musl. The program ran and printed, called
  in both directions, and made a `blx` through a function pointer stored in
  `.data` (spike 1). The ABS32 relocation kept the Thumb bit: `fnp` was
  0x11c028fd. That covers what vtables and closures need. The link took
  112 KiB of heap.
- **Readable output is the one real loss.** We replace it with `--emit=ir`
  and an annotated listing (section 6.3). No debugger runs on the board
  anyway: there is no `ptrace` ([atrans.md](atrans.md)).

The C route also costs:

- **A second full parse of a larger file.** The spike's C was 349 KB for 200
  functions, and gcc turns it into 39–130 KB of machine code.
  tcc parses it at about 100,000 lines/s under qemu. That is about 1–2 s per
  11,000 lines on the board **(unverified**: qemu runs 10–17× faster than
  the board, spike 5).
- **C semantics on top of Rust's.** We would have to handle integer
  promotion (`u8 + u8` is `int`), UB on signed overflow and wide shifts, and
  `char` signedness (unsigned in this tcc). Layout would be C's, unless every
  type were emitted as byte arrays.
- **Bugs in a young code generator.** `arm-thumb-gen.c` is 1,405 lines and
  was written in November 2026. Its bugs would become `rsc`'s, and they
  would be found through two translation layers.

### The options compared

| | 1. IR → C → `cc` | 2. Own code and own linker | **3. Own code, `.o`, `cc` links** | 4. Drive tccgen as a library | 5. Port QBE |
|---|---|---|---|---|---|
| New code for the backend | C emitter, about 2.5k lines | about 5k + linker about 2.5k | **about 5.5k** (incl. `.o` writer, 0.5k) | glue about 3k, inside tcc's globals | port about 4k + assembler about 2k |
| Code quality | tcc: 1.8× gcc -O0, 6× gcc -Os (spike 4) | ours | **ours: aim between gcc -O0 and -O1 (unverified)** | tcc's | QBE's (good) |
| Board compile time | front end + C emit + tcc parse | front end + codegen | **front end + codegen + link** | front end + tcc codegen | front end + QBE + assembler |
| Peak memory | two processes, run in turn. tcc measured 468 KiB–1.24 MiB per unit | one process | **one process. Link 112 KiB (small) to 1.9 MiB (1 MB exe)** | tcc's and ours in one 4 MiB window | QBE plus ours |
| Float ABI | tcc does soft-float | we call `__aeabi_*` and must supply them | **we call `__aeabi_*` from `libgcc.a`** | tcc does it | QBE has no soft-float |
| libc and syscalls | through tcc's link | must link `libc.a` (archives, TLS, crt) or go freestanding | **through tcc's link (verified)** | through tcc | through tcc's link |
| Debugging | readable C, `#line` | our listings | **our listings and IR dumps** | none | QBE IL text |
| Overflow checks | about 12 instructions each | 2 | **2** | tcc's ops; no overflow flag | 2–4 |
| Enums, drops, closures, `dyn`, panics | as C unions, calls and tables; layout bound to C | ours | **ours: offsets, calls, rodata tables** | must map to tcc `CType`/`Sym` | ours, in QBE IL |
| Verdict | no | no: tcc stays the linker | **yes** | no | no |

Notes on each:

1. **IR → C → board `cc`.** This is the fastest route to a first demo, by
   about the 3k lines that separate a C emitter from a backend. It is then
   stuck with tcc's code. All the language features work in it. The costs
   are the checks, the layouts and the extra parse.
2. **Our own executable writer and linker.** Writing the v3 `ET_EXEC` is
   easy. The rules are in [atrans.md](atrans.md) ("Loader rules"), and
   `check-atrans.py` checks them. The linking is not easy: archive
   indexes, gcc's relocation types in `libc.a`/`libgcc.a` (`THM_JUMP19`,
   `THM_PC11`, ...), musl's static TLS (`.tdata`, `__aeabi_read_tp`), init
   arrays and the crt objects. That is what `tccelf.c` (4,304 lines) and
   `arm-link.c` already do. A freestanding runtime with raw syscalls, as
   `claude-remote/src/sys.rs` has, would avoid libc, but we would still
   need soft-float helpers and C helpers from somewhere. Not planned:
   tcc stays the linker.
3. **Our `.o`, with tcc as the linker.** This is recommended. The spike
   proved the risky part, which was whether the patched linker accepts an
   object it didn't write. Two gaps came out of it. tcc has **no
   `--gc-sections`** (no such option in `tccelf.c` or `libtcc.c`), so `rsc`
   must emit only reachable code. Its demand-driven monomorphization does
   that anyway. And the executable has **no symbol table** unless it is
   linked with `-g`. A plain `cc hi.c` output has none either, so
   `check-atrans.py` reports "stripped" for both. Linked with `-g`, the
   spike program passes `check-atrans.py`, our code included.
4. **tccgen as a library.** libtcc's public API takes only C text. The code
   generator underneath (`vtop`, `gen_op`, `gfunc_call`, `CType`, `Sym`,
   `nocode_wanted`) is global state driven by tcc's own parser. Linking it
   into `rsc` would save the C parse and nothing else. It gives tcc's code
   quality, one 4 MiB window for both programs, and LGPL-2.1 code linked
   statically into an MIT program.
5. **QBE and the like.** QBE targets amd64, arm64 and rv64 only
   **(unverified, recalled as of QBE 1.2)**. Its IL takes 64-bit `l` values
   and pointers as given, it has no soft-float lowering, and it emits
   assembly text, which the board can't assemble. Porting it means a 32-bit
   type split, soft-float and an assembler. Cranelift has no 32-bit Arm
   backend **(unverified)**, and LLVM is far too large for a 4 MiB window.
   Copy-and-patch (stencils compiled on
   the host by gcc) is clever, but its stencils are a second toolchain to
   maintain. We borrow designs instead: linear-scan allocation (Poletto and
   Sarkar), and QBE's habit of keeping each pass small.

## 2. Facts the plan rests on

| Fact | Source |
|---|---|
| ATRANS programs: ELF32 `ET_EXEC`, Thumb-2 ARMv7-M, **soft-float EABI**, static, no `PT_INTERP` | [atrans.md](atrans.md), `atrans/check-atrans.py` |
| No VFP instructions allowed. The kernel has no `CONFIG_VFP`, so it saves no FP state | `check-atrans.py`; `out/linux.config` (local build) |
| Data window 0x11000000–0x113fffff (4 MiB), with the stack (128 KiB by default) at its bottom | [atrans.md](atrans.md) |
| Text window 0x11c00000–0x11ffffff (4 MiB). v3 text is **read into one contiguous PSRAM block** at the first exec and shared | [atrans.md](atrans.md), "Shared text" |
| The xip romfs runs FDPIC files in place. It does not help ATRANS text | [memory.md](memory.md), `xiprom.list` |
| Root squashfs at most 0x980000 bytes. A local build's is 6,815,744, about 3.0 MiB of headroom | README flash map; `out/rootfs.squashfs` (Nov 25) |
| ATRANS pool 5 MiB by default, and compacting | [memory.md](memory.md) |
| `/tmp` is a 512 KiB RAM tmpfs: never use it for scratch | [memory.md](memory.md), "Bounded tmpfs" |
| SD (FAT): file read 2.81 MB/s, write 2.14 MB/s | [performance.md](performance.md) |
| tcc armv7m: allocates r0–r3 and r12 only; **no Thumb-2 assembler** (`.S` and `asm()` rejected) | `tcc/patches/0009-*`; spike 2 |
| tcc: no `__builtin_*_overflow`, no `--gc-sections` | tinycc `tcctok.h`, `tccelf.c` |
| tcc links foreign objects with `THM_CALL`, `MOVW`/`MOVT`, `ABS32` (and gcc's `THM_JUMP19/11/8` from `0008-*`) | spike 1; `tcc/patches/0008-*` |
| tcc built by tcc: 380,500 bytes. Built by gcc -Os: 206,841 | `out/tcc-selfhost.log`; `/work/tcc-native-board/tcc` |
| `tcc -c hello.c` takes about 356 kB of heap | `tcc/patches/0013-*` commit message |
| `libgcc.a` in the sysroot has `__aeabi_fadd`/`fmul`/`fdiv`/`f2iz`/`i2f`/`dadd`/`ldivmod`/`uldivmod` | `nm` of `usr/lib/atrans/lib/libgcc.a` |
| A `no_std` Rust ATRANS program of about 1,150 lines has 34 KiB of text (`opt-level = "z"`, LTO) | `claude-remote/`, `atrans/README.md` sizes |
| rustc's `tests/ui/borrowck`: 474 `.rs` (385 with a `.stderr`). `tests/ui/nll`: 224 `.rs` | GitHub API, rust-lang/rust HEAD, 2026-11-28 |
| qemu-arm on the build Mac runs CoreMark 10–17× faster than the board | spike 5, against [performance.md](performance.md) |

## 3. Architecture

```
.rs files ── lex, parse ──▶ item tree: signatures, struct/enum/trait/impl
                            headers, use paths; each fn body kept only
                            as (file, byte span)              [RAM: crate index]

per fn body:  re-parse span ▶ AST ▶ resolve ▶ typeck ▶ CFG IR ▶ borrowck
              ▶ drop elaboration ▶ IR blob                      [SD: IR store]

from main:    instance (fn, type args) ▶ load blob ▶ substitute, lay out
              ▶ LIR ▶ register allocation ▶ Thumb-2 + relocs   [SD: .text stream]
              new instances found in calls and vtables join the worklist

finish:       .o writer ▶ out.o ▶ cc -o out out.o /usr/lib/rsc/librsrt.a
              (tcc adds crt1.o crti.o crtbeginT.o, libc.a, libgcc.a, crtend.o crtn.o)
```

### 3.1 Front end

- **Lexer and parser.** Hand-written recursive descent with Pratt
  expressions. The recursion has a depth limit (64 on the board, 256 on
  the host) so the board's 64 KiB stack can't overflow. The AST lives in
  a per-function arena, with `u32` indexes and no pointers.
- **Items first, bodies later.** Pass 1 parses every module but keeps only
  item headers. A body is kept as its byte span and parsed again when it is
  checked. Re-parsing costs microseconds per line and needs no serialized
  AST format.
- **Name resolution.** Modules (`mod`, `use`, `pub`, `self`/`super`/`crate`
  paths) resolve over the item tree. Tier 1 has one file and an implicit
  prelude. Tier 2 adds `mod foo;` files.
- **Type checking.** Hindley-Milner-style unification inside a function,
  with integer and float literal variables (falling back to `i32`/`f64`).
  Method resolution does autoderef and autoref. The coercions are deref,
  unsize (`[T; N]` → `[T]`, `T` → `dyn Trait`), reborrow and never-to-any.
  Trait resolution (Tier 2) is impl selection by unification, with no
  specialization, no negative impls and no higher-ranked bounds. Generic
  bodies are checked once, with parameters as opaque types bounded by
  their traits, as rustc does.
- **Built-in macros.** `println!`, `print!`, `eprintln!`, `format!`,
  `write!`, `panic!`, `assert!`, `assert_eq!`, `vec!`, `unreachable!`,
  `todo!` and `matches!` are parsed by the compiler itself. A format string
  is split at compile time into pieces and argument specs. There is no
  `macro_rules`.

### 3.2 The CFG IR

The IR is MIR-shaped, because that is what NLL borrow checking is defined
on:

```rust
struct Body { locals: Vec<LocalDecl>, blocks: Vec<Block>, arg_count: u32, span_table: Spans }
struct Block { stmts: Vec<Stmt>, term: Terminator }
enum Stmt { Assign(Place, Rvalue), StorageLive(Local), StorageDead(Local),
            SetDiscriminant(Place, u32), FakeRead(Place) }
enum Terminator { Goto(Bb), SwitchInt(Operand, Vec<(u128, Bb)>, Bb), Return,
                  Call { func: Operand, args: Vec<Operand>, dest: Place, next: Bb },
                  Assert { cond: Operand, expected: bool, msg: AssertKind, next: Bb },
                  Drop { place: Place, next: Bb }, Unreachable }
struct Place { local: Local, proj: Vec<Proj> }      // Field(n), Deref, Index(Local), Downcast(v)
enum Operand { Copy(Place), Move(Place), Const(Const) }
enum Rvalue { Use(Operand), Ref(Region, BorrowKind, Place), BinOp(Op, Operand, Operand),
              CheckedBinOp(Op, Operand, Operand), UnOp(Op, Operand), Cast(CastKind, Operand, Ty),
              Aggregate(AggKind, Vec<Operand>), Discriminant(Place), Len(Place) }
```

- `match` becomes a decision tree of `SwitchInt` on discriminants and
  values, after a usefulness (exhaustiveness) check.
- `?` becomes a `Discriminant` switch, a `From::from` call (just the
  identity in Tier 1) and a `Return`.
- Bounds and overflow checks become `Assert`s.
- `panic!` becomes a `Call` to a function that never returns.
- Drops are explicit `Drop` terminators after drop elaboration (section
  5.4).
- `BorrowKind` records two-phase borrows (autoref `&mut` on a method
  receiver).
- An IR validator runs after each pass in debug builds.

### 3.3 Back end

All of it runs on one monomorphized instance at a time:

1. **Layout.** Each type has a size, an alignment and field offsets. An
   enum is a tag plus a union of payloads. The tag is the smallest of
   `u8`/`u16`/`u32` that fits. The niche layout for `Option<&T>` and
   `Option<Box<T>>` comes in milestone 5. Rust doesn't specify layout, and
   tests don't print `size_of`.
2. **Lowering to LIR.** Scalars of at most 4 bytes whose address is never
   taken become one virtual register; 8-byte scalars become two.
   Aggregates and address-taken locals get frame slots. Copying an
   aggregate becomes `ldm`/`stm` pairs, or `memcpy` above 64 bytes.
3. **Instruction selection.** Patterns per IR statement fold immediates
   when they fit a Thumb-2 modified immediate (`t2_imm` in
   `arm-thumb-gen.c` is the reference). Comparisons go into branches. A
   dense `SwitchInt` becomes `tbb`/`tbh`.
4. **Register allocation.** Milestone 1 allocates nothing: every virtual
   register gets a frame slot, which is tcc's strategy. Milestone 4 adds
   linear scan over r4–r11, plus r0–r3 and r12 for values that don't
   live across a call, with spill slots and call-crossing intervals
   forced to callee-saved registers.
5. **Encoding.** The 16-bit form is used whenever the registers are low
   and the flags allow it. Branches start short and grow until stable.
   Constants and symbol addresses use `movw`/`movt` with `MOVW_ABS_NC` and
   `MOVT_ABS` relocations, as tcc does. There are no literal pools.
6. **Object writer.** It writes `.text` (streamed to a scratch file),
   `.rodata`, `.data`, `.bss`, `.rel.*`, `.symtab` with `$t`/`$d` mapping
   symbols, Thumb function symbols with bit 0 set, and `.ARM.attributes`
   (v7-M, Thumb-2, no FP). It uses only relocation types the patched
   `arm-link.c` handles: `THM_CALL`, `THM_JUMP24`, `THM_JUMP19`,
   `THM_MOVW_ABS_NC`, `THM_MOVT_ABS` and `ABS32`.

### 3.4 Language features in the backend

| Feature | Lowering |
|---|---|
| Calls | AAPCS, soft-float: arguments in r0–r3, then the stack. `&[T]` and `&str` take two registers. `extern "C"` functions and the runtime follow AAPCS exactly: a composite over 4 bytes is returned through a hidden pointer in r0, and a 64-bit scalar in r0:r1. Rust-to-Rust calls also return two-word values (fat pointers, `(u32, bool)`) in r0:r1. |
| Integer overflow | `adds`/`subs` + `bvs` (signed) or `bcs`/`bcc` (unsigned). `mul`: `smull` + `cmp hi, lo, asr #31`, or `umull` and a test of hi. `u8`/`u16` compute in 32 bits and check the range. Division checks zero, and `MIN / -1` for signed. Shifts check the amount in range. On by default; `-C overflow-checks=off` makes them wrap. |
| Bounds checks | `cmp idx, len` + `bhs` to a cold block that calls `rs_panic_bounds(idx, len, &LOC)` |
| `i64`/`u64` | Register pairs: `adds`/`adcs` and `umull`/`mla` inline. Division calls `__aeabi_ldivmod`/`__aeabi_uldivmod`. `i128` is out of scope. |
| `f32`/`f64` | Calls into `libgcc.a` (`__aeabi_fadd`, ..., `__aeabi_dcmplt`). Rust's `as` from float to int saturates and maps NaN to 0. Runtime wrappers do that, rather than relying on the edge cases of `__aeabi_f2iz` **(unverified)**. |
| Panics | Abort semantics: there is no unwinding, no `.ARM.exidx` and no landing pads. The cold blocks sit at the end of the function. |
| `Drop` | Drop glue per type, generated by `rsc`: fields in declaration order after the user `Drop::drop`. Drop flags are byte locals (section 5.4). |
| Enums and `match` | Tag loads and compares, or `tbb`/`tbh`. Payloads are offsets. |
| Closures | A unique type per closure: an environment struct plus a body function that takes `&env`, `&mut env` or `env`. A call through `Fn*` is a direct call after monomorphization. |
| `dyn Trait` | A vtable in `.rodata`: `{drop, size, align, methods...}` as `ABS32` words, with the Thumb bit kept (spike 1). Calls go through `ldr` + `blx`. A `&dyn` is two registers. |
| Statics and consts | Constant evaluation of integer, bool, char, `&str`, array and struct constant expressions in the compiler |

### 3.5 Editions

`rsc` takes `--edition 2021`, the default, and `--edition 2024`. Inside
the subset, 2024 differs from 2021 in only a few places **(from the Rust
2024 edition guide, not re-checked here)**:

| 2024 change | Effect in the subset | Cost in `rsc` |
|---|---|---|
| Temporaries in a block's tail expression drop before the block's locals | Changes drop order, and which borrows of temporaries are accepted. Matters only once types have drop glue (M5) | A scope rule in IR lowering, behind the edition flag |
| Temporaries in an `if let` scrutinee drop before the `else` block | As above | As above |
| `gen` is a reserved keyword | Lexing | One line |
| Some `mut`, `ref` and `&` patterns under a by-reference default binding mode are errors | 2024 rejects more | None: `rsc` accepts the 2021 form, which is the permissive side |
| The never type falls back to `!` instead of `()` | Rare in the subset | A switch in inference |
| RPIT lifetime capture, `unsafe extern`, unsafe attributes, `static mut` references, macro fragments, the async prelude, cargo | Outside the subset | None |

So both editions compile the same way until drop glue arrives, and the two
temporary-scope rules come with milestone 5. Tests run rustc in the same
edition as `rsc`.

## 4. Memory and SD model

Each ATRANS process gets at most 4 MiB, from a 5 MiB pool shared with
every other ATRANS process. `rsc` is built so that only one function's
working state is in RAM at a time. Everything else is either small or on
disk.

### 4.1 Passes and what they keep

| Pass | In RAM | On disk |
|---|---|---|
| 1. Collect | Interner, item tree, signatures, impl table, body spans: the crate index | — |
| 2. Check (per body) | Index, plus one body's AST, types, IR and borrowck sets. The arena is reset after each body | IR blob appended to the IR store |
| 3. Codegen (per instance) | Index, instance table, one instance's IR, LIR and code | `.text` stream, appended |
| 4. Object | Symbols, relocations, rodata, data | `out.o` |
| 5. Link | (`rsc` waits, or has exited) | tcc reads `out.o`, `libc.a`, ... |

- **The IR store** is one append-only file with an in-memory index
  (item → offset, length). Blobs use LEB128 varints, with types as indexes
  into the crate's type table. Generic bodies are stored once and
  substituted at each instantiation. Borrow checking and drop elaboration
  run on the generic IR, so they are never repeated per instance.
- **Scratch location:** `RSC_TMP` if set. Otherwise
  `/mnt/sd/.rsc-tmp` if `/mnt/sd` is mounted. Otherwise RAM, which is fine
  for small programs. Never `/tmp`. At the measured SD rates, 1 MiB of
  blobs costs about 0.5 s to write and read back.
- **Linking big programs:** when `out.o` is over 256 KiB, `rsc` sets
  `TCC_LINK_SCRATCH` to the scratch directory for the `cc` it runs
  (`tcc/patches/0019-*`). Without it, linking a 1 MB executable took
  1.9 MiB of tcc heap (spike 3).
- **Running the linker:** `posix_spawn` (musl uses
  `clone(CLONE_VM|CLONE_VFORK)`, which ATRANS supports), so `rsc`'s block
  isn't copied. `rsc` releases its arenas before the spawn.

### 4.2 Crate metadata (libraries)

A library crate compiles to `NAME.rmeta` plus `libNAME.a`. The `.rmeta`
file holds:

- a header and a string table
- a type table
- items with signatures and visibility
- trait impls (for coherence and method lookup)
- the IR blobs of generic and `#[inline]` functions
- the exported symbol names, mangled with v0-like rules **(our own scheme)**

It is read lazily with `pread` through a small cache, so a large library
needn't fit in memory. The standard library (section 7) is the first
crate built this way. It is built once on the host by the same `rsc`
(running natively) and shipped in `/usr/lib/rsc/`.

### 4.3 Budgets

| Item | Budget |
|---|---|
| Stack | 64 KiB (link-arm.x; at most 44 KiB used on any test program). No deep recursion apart from the bounded parser (but see G179: else-if and binary-operator chains) |
| Static data + bss | under 32 KiB |
| Crate index, 10k-line program | 200–400 KiB **(estimate: about 30 bytes per source line)** |
| One function in flight | at most 256 KiB for a 1,000-line function **(estimate)** |
| Object writer state | about 12 bytes per relocation + symbols: 50–150 KiB |
| **Peak data block, programs up to 10k lines** | **target ≤ 1 MiB; hard cap 2 MiB** (stop with a message rather than swap the board to a halt) |
| tcc link, small program | 112 KiB (spike 1) |
| Board time, hello world | **target < 2 s** end to end, link included |
| Board time, 1k / 10k lines | **targets < 5 s / < 60 s** |

**Measured on the board (2026-11-28, phase 1 parser, `rsc --parse-only
-Z time-passes`):**

| Lines | Parse time | Peak |
|---|---|---|
| 278 | 127 ms | 840 KiB |
| 1,059 | 369 ms | 1,096 KiB |
| 2,118 | 593 ms | 1,608 KiB |

That is about 4,700 lines/s at the margin plus about 70 ms of fixed cost,
with the full AST of every body in memory. "Peak" is the ATRANS block and
the shared text (572 KiB before parsing). The fixed cost is probably new
heap being zeroed as the block grows ([performance.md](performance.md):
about 20 ms per 256 KiB). The two-pass, per-body design keeps the AST of
only one body in memory.

**Full compiles on the board (2026-11-28, M1/M2 pipeline at 3ca7fbc, no
borrowck yet, `-Z time-passes`):**

| Program | Analysis | Codegen | Link (tcc) | Total | Peak |
|---|---|---|---|---|---|
| `hello.rs` (M1 demo) | 24 ms | 9 ms | 662 ms | 0.87 s | 812 KiB |
| `big_tokenizer.rs` | 191 ms | 119 ms | 463 ms | | 1,324 KiB |
| `big_sort.rs` | 209 ms | 119 ms | 519 ms | | |

The link is most of a small compile: tcc reading libc.a, libgcc.a and
librsrt.a. Nine sampled corpus programs passed on the board, built and run,
in 10 s.

**`stress_1k.rs` on the board** (1,047 lines, 43 functions; sema at
6d21ced, `-Z time-passes`): analysis 874 ms, borrowck 412 ms, codegen
711 ms, link 0.6–1.0 s; peak 2.7 MiB before body streaming reaches
codegen. That is about 3 s for 1k lines, inside the 5 s target. The board
runs this code about 400–500× slower than the Mac host, on every phase
alike, so host times predict little:

| Experiment | Analysis | Borrowck | Codegen | Text |
|---|---|---|---|---|
| `opt-level = "z"` (kept) | 874 ms | 412 ms | 711 ms | 344 KiB |
| `opt-level = "s"` | 760–819 ms | 316 ms | 620 ms | 418 KiB |
| "z", heap caching freed mappings | 841 ms | 400 ms | | |

"s" is 10–25% faster on the board (1.9× on the host) for 21% more text;
"z" stays, since memory is the scarcer resource.

Later on stress_1k (2026-11-28, plan branch 71a28f0): codegen through the
LIR register allocator, the default now, takes 805 ms for 16.9 KB of text.
The deleted scan allocator took 710 ms for 22.7 KB, although the LIR runs
29% fewer instructions on the host. A cache simulation with a 16 KiB, 2-way
cache shows why: the LIR's per-body path (select, allocate, emit, about 40
KB of code) refetches from flash for every body, while it wins on
instructions and data misses. The heap peak is 1092 KiB (sema 733 KiB,
codegen 798 KiB on the host). A full build of stress_1k takes about 2.6 s.
 The allocator's
mmap/munmap traffic costs only about 5%. The time is instruction count
and the 16 KiB XIP cache, so the levers are less work per line and
smaller hot code.

Arenas are reset between bodies, and their chunks are reused or unmapped,
so the block can shrink. An ATRANS block gives back its top only when at
least 64 KiB and a quarter of it are free ([atrans.md](atrans.md)).

## 5. Borrow checking

rustc's borrow checker is NLL, which is location-insensitive in its
outlives constraints. A checker that reproduces NLL's rules therefore
accepts and rejects what rustc does. That includes NLL's known false
positive (a conditional return of a borrow), which rustc rejects too. The
policy is that **rejecting valid code is worse than missing an error**.
Whenever a construct isn't modelled, `rsc` accepts it, and `-W unchecked`
says where that happened.

### 5.1 Moves and initialization

- **Move paths:** a local plus field projections. There are no moves out of
  `Index` or `Deref`, except a `Box` deref.
- **Dataflow:** forward "maybe initialized" and "maybe uninitialized"
  sets over move paths, at each point.
- **Errors:**
  - E0382: use of a maybe-moved value
  - E0381: use of a possibly uninitialized value
  - E0384: assigning twice to an immutable binding
  - E0507: moving out of a borrow (an operand `Move(*r)` of a non-`Copy`
    type)
  - E0508/E0509: moving out of an array element, or out of a type that
    implements `Drop`

### 5.2 Loans and regions

1. **Regions.** Every reference type in a local's type, and every borrow
   expression, gets a fresh region variable. Signature regions are
   universal: they come from elision rules or explicit `'a`.
2. **Constraints.** A type check of the IR relates the two sides of each
   assignment and each call's arguments, parameters and return value.
   `&'a T` is covariant in `'a` and `T`. `&mut T` is invariant in `T`.
   `Box<T>`, `Vec<T>` and `Option<T>` are covariant. A reborrow
   `&'r (mut) *p` with `p: &'q (mut) T` adds `'q: 'r`. Each relation adds
   an outlives constraint `'a: 'b`.
3. **Liveness.** A backward dataflow finds the locals live at each point.
   A local that is live only for its drop keeps its regions live only if
   its type has a user `Drop` impl. The library containers count as
   `#[may_dangle]`, as in std, so `Vec<&T>` isn't over-constrained.
4. **Region values.** Each region starts as the set of points where a live
   local's type mentions it. The outlives constraints are then propagated
   to a fixed point (`'a: 'b` means `'a ⊇ 'b`). A universal region holds
   every point plus its end marker. These sets are bitsets, of points ×
   regions, per function. A 1,000-statement function with 500 regions
   needs 62 KB. Past a budget, the function is accepted unchecked, with a
   warning.
5. **Loans in scope.** A forward dataflow does the job. A borrow generates
   loan `L(place, kind, region)`. `L` is killed at points outside its
   region, and by an assignment to a prefix of its place.
6. **Access checks.** At each read, write, move, `StorageDead` and `Drop`
   of place `P`, every in-scope loan whose place overlaps `P` is checked.
   Places overlap when one is a prefix of the other. Distinct fields are
   disjoint. Two indexes always overlap.
   - A write conflicts with any loan.
   - A read conflicts with a mutable loan.
   - A two-phase mutable loan behaves as shared until its activation
     point, the call, so `v.push(v.len())` passes.
   - The errors are E0499, E0502, E0505 and E0506.
7. **Universal regions.** A constraint between two universal regions must
   follow from a declared bound or an implied bound (`&'a &'b T` implies
   `'b: 'a`). Otherwise the error is "lifetime may not live long enough".
8. **Locals that die while borrowed.** A loan of a local that is still in
   scope at that local's `StorageDead` is E0597. When the loan reaches the
   return place, it is E0515 ("returns a reference to data owned by the
   current function").

The textbook cases fall out of these rules:

- `let r = &v[0]; v.push(1); use(r)`: `v[0]` is `*Index::index(&v, 0)`,
  whose signature ties the result to the shared loan of `v`. `r` is live
  at the `push`, whose `&mut v` conflicts with that loan: E0502.
- Use after move is E0382.
- Returning `&local` is E0515.
- A reference outliving its referent in a block is E0597.

### 5.3 Closures

A closure body is its own IR body. Its captures are fields of the
environment, borrowed or moved by the capture analysis, with Rust 2021
disjoint field captures. Building the closure borrows each captured place.
That loan's region appears in the closure's type, so the loan stays live
as long as the closure value does. Inside the body, capture regions are
treated as universal. Requirements between them that the body would
propagate to the creator (NLL's closure region requirements) are accepted,
not checked, which is the permissive side. That still catches the common
cases: a variable used mutably while a closure that borrows it is alive,
or a closure that borrows a local and outlives it.

### 5.4 Drop elaboration

After borrow checking, each `Drop(place)` is resolved by the
initialization dataflow:

- definitely initialized: an unconditional drop
- definitely uninitialized: removed
- maybe initialized: guarded by a drop flag, a byte local that is set at
  initialization and cleared at a move

Partial moves drop the remaining fields one by one.

### 5.5 Out of scope, and later

- **M3:** structs and enums with lifetime parameters, treated as
  covariant, which is permissive (it can miss an error through a
  `&'a mut` field, never reject valid code). **Later:** their variance,
  computed from their fields by a small fixed point.
- **Out:** variance in general beyond the built-in rules, higher-ranked
  trait bounds, lifetime bounds on `dyn` objects (`dyn Trait + 'a` is not
  checked), `impl Trait` capture rules, and code that only Polonius
  accepts.
- **Out, decided 2026-11-29: `macro_rules`.** Only the built-in macros
  (section 3.1) are supported. A program with `macro_rules!` is rejected
  with "not supported"; the coverage audit counts it as by design.

## 6. Code, tools and debugging

### 6.1 Where `rsc` lives and how big it may be

- **The binary is an ATRANS v3 program.** Its text is copied into one
  contiguous PSRAM block at the first exec and shared by all `rsc`
  processes. The text window allows up to 4 MiB, but the real limit is
  contiguous room in the 5 MiB pool. **Budget: 768 KiB of text; target
  512 KiB.** The xip romfs doesn't apply, because it runs FDPIC files in
  place, not ATRANS text.
- **Rootfs** (`/usr/bin/rsc`, plus `/usr/lib/rsc/` for `librsrt.a`,
  `std.rmeta` and `libstd.a`). The squashfs has about 3.0 MiB of headroom,
  and `rsc` with its library should compress to 0.3–0.6 MB **(estimate)**.
- **SD extras** (`/mnt/sd/extras/rsc/`, decided) until the language
  settles, so builds change without a reflash. `rsc` finds its library relative to its own
  path, as Vim finds `runtime/`. It can move to the rootfs from milestone 4
  or later.
- **The size risk:** compilers are dense code. At claude-remote's 30 bytes
  per line, a 30k-line `rsc` would be 900 KiB **(estimate)**. To stay under
  budget, `rsc` keeps `core::fmt` out of its hot paths, keeps generic
  collections few, and measures text at every milestone. If that isn't
  enough, `rsc` splits into two processes, `rsc` (through borrowck) and
  `rsc-cg` (codegen), which already talk through the IR store. Each would
  then have its own text and its own 4 MiB of data.

### 6.2 Implementation language

**Decided: Rust, `no_std` + `alloc`, cross-compiled on the host exactly
as `claude-remote/` is** (`thumbv7m-none-eabi`, `opt-level = "z"`, LTO,
`panic = "abort"`, its own `link-arm.x` and `sys.rs` syscall layer). A
second `sys` implementation on `std` lets the same crate run natively on
the host for tests.

- **Against C:** a compiler is mostly sum types and `match` over them, and
  the borrow checker alone is a large piece of dataflow code. A
  memory-safety bug in a compiler that runs in a 4 MiB window with no
  debugger on the board is expensive to find. C's real advantage, rebuilding
  on the board with `cc`, comes with tcc's code: 1.8× larger (380,500 vs
  206,841 bytes for tcc itself) and about 5× slower (CoreMark 163 vs 850).
- **Self-hosting (optional, kept in mind):** where it costs nothing, write
  `rsc` in a dialect the subset will support by the end of Tier 2. That means no `macro_rules`, no structs with lifetime
  parameters (`u32` indexes into arenas instead, which also suits the
  memory budget), no trait objects with lifetimes, and derives limited to
  Debug, Clone, Copy and PartialEq. Self-hosting then becomes a late
  milestone test rather than a rewrite. Until then, the shipped `rsc` is
  the one rustc builds, because it will be faster.

### 6.3 Debugging the output

- `rsc --emit=ir`: the CFG IR after each pass, with spans.
- `rsc --emit=lir` and `--emit=listing`: machine code with addresses, an
  IR statement and a source line per group, and the relocations, much as
  `objdump -dr` shows them.
- `cc -g` at link time keeps the symbol table (without it, tcc's
  executable has none: spike 1). Debugging on the host with
  `qemu-arm -g` and `gdb-multiarch` then has symbols. DWARF line tables
  can come later.
- Panics carry `file:line:col`, as Rust's do. That covers most failures.

## 7. Runtime library

There are two parts.

**`librsrt.a`, in C.** It is built on the host by `atrans-gcc -Os` and
shipped prebuilt. It can also be rebuilt on the board with `cc`.

- **Panic:** `rs_panic_fmt`, `rs_panic_bounds`, `rs_panic_overflow(kind)`
  and friends. Each writes `thread 'main' panicked at FILE:LINE:COL:` and
  a message to stderr, in rustc's layout. The wording of the message needn't
  match rustc's. It then flushes stdout and calls
  `_exit(101)`, rustc's exit status for a panic in `main`. There is no
  unwinding, so drops don't run on a panic. Differential tests compare
  status classes (section 8).
- **Allocation:** `rs_alloc(size, align)`, `rs_realloc` and `rs_dealloc`
  over musl's `malloc`, with `posix_memalign` above 8-byte alignment.
  Allocation failure calls `rs_oom` and aborts.
- **Stdout:** a line-buffered writer, as Rust's `LineWriter` stdout is,
  flushed at exit. `eprint!` is unbuffered.
- **Formatting:** the compiler turns `format_args!` into calls such as
  `rs_fmt_str(w, p, n)`, `rs_fmt_i32(w, v, &spec)`, `rs_fmt_u64`,
  `rs_fmt_f32` and `rs_fmt_char`. `w` is a sink (stdout, stderr or a
  `String`), and `spec` packs fill, alignment, width, precision, sign,
  `#`, `0` and `x`/`X`/`b`/`o`/`e`.
  - Floats print as Rust prints them: the shortest digits that round-trip,
    never an exponent in `{}`, and `1` for Display against `1.0` for Debug.
    This is cheap to get right, and tests compare floats as values anyway. The
    runtime tries `snprintf("%.*e")` at increasing precision until
    `strtof`/`strtod` round-trips. musl rounds both correctly. Then it lays
    the digits out Rust's way.
  - `{:?}` on derived types calls the generated `fmt_debug` functions,
    which use `rs_dbg_struct_begin`/`field`/`end` and the like. `{:#?}`
    comes in Tier 2.
- **Process:** `rs_main` runs `main`, then maps `Result` returns to an
  error message and exit status 1. It also stores `argc`/`argv` for
  `std::env::args`.

**`std` (lite), written in the subset.** It holds `Option`/`Result`
methods, `Vec<T>`, `String`, `Box<T>`, `HashMap<K, V>` (open addressing
with a fixed seed, so its iteration order differs from rustc's and tests
must not print it), slices and `&str` methods, `Iterator` with common
adapters, and `fmt::{Display, Debug, Formatter, Write}`. It uses `unsafe`
intrinsics (`ptr_read`, `ptr_write`, `ptr_offset`, `size_of::<T>()`,
`rs_alloc`) that ordinary user code can't name. It is built into
`std.rmeta` (generic IR) and `libstd.a` (non-generic code).

Option and Result are built in from Tier 1 as compiler-known enums, so the
subset needs no generics before milestone 5.

## 8. Tests

- **Unit tests:** `cargo test` on the host build (the `std` `sys` layer)
  for the lexer, parser, typeck, IR passes and layout.
- **The encoder against GNU `as`:** for each instruction form, with
  sampled registers and immediates, assemble the same line with
  `arm-none-eabi-as -mthumb -march=armv7-m` (installed on the host) and
  compare bytes. Also round-trip `rsc`'s objects through
  `arm-none-eabi-objdump -dr`, and link the test programs with `cc -g` so
  that `check-atrans.py` can check them (spike 1).
- **Differential programs:** a corpus of `.rs` programs, hand-written
  ones plus run-pass tests from `tests/ui` filtered to the subset.
  - The oracle is host rustc for a 32-bit target, so that `usize` and
    overflow behave the same. The preferred one is
    `armv7-unknown-linux-musleabi`, run under qemu-arm; `i686` is the
    fallback **(unverified: the rustup target and its linker setup in
    this image)**.
  - The candidate is `rsc` (host build), linked with the cross
    `armv7m-tcc` and run under qemu-arm.
  - The comparison is of the operating outcome: stdout (with floats
    compared as values), whether and where the program panicked, and the
    exit status class: 0, 101 (panic), or other. The wording of panic
    messages and the layout of `{:#?}` are not compared.
  - This runs in `rp2350-native-tcc` through `tcc/run-host.sh`, next to
    `tcc/native-test.sh`. qemu's large stack hides stack overflows, so the
    board run below still matters.
- **Differential borrow checking:** take rustc's `tests/ui/borrowck`
  (474 files) and `tests/ui/nll` (224), keep those that `rsc --parse-only`
  accepts within the subset, and compare accept/reject and error codes
  with `rustc --emit=metadata`.
  - **False rejects must be zero, and they block CI.** Missed errors are
    counted and tracked.
  - Our own suite of about 100 textbook cases comes on top, each with an
    expected code.
- **Fuzzing (later):** a generator of random well-typed subset programs,
  csmith-style, for differential codegen tests against rustc.
- **On the board:** `rsc-tests/run.sh`, like
  `/usr/libexec/atrans-tests/run-tests.sh`, compiles and runs a fixed set
  of programs. `rsc -Z time-passes` prints pass times and its own peak
  memory (`getrusage` `ru_maxrss`, which this kernel keeps:
  [memory.md](memory.md)). The board is the only place that sees real
  stack and memory limits and XIP-cache effects.

## 9. Milestones

Line counts are cumulative Rust in `rsc` plus the runtime. Weeks are for
one experienced person full-time **(rough estimates)**. Borrow checking
and trait resolution carry most of the schedule risk.

| | Milestone | Contents | Size | Effort |
|---|---|---|---|---|
| M0 | Skeleton | `rsc/` crate, board and host `sys` layers, driver, docker test runner, encoder-vs-`as` test, the `.o` writer from `spikes/rsc-backend/mkobj.py` ported | 1.5k | 1 wk |
| **M1** | **`rsc hello.rs -o hello` on the board** | Lexer, parser for items, statements and expressions; `fn`, `let`, `mut`, integers, bool, `&str` literals; `if`/`while`/`loop`; calls; `println!` with `{}` and `{:?}` for integers, bool and `&str`; typeck without generics; IR; codegen v0 (frame slots, no allocator); runtime panic, fmt and stdout; link through `cc`. Record the board's time and peak memory | 7k | 3–4 wk |
| M2 | Tier 1 language | structs, tuples, arrays and slices with bounds checks, `for` over ranges, impl methods, enums with data, `match` (decision trees and exhaustiveness), built-in Option/Result and `?`, integer types up to 64 bits, `f32`/`f64`, overflow checks, `as` casts, consts, format specs. Differential corpus of 200 or more programs passing | 16k | 6–8 wk |
| M3 | Borrow checking | moves and initialization, loans, liveness, regions, two-phase borrows, reborrows, elision and explicit `'a`, structs and enums with lifetime parameters, rustc's error codes; the borrowck corpus with zero false rejects | 20k | 5–6 wk |
| M4 | Code quality | linear scan, 16-bit encodings, `tbb`/`tbh`, branch relaxation, peepholes; benchmarks against tcc-compiled C and rustc `-Oz` output; move to the rootfs | 22k | 3–4 wk |
| M5 | Tier 2a | generics and monomorphization, traits with static dispatch, bounds, associated types (minimal), `.rmeta` and the IR store on SD, `std` lite with Vec, String and Box, `Drop` with drop flags, derives, `mod` files, `--edition 2024` temporary scopes | 31k | 8–10 wk |
| M6 | Tier 2b | closures (Fn, FnMut, FnOnce, captures, borrowck of captures), `dyn Trait` and `Box<dyn Trait>`, HashMap, `Iterator` and `for` over iterators | 37k | 6–8 wk |
| M7 | Optional | self-hosting test; DWARF line tables | — | — |

The M1 demo, on the board:

```sh
cd /mnt/sd/extras/rsc
cat > hello.rs <<'EOF'
fn main() {
    let n = 6 * 7;
    println!("Hello from Rust on the RP2350: {}", n);
}
EOF
./rsc hello.rs -o hello && ./hello
```

## 10. Risks

| Risk | Mitigation |
|---|---|
| `rsc`'s text outgrows 768 KiB | Measure at each milestone; no `core::fmt` in hot paths; split into `rsc` + `rsc-cg` (section 6.1) |
| Type inference, method resolution and coercions grow without bound | A strict subset, with a clear "unsupported in rsc" error naming the feature |
| Borrowck rejects valid code | Accept what isn't modelled; zero false rejects on the corpus blocks CI; host rustc stays the authority |
| tcc's linker: a fixed set of relocations, no gc-sections, no symbol table without `-g` | Emit only those relocations; reachability-driven codegen; `-g` for debug links. The linker is in this repo and can be patched |
| qemu hides stack overflows, MPU faults and cache effects | Board runs at every milestone (section 8) |
| Growing an ATRANS block copies it (about 71 ms from 512 KiB to 1 MiB) | Arenas reused per function; budgets in section 4.3 |
| Outcomes that differ from rustc's where it matters (integer edge cases, float values, drop order) | Differential tests compare outcomes, not bytes; tests avoid unordered output such as HashMap iteration |
| Edition semantics (2021 vs 2024: temporary scopes in tail expressions and `if let`) | Both behind `--edition` (section 3.5), each tested against rustc in that edition |

## Appendix: spike results

Run with the board's tcc (gcc-built, ATRANS) under qemu-arm in
`rp2350-native-tcc` (`spikes/rsc-backend/run.sh`). The times are qemu on
an Apple-silicon Mac, not the board.

1. **Linking a hand-made object.** `mkobj.py` writes `main` and `rs_add`
   as Thumb-2 machine code with `.rodata`, `.data` and the relocations
   listed in section 1. `cc -o hand hand.o c_helper.o` linked it. The
   program printed its message, and its exit status was 42 via the call
   chain `c_helper` → `rs_add` and a `blx` through `fnp`. Segments came
   out in the v3 windows: R+X at 0x11c01ca0, RW at 0x11020c08. Peak link
   heap was 112 KiB, in 0.016 s. Without `-g` the executable has no symbol
   table at all. Linked with `cc -g`, it passes `check-atrans.py`.
2. **Assembly.** `.S`: `error: asm not supported`. `__asm__("nop")`:
   `error: inline asm() not supported`.
3. **tcc on IR-shaped C** (`gen_c.py`, no headers):

   | Functions | Lines | Bytes of C | Peak heap | Time (qemu) | `.text` |
   |---|---|---|---|---|---|
   | 50 | 2,828 | 87,112 | 468 KiB | 0.044 s | 57,404 |
   | 200 | 11,346 | 349,079 | 692 KiB | 0.114 s | 229,464 |
   | 800 | 45,389 | 1,398,497 | 1,244 KiB | 0.389 s | 920,220 |

   With `#include <stdio.h>` added to the 50-function file, the peak was
   492 KiB. Linking the 800-function object into a 995,145-byte executable
   without `TCC_LINK_SCRATCH` took 1,956 KiB.
4. **Code size of the 200-function file:** gcc -O0 129,856; -O1 41,460;
   -Os 38,592; -O2 42,576; the board's tcc 229,464. In tcc's code every
   operand is loaded from and stored back to an `fp`-relative slot, nearly
   all in 32-bit encodings, and each checked add takes 3 + 9 instructions before
   its inline panic call.
5. **Calibration.** CoreMark under qemu-arm: tcc-built 2,539 and 2,828
   iterations/s, gcc -O2 8,207 and 9,766, over two runs. The board scores
   163 and 850, so qemu is 10–17× the board here. CoreMark's loop fits the
   XIP cache and tcc's working set doesn't, so board estimates scaled from
   qemu times are lower bounds.
