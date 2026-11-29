# rsc/harness/fuzz: the differential fuzzer

Random, valid, deterministic programs in rsc's subset, compiled by rustc
(the oracle) and by rsc, run and compared as `harness/run.sh` compares
the run-pass corpus (plan section 8, "Fuzzing"). Owner: workstream I.

```sh
rsc/harness/fuzz.sh --minutes 30              # fuzz; mismatches reduced into found/
rsc/harness/fuzz.sh --n 480 --seed 1000       # 480 programs from seed 1000 on
rsc/harness/fuzz.sh --n 96 --no-reduce        # classify only
rsc/harness/fuzz.sh --reduce found/X/orig.rs  # reduce one program again (writes X/orig.min.rs)
rsc/harness/fuzz.sh --check a.rs b.rs         # classify given programs
python3 rsc/harness/fuzz/gen.py 1234          # one program on stdout
```

Options: `--batch B` (programs per container run, default 48), `--jobs J`
(parallel compiles), `--size X` (scales functions, statements and the
run-time budget), `--hazard P` (the rate of raw, possibly panicking
operations; default: chosen per seed from 0 to 0.08), `--max-reduce N`
(reductions per session), `--no-known` (don't filter known bugs),
`--rsc-flags "-Z regalloc=off"` (or `RSC_FLAGS`). `FUZZ_TIMEOUT` is
qemu's timeout per program (default 10 s).

## How a batch runs

1. `gen.py` makes B programs from consecutive seeds.
2. On the host, in parallel: `rustc +1.97.1 --target
   armv7-unknown-linux-musleabi -C overflow-checks=on` (static, rust-lld:
   the run.sh oracle flags) and `rsc-host --emit=obj`.
3. One `docker exec` into a container (`rp2350-native-tcc`, started once
   for the session and removed at exit) runs `harness/in-container.sh`
   on the batch: the oracle under qemu-arm, each candidate linked by the
   board's cross tcc with `librsrt.a` and run under qemu-arm.
4. `compare.py`'s rules: stdout (floats as values), the status class
   (0, 101, other), a panic's `LINE:COL`.

Each batch gets its own directory, `rsc/target/harness/fuzz-PID-…`,
removed when the batch is done, so several fuzzers can run at once and
nothing but `found/` stays on disk. About 440 programs a minute on a
10-core Mac with no mismatches (reductions take 30 s to a few minutes
each).

## Classes

| Class | Meaning |
|---|---|
| `rsc-reject` | rsc reports an error on a program rustc accepts (the worst) |
| `rsc-unsupported` | rsc says "not supported" / "not implemented" |
| `rsc-crash` | rsc-host panics, dies or takes over 60 s |
| `link-fail` | rsc's object doesn't link with the cross tcc and librsrt.a |
| `cand-crash` | the candidate dies (signal, timeout) where the oracle doesn't |
| `wrong-outcome` | the status class or the panic location differs |
| `wrong-output` | stdout differs |
| `gen-invalid` | rustc rejects the program: a generator bug, saved unreduced |
| `known` | a reported bug that would hide others (`known_bug` in fuzz.py); counted, not saved |

## found/

One directory per finding: `min.rs` (the reduced reproducer), `orig.rs`,
`info.txt` (class, signature, seed and options, the difference, both
outputs of `min.rs`) and `seeds.txt`. Rejects, crashes and link failures
are keyed by a signature (the normalized message, or rsc's panic
location), so a second seed with the same signature is only appended to
`seeds.txt`; output and outcome mismatches get a directory per seed.
`gen.py SEED` with the options in `seeds.txt` regenerates the original.

## The reducer (reduce.py)

Delta debugging over lines, every candidate tested in batches (one
container run each): whole blocks (`{` to its `}`, biggest first),
unwrapping if/for/while/loop bodies and dropping else branches, ddmin
line chunks (n halving to 1), then replacing parenthesized binary
expressions by an operand. A candidate stays only if rustc still builds
it and the mismatch keeps its class (and signature, where that is a
message). Loop counters and their break guards go only with their loop,
so a reduction can't make a loop infinite.

## What the generator makes (gen.py)

Tier 1, M1–M3: every integer width (i8–i64, u8–u64, isize, usize), bool,
char, f32, f64, `&'static str`, tuples, arrays, `&[T]`/`&mut [T]`,
structs (named and tuple) and enums with data (all `#[derive(Clone, Copy,
Debug, PartialEq)]`), Option and Result, `&T`/`&mut T` parameters; impl
methods (`&self`, `&mut self`, `self`); functions of up to 10 mixed
parameters; for (`..`, `..=`, `0..x.len()`), while, loop with labels and
break values, break/continue (labelled too); match (dense jump tables,
sparse literals, ranges, `|`, guards, `@`, nested enum/Option/Result/
tuple/struct/array patterns, slice patterns with `..` and `rest @ ..`,
through `&mut` too), `matches`-style matches, if let, let else, `?` on
Option and Result; `as` casts between all the numeric types, bool, char
and u8→char; `{}`/`{:?}` and width, fill, alignment, sign, `#`, `0`,
precision, `x X o b e E`, `{name}`, `{:w$}` and `{:.*}`.

Valid by construction (the docstring of gen.py has the rules): locals
are all Copy values, references live only in parameters and slice-pattern
bindings, a call's `&mut` argument has a root no other argument mentions,
calls taking `&mut` are statements, never subexpressions; arithmetic is
masked or goes through the program's own checked helpers, except the
hazards, whose operands are parameter-derived so rustc's const lints
can't see them; loops are bounded and a cost model bounds run time and
output.

`--m5` is reserved for generics and traits (M5), not generated yet.

Hand-reduced reproducers, where the reducer's `min.rs` still carries
noise, are `repro.rs` beside it, with a comment saying what differs.
`fuzz.sh --no-known --check found/*/repro.rs` reruns them all.
