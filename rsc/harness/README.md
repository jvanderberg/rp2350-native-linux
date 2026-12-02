# rsc/harness: differential tests

The tests of plan section 8 that need more than `cargo test`. Owner: the
infra workstream (rsc/README.md). The corpus is in [`../tests/`](../tests/README.md).

```sh
rsc/build.sh                      # the board binary and rsc-host; text size; check-atrans.py
rsc/harness/smoke.sh              # the board binary under qemu-arm: check-atrans, driver, spawn, allocator
rsc/harness/run.sh                # run-pass and borrowck: oracle vs. candidate
rsc/harness/run.sh run-pass --milestone M1
rsc/harness/run.sh run-pass --only hello fizzbuzz
rsc/harness/run.sh run-pass --bless   # rewrite tests/run-pass/*.stdout, *.outcome from the oracle
rsc/harness/run.sh run-pass --regalloc=off   # the candidate with -Z regalloc=off (lowering v0, the reference; host only)
rsc/harness/run.sh borrowck
CANDIDATE=rsc/harness/stub/candidate.sh rsc/harness/run.sh run-pass --only hello panic_bounds float_arith int_arith
rsc/harness/pack-board.sh         # target/rsc-board.tar for the SD card
rsc/harness/board-smoke.sh        # pack target/board-smoke/ (rsc, link object, runtime, cases)
rsc/harness/board-smoke.sh --run [HOST]   # the coordinator only: copy to /mnt/sd/rsc-smoke and run it
rsc/harness/fetch-rustc-tests.sh [--volume]   # rustc's tests/ui/borrowck and tests/ui/nll
```

Needs: rustup with the pinned toolchain (`rust-toolchain.toml`; `run.sh`
adds the `armv7-unknown-linux-musleabi` target to it), python3, and either
the native runner's tools or Docker with the `rp2350-native-tcc` image and
the `rp2350-native-work` volume holding the cross tcc
(`/work/tcc-cross-board`, from `tcc/`).

## Native runner (no Docker)

```sh
brew install unicorn arm-none-eabi-gcc   # Debian: libunicorn-dev gcc-arm-none-eabi
rsc/harness/native-setup.sh              # once, and after tcc's patches or armrun change
```

`native-setup.sh` builds into `NATIVE_WORK` (default
`~/.cache/rp2350-native-work`, the volume's counterpart, shared by every
checkout; one setup at a time, and each file renamed into place, so runs
in other checkouts are safe): the patched tinycc as a host cross compiler
(`tcc-cross-board/armv7m-tcc`, the board's sysroot from
`out/atrans-sysroot.tar.gz` built in), and `bin/armrun`. From then on
`run.sh`, `fuzz.sh`, `bench.sh`, `bench-compile.sh`, `smoke.sh`,
`lower-link-test.sh` and `codegen-link-test.sh` run on the host
([`runner.sh`](runner.sh); `RSC_RUNNER=docker` goes back to the
container): [`native.sh`](native.sh) is in-container.sh's half, with the
programs run in parallel. The link tests use the cross tcc where the
container used the board's tcc under qemu-arm (one source, one sysroot).

[`armrun`](armrun/armrun.c) takes qemu-arm's place: Unicorn (qemu's CPU
emulator as a library) runs the static Arm programs, and armrun is the
Linux they see: the ELF loader, the stack and auxv, the kuser helper page,
both thread-pointer schemes (TPIDRURO for rustc's musl, the get_tls
syscall for the board's) and the system calls static musl and std make,
done with the host's. One thread (spawn, vfork and fork are host forks,
as qemu-user makes them, and execve runs the host's program, or armrun
for an Arm one); a program's signal handlers are not run (a fault or
abort ends it, exit status 128+N, without a host crash report).
`armrun -strace` logs the system calls, and an unsupported one says so
on stderr. For the benchmarks, `-hist FILE` (bench.sh) and `-trace FILE`
(bench-compile.sh) count instructions as qemu-arm -singlestep -d exec
does, Thumb IT blocks' skipped instructions included: per function the
counts are qemu's (the programs' totals differ by a few hundred, libc's
start on another environment).

The runtime archive: `runtime/librsrt.a` (`build.sh gcc`, the board's)
while it is newer than the runtime's sources, else
`runtime/build-native/librsrt.a`, which `runtime/build.sh native`
(arm-none-eabi-gcc for the atrans gcc's target and ABI) makes in a second
when needed. That one is never copied to `librsrt.a`: `pack-board.sh`
ships only the atrans gcc's.

Still in a container: `runtime/build.sh gcc` (the board's librsrt.a: the
atrans gcc is a Linux program), `fetch-rustc-tests.sh --volume`, and the
Buildroot builds that make the sysroot tarball.

## The oracle

Host `rustc`, the pinned 1.97.1, for **`armv7-unknown-linux-musleabi`**: a
32-bit Arm target, so `usize` is 32 bits and overflow happens where it
does on the board. Static, linked by the toolchain's own `rust-lld` with
musl's self-contained crt objects and libc, so no cross linker is needed:

```sh
rustc +1.97.1 --edition 2021 --target armv7-unknown-linux-musleabi \
  -C overflow-checks=on -C debuginfo=0 \
  -C linker=rust-lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static \
  -o prog prog.rs
qemu-arm prog          # in rp2350-native-tcc
```

The panic strategy is rustc's default, unwind: a panic in `main` exits
101, as `librsrt.a`'s `rs_panic_*` do (plan 7), so no status mapping is
needed. (`panic=abort` would exit by SIGABRT, 134.) The i686 fallback
wasn't needed.

## The candidate

`rsc-host --emit=obj -o NAME.o NAME.rs` on the host, then, in the
container, `armv7m-tcc -B/work/tcc-cross-board/B -g -o NAME NAME.o
librsrt.a` (the board's sysroot is built into that tcc) and `qemu-arm
NAME`. `RSRT=path` (under the repository) chooses the runtime archive;
the default is `rsc/runtime/librsrt.a`, and without it the candidate is
linked against libc alone. While `rsc` can't compile, it says
"not implemented" and every test is a SKIP.

`stub/candidate.sh` stands in for `rsc-host` to test this path: for the
four tests with a C twin in `stub/` it builds an object with
`arm-none-eabi-gcc`, which the cross tcc links and qemu-arm runs. Three
pass (one prints its floats with C's `%.17g`, one panics in the runtime's
layout) and `int_arith` fails on purpose.

## The comparison (compare.py)

The operating outcome, not bytes (plan, Decisions and section 8):

- **stdout**, line by line. Text between numbers must match exactly.
  Integers must match exactly (so `{:03}` is checked); a number with a
  `.`, an exponent, `inf` or `NaN` is compared as a value: equal as f64, or
  equal after rounding both to f32 (the comparison doesn't know the
  type, so a value printed at f32 precision passes for an f64 too).
- **the status class**: `0`, `101` (a panic), or other (an exit status, a
  signal, or 124 for the 10 s timeout). The status itself is recorded
  but not compared.
- **for a panic, where**: `LINE:COL` from `panicked at FILE:LINE:COL:` on
  stderr. The file name and the message's wording are not compared;
  stderr is not compared otherwise.

The expected results are committed beside each test (`NAME.stdout`,
`NAME.outcome`, written by `--bless`). Each run also checks that the
oracle still agrees with them, so a toolchain change shows up.

**borrowck**: `rustc --emit=metadata` and `rsc-host --emit=metadata` on
the host; each test's `//@ expect:` line (`accept`, `reject` for an error
without a code, or the codes) must match the oracle, and the candidate is
compared with it. A false reject fails the run (plan 8: they block CI); a
missed error is counted as MISS. A test carrying `//@ known: OWNER:
REASON` (a bug that has an owner, listed in `tests/borrowck/KNOWN.md`) and
getting a different result prints `KNOWN` and is counted as known, without
failing the run; once it passes it prints `FIXED` and fails the run, so the
line gets removed. `import-rustc-tests.py` keeps the known lines when it
rewrites the `rustc_*` tests.

Work files go to `rsc/target/harness/` (ignored by git), a new `run-ID/`
there for each run-pass run: Docker Desktop's bind mount can hide from the
container a file the host removed and made again under the same name. The container's
scratch is `/work/rsc-infra-run` in the volume.

## On the board

`board-run.sh` runs the run-pass corpus on the board from the SD card, as
`/usr/libexec/atrans-tests/run-tests.sh` runs its tests: compile with `rsc
-Z time-passes` (times and peak memory go to its log), run, and compare
the same way (the float comparison is an awk version, to f32 precision).
`pack-board.sh` makes `target/rsc-board.tar`; unpack it in
`/mnt/sd/extras/` and run `/mnt/sd/extras/rsc/tests/board-run.sh
[--milestone M1] [NAME...]`. Scratch is `RSC_TMP`, default
`/mnt/sd/.rsc-tmp`, never `/tmp`. It hasn't been run on the board; it
has been run under qemu-arm with the board's own busybox (sh and awk)
and a fake `rsc` that returns the oracle's programs: 73 PASS, the planted
FAIL and SKIP.

## The board smoke test

`board-smoke.sh` packs `target/board-smoke/`: the board `rsc`, the codegen
link test's `link.o` with `c_helper.c`, the runtime's sources and
`build.sh`, the runtime cases hello, dbg, casts and panics (33 runs), and
an on-board `smoke.sh` in POSIX sh. On the board, in a few seconds, it
checks the driver (version, report, errors, spawn), links `link.o` with
the board's `cc` (exit 42), rebuilds `librsrt.a` with `cc`, and runs each
case: stdout byte for byte against the text between `--- stdout\n` and
`\n--- end` of the case's `.expected` (so a final line without a newline
counts), the exit status, and a panic's `LINE:COL`. No alloc-stress: its
peak is too much for the board's free memory. `--run [HOST]` copies it to
`/mnt/sd/rsc-smoke` over ssh and runs it; board runs are the
coordinator's (rsc/README.md). Off the board it has been run under
qemu-arm with the board's busybox (`EMU=qemu-arm`, and `cc` the board's tcc
under qemu-arm): all PASS, and a planted stdout and panic-location error
each FAIL.

## rustc's borrowck tests

`fetch-rustc-tests.sh` fetches `tests/ui/borrowck` (468 `.rs` files) and
`tests/ui/nll` (370, with subdirectories) at the pinned toolchain's own
commit, `8bab26f4f68e`, so the oracle and the tests agree. A sparse,
blobless, depth-1 fetch into `~/.cache/rsc-infra/rustc-tests/COMMIT`, never
the repository; `--volume` also copies them to `/work/rsc-infra-rustc-tests`.
The classifier (keep what `rsc --parse-only` accepts, then compare) comes
later.
