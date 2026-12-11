# Offset processes: prototype results

**Status: a working prototype on branch `proto/offset-processes`, measured
on the board, 2026-12-11. Not merged.**

This records what the prototype of [offset-processes.md](offset-processes.md)
does, what it costs, and what was learned. In short:

- **It works.** Programs run correctly while the kernel moves, compacts and
  swaps their blocks under them. The test programs ran busybox, Lua,
  CoreMark and a pointer-chasing stress test. They went through thousands
  of moves and hundreds of swap-outs and swap-ins, and every result
  matched the host's.
- **Switching processes is much cheaper.** There is no ATRANS write and no
  XIP cache flush. A pipe round trip takes 56 µs instead of 362 µs, and the
  gap is wider under load.
- **Code is 11–18% bigger, and CPU-bound work is up to about a third
  slower.** The bigger code misses more in the 16 KiB XIP cache. Under load
  the gap stays about the same, and exec-heavy work gets worse.

## What was built

Everything is in `offset/` and in the ATRANS driver
(`linux/drivers/rp2350/rp2350-atrans*.c`).

- **`offset/offset-gcc`** wraps the ATRANS gcc. It reserves r9 with
  `-ffixed-r9` and routes every assembly file through the rewriter
  (`offset/bin/as`). It links with `offset/offset-v3.ld`, then runs
  `offset-postlink.py`, which appends the text-relocation and window table.
- **`offset/offset-rewrite.py`** rewrites gcc's assembly so that only r9 and
  sp ever hold block addresses. Every load and store whose base is not sp
  goes through r9, as `[r9, rX]`. Where that would be bigger, the base
  register is made absolute in place (`add rX, r9`). Accesses through it
  then keep the compiler's own form, and `sub.w rX, rX, r9` turns it back
  into an offset. Where a register is absolute is chosen for each function
  by a minimum cut over its control flow. The cost of each choice is the
  bytes it adds, weighted a little more inside loops. A register can stay
  absolute across branches and labels. It can't stay absolute across calls,
  returns, or labels reached other than by a branch.
- **`offset/lib/memcpy.S`, `memset.S`** are hand-written offset versions
  (musl's `arm/memcpy.S` uses r9). The rewriter passes them through as they
  are, because of their `@ offset-verbatim` line. They list their absolute
  registers in `.offset_abs` themselves.
- **Kernel.** An offset process runs with the QMI windows fixed and r9 set
  to its block. After a move, its saved registers are rebased:
  - sp and r9, always;
  - any register the window table (`.offset_abs`) names at the saved pc;
  - otherwise the registers `ofs_decode` finds. It walks forward from the
    pc and follows branches. For each register, the first event it meets
    says what the register holds:
    - a load or store through it, or a `sub.w rX, rX, r9`: absolute;
    - an `add rX, r9`, an `add.w rX, rY, r9`, or an `adr`: an offset.
  - The walk starts from the saved IT state, because gas can put a branch
    inside an IT block.
- **Checks.**
  - The rewriter runs the kernel's walk on its own output, from every point
    where a register is absolute and live. Wherever the walk wouldn't find
    the register, it keeps it relative there and allocates again.
  - `offset/offset-check.py` checks a linked binary independently. It runs
    a port of `ofs_decode` on the instruction bytes and compares it with a
    dataflow over the disassembly. hello, coremark, lua and busybox all
    check clean: no register the walk misses, none it would wrongly rebase.
- **Test tools.**
  - `offset/build.sh` builds musl, libgcc, the test programs and busybox,
    twice: plain ("ref") and offset ("ofs").
  - `offset/tests/` holds the test and benchmark programs.
  - `offset/tests/board/` holds the board scripts: bench, stress, swap and
    load.
  - The `shake` module parameter of the ATRANS driver keeps moving blocks
    between the two ends of the pool.

## Code size

`.text` in bytes, plain against offset:

| program  | plain   | offset, runs in basic blocks | offset, runs across branches |
|----------|---------|------------------------------|------------------------------|
| busybox  | 397110  | 480848 (+21.1%)              | 468428 (+18.0%)              |
| lua      | 179148  | 213224 (+19.0%)              | 207528 (+15.8%)              |
| coremark | 24312   | 27988 (+15.1%)               | 27068 (+11.3%)               |

The first rewriter, which kept every load and store r9-relative, made
busybox about 30% bigger. What's left now is mostly inherent:
- one 2-byte `add rX, r9` for each pointer loaded from memory or kept
  across a call (612 of them in `lvm.c` alone);
- one 4-byte `sub.w` where an absolute pointer is still live at a use, a
  call or a branch;
- one 6-byte `add.w rT, rB, r9; ldr rT, [rT, #n]` for each single load
  from a pointer that has to stay an offset.

## Speed

Median times on the board, from `offset/tests/board/bench.sh` (CoreMark in
iterations per second). The columns are three stages of the prototype:
1. the first offset build: runs in basic blocks, musl's C memcpy;
2. the same with the assembly memcpy and memset;
3. now: runs across branches.

| test                   | plain    | offset 1 | offset 2 | offset now |
|------------------------|----------|----------|----------|------------|
| ash loop               | 829 ms   | 1359     | 1221     | 1042 (+26%) |
| pipeline (seq\|sed\|grep\|wc) | 326 ms | 602  | 579      | 432 (+32%) |
| md5sum 512 KiB         | 276 ms   | 331      | 329      | 330 (+20%) |
| sort pipeline          | 1826 ms  | 1339     | 1297     | 1823 (0%)  |
| awk                    | 2200 ms  | 3002     | 2978     | 2247 (+2%) |
| lua compute            | 243 ms   | 266      | 266      | 264 (+9%)  |
| lua tables             | 1090 ms  | 1541     | 1420     | 1271 (+17%) |
| exec `true`            | 100 ms   | 132      | 136      | 136 (+36%) |
| CoreMark               | 843 it/s | 764      | 761      | 779 (−8%)  |
| getpid                 | 605 ns   | 630      | —        | 608        |
| pipe round trip        | 362 µs   | 55       | 54       | 56–67      |
| brk 256 KiB            | 5.3 ms   | 5.3      | 5.4      | 5.5        |
| mmap a file, 256 KiB   | 31.9 ms  | 21.1     | 29.3     | 26.9       |
| vfork+exec lua         | 70 ms    | 30       | 53       | 43         |

What the numbers show:
- **The kernel side costs nothing.** With `ofs_mode=0`, the kernel treats an
  offset binary as a plain ATRANS process. The CPU-bound numbers don't
  change, so the slowdown is in the code.
- **The slowdown is the XIP cache.** Code and PSRAM data share one 16 KiB
  cache. Counted over the probe (XIP CTR_HIT and CTR_ACC), the offset ash
  loop misses about 1.8 times as often per unit of work. Every byte the
  rewriter saves is speed. CoreMark's loops still fit, which is why it
  loses least.
- **Zeroing new pages has to be uncached.** The first version zeroed them
  through the cache, which made brk and mmap 3.6 times slower. Zeroing
  through the uncached alias fixed it.
- **The sort pipeline result is unexplained.** In the first two offset
  builds it was 30% faster than plain. Now it is level with plain.

## Under load

`offset/tests/board/load.sh` starts K copies of a job at once and times the
whole batch. It also measures the pipe round trip with K busy loops
running.

| test              | K | plain     | offset    |
|-------------------|---|-----------|-----------|
| ash loop (1000)   | 1 | 481 ms    | 642 (+33%)  |
|                   | 2 | 890       | 1270 (+43%) |
|                   | 4 | 1673      | 2279 (+36%) |
|                   | 8 | 3248      | 4359 (+34%) |
| pipeline          | 1 | 276       | 480 (+74%)  |
|                   | 2 | 438       | 700 (+60%)  |
|                   | 4 | 779       | 1224 (+57%) |
|                   | 8 | 1474      | 3525 (+139%) |
| pipe round trip   | 0 spinners | 362 µs  | 56 µs  |
|                   | 2 spinners | 1166 µs | 171 µs |
|                   | 4 spinners | 1861 µs | 478 µs |

What this shows:
- **Latency under load is much better.** Waking a process costs less when
  no flush is due. The pipe round trip is 4 to 7 times faster with busy
  loops competing.
- **CPU-bound throughput gains nothing.** Both builds scale the same
  way: 8 copies take about 6.8 times as long as one. A switch at the end
  of a timeslice is too rare for the flush to matter. The code-size
  penalty stays about a third.
- **Exec-heavy work under load is worse.** An offset exec is slower: it
  loads the text-relocation and window table, relocates the text and
  copies `.rodata` into the block. Each process also takes more memory,
  because `.rodata` is copied (31 KiB for lua, 85 KiB for busybox) and
  the text is bigger. With 8 pipelines at once, memory ran out: the pool
  refused 1699 allocations, and texts were evicted and read again from
  the SD card 309 times.
- **Memory runs out sooner.** Two Lua table jobs ran in plain but not in
  offset ("not enough memory"). Plain failed from four jobs on. The
  lua-table-under-load numbers are left out for that reason.

Caveats:
- Each test ran once, ref then offset, on one board.
- The load test pushed both builds into memory pressure, so its pipeline
  numbers measure the pool and the SD card as much as the code.

## Correctness

These all ran on the board with kernel #9:
- **Stress** (`offset/tests/board/stress.sh 400`): two movetests, Lua
  sorting tables of strings, CoreMark and a busybox md5 pipeline. The pool
  was shaken every 20 ms the whole time: 1452 moves. The register fixes
  used the window table 24 times and the decoder 59 times. All results
  were correct.
- **Swap** (`swaptest.sh 150`): processes were stopped, swapped out,
  shaken and continued, 150 rounds. That made 456 swap-outs and 451
  swap-ins. All results were correct.
- **memcpy and memset** (`offset/tests/memtest.c`): every size up to 300,
  then larger sizes, at every source and destination alignment, with guard
  bytes. No errors.

## Bugs found on the way

- **busybox had no absolute windows at all.** busybox links with
  `--gc-sections`, and nothing refers to `.offset_abs`, so it was dropped.
  A busybox process moved inside an ldrex/strex or stack-switch sequence
  would have been corrupted. The linker script now keeps it
  (`KEEP (*(.offset_abs))`).
- **A branch inside an IT block.** gas made `ite eq; cmpeq; bne` out of a
  `cmpeq` and a `bne`. The `bne` is then encoded as an unconditional `b`.
  A walk starting at the `cmpeq` would have taken the `b` and missed the
  fall-through, where r4 is used. `ofs_decode` now starts from the IT state
  in the saved xPSR.
- **Zeroing new pages through the cache** made brk and mmap 3.6 times
  slower. They are now zeroed through the uncached alias, after the cached
  lines are dropped.
- **Macro bodies.** An early restructure left macro-body instructions
  unrewritten. libgcc's `__aeabi_uldivmod` kept a `sub.w ip, sp, #8`, and
  Lua crashed at a doubled address.

## Assessment

For:
- Switching processes needs no ATRANS write and no XIP flush. Pipes,
  wake-ups and interactive latency improve by several times, and more
  under load.
- No window limits: a process is a block plus r9.
- Moving, compacting and swapping are a copy and a register fix. They work
  while the program runs.
- It needs no address-translation hardware, only an MPU.

Against:
- Text is 11–18% bigger, and on this chip that means XIP cache misses.
  CPU-bound work is up to a third slower, and the gap doesn't close under
  load.
- Each process needs more RAM (`.rodata` copied), and exec is slower.
- It depends on subtle invariants between the rewriter and the kernel's
  decoder. Breaking one corrupts a process only if it is moved at the
  wrong instruction. Three such bugs turned up in one day. The two
  checkers are necessary, not optional.
- Every assembly file has to be rewritten, including musl, libgcc and
  inline asm. musl's memcpy needed a hand-written version. The libgcc
  unwinder can't be rewritten, so offset programs have no C++ or Rust
  exceptions. Rust, and anything built with LLVM's integrated assembler,
  bypasses the rewriter altogether.
- Debugging is harder: pointers are offsets everywhere.

Verdict: the mechanism is sound, but an assembly rewriter isn't the way to
ship it. A compiler pass (GCC or LLVM) that generated r9-relative code and
emitted the register-state table would allocate better and cover Rust. It
would also remove most of the pattern matching. If it goes further, offset
builds should be opt-in for programs that are mostly processes talking to
each other: shells, daemons, X clients. CPU-bound programs would stay
plain ATRANS.

## Reproducing

In the build container:

    OFS_VARIANTS="ref ofs" bash /native/offset/build.sh lib progs
    python3 /native/offset/offset-check.py /work/offset/out/ofs/busybox /native/offset/offset-rewrite.py

The kernel is built with `NATIVE_TAG=ofs /native/build.sh kernel` and
flashed with probe-rs at 0x10D80000. Copy `/work/offset/out/{ref,ofs}` to
`/mnt/sd/ofs` on the board, along with `tmr` (built from
`offset/tests/tmr.c`). Then run the scripts in `offset/tests/board/`.
`/proc/atrans` shows the moves, the register fixes and the walks cut
short.
