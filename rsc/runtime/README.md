# librsrt: the runtime for rsc programs

The C library that programs compiled by `rsc` link against: panics,
stdout/stderr, formatting, allocation, the process entry and float-to-int
casts. Plan section 7 ([docs/rust-compiler-plan.md](../../docs/rust-compiler-plan.md)).
[`rsrt.h`](rsrt.h) is the ABI contract with the code generator: every
symbol, its arguments and registers under AAPCS soft-float, and which
ones never return.

The target is the operating outcome of a rustc 1.97 build: the same
stdout, the same panic location and status, stderr in rustc's layout.

## Build

```sh
# in rp2350-native-tcc: atrans-gcc -Os (shipped) and the board's tcc
ROOT=/work/rsc-spike/root tcc/run-host.sh sh /native/rsc/runtime/build.sh
# on the board
sh build.sh board
```

`build.sh gcc` leaves the shipped library at `rsc/runtime/librsrt.a`
(gitignored), where rsc's harness looks for it (`RSRT=path` overrides).
The tcc build goes to `/work/rsc-runtime-build/tcc`. Both builds pass the
same tests; the tcc one is twice the size.

| File | What |
|---|---|
| `io.c` | stdout (Rust's `LineWriter`, 1024 bytes), stderr, the String sink, decimal digits |
| `fmt.c` | padding (`pad`, `pad_integral`, `pad_formatted_parts`), integers, bool, char, str, `{:?}` escapes |
| `fmt_float.c` | f32/f64: shortest round-trip digits, exact precision, exponent forms |
| `escape.c`, `escape_table.h` | which chars `{:?}` prints as `\u{..}`; the table is rustc's own answer, made by `gen/escape_table.rs` |
| `dbg.c` | DebugStruct/Tuple/List/Set/Map, compact and `{:#?}` |
| `panic.c`, `panic_ext.c` | panics; the second holds those that need `fmt.o` |
| `alloc.c` | `rs_alloc` and friends over musl malloc |
| `cast.c` | saturating float-to-int `as` |
| `mulo.c` | whether a 64-bit multiply overflows (checked `*` on u64, i64) |
| `dyn.c` | the drop of a `Box<dyn Trait>` through its vtable |
| `sys.c` | stdin (`fill_buf`, `consume`), files, directories (`rs_mkdir`, `rs_rmdir`, `rs_opendir`, `rs_getdents`), `rs_readlink`, `rs_fcntl`, stderr's `write`, errno text: std's io, fs (contract 3.5.1) |
| `env.c` | `rs_getenv`, `rs_setenv`, `rs_unsetenv`: std's `env::var`, `var_os`, `set_var` and `remove_var` (contract 3.5.1); its own object, so only programs that use the environment link getenv |
| `thread.c` | `rs_thread_spawn`, `rs_thread_join`, `rs_thread_drop`, `rs_futex_wait`/`wake`, the 32- and 8-bit atomics, `rs_sleep`, `rs_yield`: std's thread and sync (contract 3.5.7); linked only by programs that use them (io.c has the print lock and what thread.c shares with it) |
| `main.c`, `exit.c` | `main`, `std::env::args`, `process::exit` (libc `exit`: atexit handlers run) |

Objects are split so that a program pulls in only what it uses (tcc does
not garbage-collect sections). A program that only prints literals links
`io.o`, `panic.o`, `main.o` and `exit.o`.

## Tests

```sh
ROOT=/work/rsc-spike/root tcc/run-host.sh bash /native/rsc/runtime/tests/run.sh
```

Each `tests/cases/NAME.c` calls the runtime the way generated code will,
and `NAME.rs` is the same program in Rust. `NAME.expected` is what the
Rust program does under host rustc (`tests/gen-expected.sh`, committed):
stdout, stderr, both together (`2>&1`, which shows the ordering of
buffered stdout against stderr) and the exit status, for each line of
`NAME.runs` (arguments; `| ARGS` pipes stdout into `head -n 1`). `run.sh`
links every case with the board's tcc against both builds of the library,
runs it under qemu-arm and compares. It also runs `check-atrans.py`
and prints sizes and a small benchmark.
`tests/gen.py` writes the two generated pairs, `fmt_matrix` (every
type × value × spec) and `casts`.

| Case | Covers |
|---|---|
| `fmt_matrix` | 7,805 formats: all integer types, f32/f64, str, char and bool, against 7–42 specs each |
| `floats` | every power of two (f64 and f32, with neighbours for f32), 1,600 random bit patterns, ties, long precisions |
| `escape_all` | `{:?}` of every char and of every char in a str, hashed per plane; the String sink |
| `dbg` | derived Debug for structs, tuples, enums, Option, Vec, maps, sets; specs reaching fields; `{:#?}` |
| `panics` | 32 panics, each after a full and a partial line of stdout |
| `process` | args, `exit`, main's `Err`, EPIPE, stdout buffering against stderr |
| `alloc`, `oom` | alignments up to 4096, realloc, zeroed memory, String growth; allocation failure |
| `casts` | float-to-int `as` for 53 f64 and 41 f32 values into 8 types |
| `hello` | the minimal program, for its size |

## What rustc 1.97 does that the brief didn't say

- The panic header starts with a blank line and carries the thread id:
  `\nthread 'main' (PID) panicked at FILE:LINE:COL:`. The runtime prints
  the PID, which is the main thread's id on Linux. The tests normalise
  the id.
- `{:?}` of a str or char ignores width and precision. bool, numbers and
  derived types honour them, and derived types pass the spec on to each
  field.
- Shortest float digits break an exact decimal tie upward
  (`2^-25` is `2.9802322387695313e-8`). Exact-precision formatting
  (`{:.3}`) rounds ties to even. musl's printf rounds ties to even, so the
  shortest path rounds on its own.
- `{:05}` of NaN is `00NaN`, and NaN never takes a sign.
- A failed write to stdout panics at `library/std/src/io/stdio.rs:1166:9`
  with "failed printing to stdout: Broken pipe (os error 32)". SIGPIPE is
  ignored, as Rust's runtime ignores it.
- Allocation failure prints its message and the backtrace note, then
  aborts with SIGABRT (status 134), without flushing stdout.
