# tinyrust-board: tinyrust on the board

The board binary of [tinyrust](../tinyrust/README.md), the Rust-subset
compiler in the `tinyrust/` submodule. The compiler is the `tinyrust` crate,
built with its `small` and `stack-limit` features. This crate is its port to
rp2350-native-linux: an ATRANS v3 program on raw Linux system calls.

| File | What it is |
|---|---|
| `src/main.rs` | the entry (`_start`), the panic handler and `tinyrust_stack_full` |
| `src/arm.rs` | `ArmSys`, tinyrust's `Sys` on 32-bit Arm EABI system calls |
| `src/heap.rs` | the global allocator, on mmap |
| `src/target.rs` | the target tinyrust compiles for, `thumbv7em-atrans-linux-musleabi` |
| `link-arm.x` | the link script: the two ATRANS windows and `__tinyrust_stack_limit` |
| `build.rs` | links with `link-arm.x`; checks `src/target.rs` against the rustc target spec |
| `build.sh` | builds the binary, prints its text size, runs `check-atrans.py` |
| `pack-board.sh` | the SD card's tinyrust tree, `target/tinyrust-board.tar` |
| `board-run.sh` | tinyrust's run-pass corpus on the board |
| `board-smoke.sh` | a light smoke test of tinyrust's pieces on the board |

## Building

```sh
tinyrust-board/build.sh     # target/thumbv7m-none-eabi/release/tinyrust
```

It runs `cargo build --release --target thumbv7m-none-eabi --bin tinyrust`
on the pinned toolchain (`rust-toolchain.toml`), then prints the text
segment's size against the 768 KiB budget and runs
`atrans/check-atrans.py` on the binary when arm-none-eabi-objdump and
-readelf are on PATH. The binary itself is `no_std` for
`thumbv7m-none-eabi`; the programs it compiles are for
`thumbv7em-atrans-linux-musleabi`.

The crate is its own workspace. Its only path outside its directory is the
`tinyrust` dependency, `../tinyrust`. `rustc-remap.sh`, the rustc wrapper
(`.cargo/config.toml`), keeps local paths out of panic locations, so the
binary is the same in any checkout.

## The target

`src/target.rs` is the `tinyrust::target::Target` the driver gets. Its cfg
values (arch, os, env, vendor, endian, pointer width, family) are those of
`atrans/thumbv7em-atrans-linux-musleabi.json`, rustc's target spec for the
same programs. `build.rs` compares them with `rustc --print cfg` for that
spec and fails on a difference. It finds the spec in this crate's parent
directory, else in `RP2350_LINUX` (tinyrust's `harness/board-port.sh`
builds a copy of the crate elsewhere and sets it); without the spec the
build fails.

Those are all the cfg values tinyrust models. Others rustc gives for the
spec, such as `target_abi = "eabi"`, `panic = "abort"`,
`target_has_atomic` and `target_feature`, are false under tinyrust, so a
program that tests them takes a different branch than in a rustc build.

The link differs from rustc's. tinyrust links with the board's TinyCC,
`/usr/bin/cc`, cc-style: `cc -o OUT OBJ... libstd.a librsrt.a`. Its defaults
give ATRANS v3 programs (static, `atrans-v3.ld`), so the target adds no link
arguments. `TINYRUST_CC` names another cc.

## On the board

`pack-board.sh` makes this tree, to unpack in `/mnt/sd/extras/`:

```
/mnt/sd/extras/tinyrust/tinyrust
/mnt/sd/extras/tinyrust/lib/thumbv7em-atrans-linux-musleabi/std.rmeta
/mnt/sd/extras/tinyrust/lib/thumbv7em-atrans-linux-musleabi/libstd.a
/mnt/sd/extras/tinyrust/lib/thumbv7em-atrans-linux-musleabi/librsrt.a
/mnt/sd/extras/tinyrust/tests/board-run.sh
/mnt/sd/extras/tinyrust/tests/run-pass/...
```

tinyrust finds the target's directory,
`lib/thumbv7em-atrans-linux-musleabi/`, beside itself
(`PREFIX/lib/tinyrust/thumbv7em-atrans-linux-musleabi/` for
`PREFIX/bin/tinyrust`). `TINYRUST_LIB=DIR` names that directory itself:
`DIR/std.rmeta`, with no target subdirectory. When tinyrust can't read its
own path, it uses `/mnt/sd/extras/tinyrust/lib/thumbv7em-atrans-linux-musleabi`.

Scratch files go to `TINYRUST_TMP`, else to `/mnt/sd/.tinyrust-tmp` when
the SD card is mounted, else beside the output, never to `/tmp`, a small
RAM disk.

The stack is 64 KiB (`link-arm.x`). When less than 12 KiB of it is left,
tinyrust stops with an error ("nesting too deep") instead of faulting.

```sh
/mnt/sd/extras/tinyrust/tinyrust /mnt/sd/extras/tinyrust/tests/run-pass/hello.rs -o hello
./hello
```

## Packing and testing

```sh
tinyrust-board/pack-board.sh                # target/tinyrust-board.tar
tinyrust-board/board-smoke.sh               # pack target/board-smoke/
tinyrust-board/board-smoke.sh --run [HOST]  # copy it to /mnt/sd/tinyrust-smoke on HOST and run it
```

`pack-board.sh` builds the board binary and the host `tinyrust`
(`tinyrust/build.sh --host`). The host `tinyrust`, of the same tinyrust
tree, makes `std.rmeta` and `libstd.a` for the board's target spec
(`--target atrans/thumbv7em-atrans-linux-musleabi.json`), so they carry the
binary's build ID and the board's cfg values.
`librsrt.a` is tinyrust's `runtime/librsrt.a`, built in the container
([runtime build](../tinyrust/runtime/README.md#build)).

On the board, `/mnt/sd/extras/tinyrust/tests/board-run.sh [NAME...]`
compiles and runs each run-pass test and compares it with the oracle's
results. `board-smoke.sh` checks the binary's driver, parser and spawn, the
codegen link test's object linked by the board's cc, the runtime rebuilt
with cc and lowered IR programs, in a few seconds.

`TINYRUST_SRC=DIR` points the scripts at another tinyrust tree; the default
is the `tinyrust/` submodule. The board binary is then that tree's
`build.sh --rp2350-linux` (this crate, built against it), and `pack-board.sh`
stops unless it carries the host `tinyrust`'s build ID.
