# Memory

The board has 8 or 16 MiB of PSRAM, 520 KiB of SRAM and 16 MiB of flash.
Linux gets up to 8 MiB of the PSRAM as its RAM and the rest as room for
ATRANS processes, runs its own text in place from flash, and uses the SRAM
for the code that runs most.

## Where things live

### PSRAM

The boot stub maps PSRAM 0–8 MiB at 0x11400000 through ATRANS5 and ATRANS6,
and that is the kernel's RAM (`memory@11400000` in `rp2350.dts`). ATRANS4
and ATRANS7 stay free for the current process's windows
([atrans.md](atrans.md)). Everything is in this RAM: kernel data, slab, page
cache, tmpfs, FDPIC programs' data, and the ATRANS pool.

A 16 MiB chip has 8 MiB more, and the four 4 MiB windows of the PSRAM's
address space are all taken, so the kernel can't map it linearly. It doesn't
need to: it already touches ATRANS blocks only through the process windows
and the untranslated alias at 0x1d000000, which reaches all 16 MiB. So PSRAM
8–16 MiB is the **high pool**, ATRANS blocks only
([below](#the-high-pool)). The stub reports it in
`/chosen/rp2350,psram-high` (device offset, size) when setup says to use it,
and the boot banner shows it.

### SRAM

| Address | Contents |
|---|---|
| 0x20000000–0x2003BFFF | The kernel's hot code (`.sram.text`, about 239 KiB with its veneers), copied from flash at boot |
| 0x2003C000–0x2003DFFF | `sram-text` (mtd0, 8 KiB; 4 KiB with the display on: the MTD stays, so the root is still mtdblock1) |
| 0x2003E000–0x20057FFF | Kernel stacks: thirteen 8 KiB slots (`rp2350-sram.c`) |
| 0x20058000–0x20067FFF | The SRAM text: the shell's hottest code (`busybox-atrans-sram`, 64 KiB) |
| 0x2003D000–0x20067FFF | With the HDMI display on, instead of the stacks and the SRAM text: the display's area (`boot/glass/src/area.rs`, [display.md](display.md)): Linux's text grid and font or a program's framebuffer (up to 150 KiB, over the text), then core 1's DMA list and lines |
| 0x20068000–0x2006BFFF | The I/O area shared with core 1 (`rp2350-io.h`): control blocks, the two network rings, the SD read slots, the flash page buffer and stack |
| 0x2006C000–0x2007FFFF | The boot stub's RAM (80 KiB): its data, core 1's SRAM code, core 1's stack, core 0's stack before Linux |
| 0x20080000–0x20081FFF | SRAM8/9: the console rings |

### Flash

The flash map is in the [README](../README.md#flash-map). The kernel runs
in place (XIP) from 0x10D80000; the root filesystem is a squashfs; the
shared libraries and larger read-only binaries run in place from the xip
romfs at 0x10200000.

## Code placement

Kernel text, the shared libraries and every program's code are fetched
through the same 16 KiB XIP cache as all of PSRAM. At a tight shell loop the
cache hits about 95% of the time, and the misses are about half of the run
time. So what runs most goes where it doesn't miss:

- **The kernel's hot code in SRAM.** The 224 KiB of kernel code that runs
  most (`CONFIG_RP2350_HOT_TEXT`): pipes, the scheduler, the exception
  entry, `memcpy`. A pipe round trip takes a third of the time it takes
  with the kernel all in flash ([performance.md](performance.md)).
- **The rest of SRAM: kernel stacks and the shell's hottest code**
  ([below](#the-free-sram)).
- **`sram-text`.** Before init starts, `overlay-init`
  copies the FDPIC busybox, cut after its last `PT_LOAD`, into the
  `sram-text` MTD as a one-file romfs (`tests/sramload.c`), mounts it at
  `/sram` and binds `/sram/busybox` over `/bin/busybox`. romfs on a RAM MTD
  supports direct mapping on nommu, so ELF-FDPIC maps busybox's text in
  place from SRAM, shared by every process. With the kernel's code there,
  the SRAM left is too small for busybox (388 KiB), so it runs in place
  from the xip romfs instead: it is only PID 1, `getty`, `telnetd` and
  `udhcpc` now, the shell being `busybox-atrans`. The MTD keeps only the
  first 8 KiB of that SRAM now (below).
- **Libraries in place from flash.** `mkxiprom.py` builds a romfs of the
  files in `xiprom.list` (uClibc, `ld-uClibc`, the gpio/i2c/pio libraries,
  `micropython.bin`, a fallback busybox), 64-byte aligned, ELF files cut
  after their last `PT_LOAD`. `overlay-init` mounts it at `/xip` and binds
  each file over its path, if the romfs's stamp matches the root
  filesystem's `/etc/xiprom.stamp`; otherwise the squashfs copies are used.
  It is read through the cached alias: the uncached one is several times
  slower. Text mapped in place costs no RAM.
- **Core 1's hot code** (the SD path, the USB stack, its loop, `mem*`) runs
  from SRAM, with the feature `core1-sram` (the default). The Wi-Fi driver
  stays in flash, except its bus transfers.
- **Kernel data in SRAM** is an option, not the default:
  `SRAM_DATA=1 run-build.sh kernel` sets `CONFIG_RP2350_SRAM_DATA`, which
  links the kernel's `.data`, init data, `.bss` and init stack at 0x20000000
  and doesn't free init memory (SRAM has no `struct page`). It gained about
  3% with the kernel's code all in flash. It takes the SRAM the kernel's hot
  code would use, so it turns `CONFIG_RP2350_HOT_TEXT` off.

`/proc/xipcache` reads the XIP cache's hit and access counters.

### The free SRAM

What the kernel's hot code leaves free below the I/O area (about 168 KiB)
goes, without the HDMI display, to what misses the XIP cache most
(`rp2350-sram.c`, `CONFIG_RP2350_SRAM_STACKS` and
`CONFIG_RP2350_SRAM_UTEXT`). At boot, before the platform devices are made,
the driver takes it from the `sram-text` node and leaves the node (mtd0)
the rest. `/proc/sram` shows it.

- **The SRAM text**, 0x20058000 to the I/O area (64 KiB): one ATRANS
  program at a time may link read-only code there, in a `PT_LOAD` of its
  own ([atrans.md](atrans.md#the-sram-text)). `busybox-atrans-sram` is
  `busybox-atrans` with its hottest functions there (by
  `tools/hot-utext.py`, from `/proc/pcsample` profiles of shell
  workloads), and `overlay-init` binds it over `busybox-atrans` when
  `/proc/sram` says `text ok`. Every process running it runs that code from
  SRAM, shared, outside the XIP cache; the rest of its text is in the text
  window as before.
- **Kernel stacks**, the rest, thirteen 8 KiB slots: the kernel stack of
  a task forked by an ATRANS process (a shell, an ssh session, what they
  run) comes from a free slot, once `S95sram` has written `stacks on` to
  `/proc/sram` at the end of the boot. The daemons started before it would
  keep slots for good, so they don't get any; nor do kernel threads, the
  children of FDPIC processes (init's gettys, telnetd's logins), or
  anything forked while the slots are all taken: those get their stacks
  from the page allocator. A kernel stack is written on every syscall and interrupt, so
  in PSRAM its lines are dirty at every ATRANS switch's cache flush (a
  PSRAM write each) and missing after it. SRAM has no `struct page`:
  `kernel/fork.c` (patched) frees these to the slots and leaves them out of
  `KernelStack`.

With the HDMI display on, the boot stub gives the `sram-text` node only
what is below the display's area, so neither is there: every stack comes
from the page allocator, `/proc/sram` says `text off`, and `overlay-init`
leaves `busybox-atrans` in place (`busybox-atrans-sram` itself would fail to
exec, with ENOEXEC). The kernel's hot code has to end by 0x2003C000 for the
display to fit at all (`build.sh` warns otherwise).

## Anything that grows is ATRANS

An ATRANS process's memory is one block that can be moved and swapped.
FDPIC memory and kernel memory stay where they were put. So shells and
interactive programs are ATRANS: `/bin/sh` and the applets are
`busybox-atrans`, and every login session, telnet, SSH and tmux shell,
`sh -c` and init script runs as ATRANS. FDPIC is left to PID 1
(`overlay-init`, then `init`) and a few small, fixed daemons (`getty`,
`login`, `telnetd`, `udhcpc`).

## The ATRANS pool

`rp2350-atrans-pool.c` sets aside PSRAM at boot for ATRANS blocks, data and
shared text: 5 MiB by default (`atrans_pool=` on the command line; 0 for
none). Kernel and FDPIC allocations never land in it, so every page of the
pool is either free or part of an ATRANS block.

- **Compaction.** Blocks can move, since a process sees only its windows.
  When no gap fits a request but the pool has enough free space, the
  stretch between unmovable blocks that needs the least copying slides
  down, leaving one free run at its top. Unmovable: the current process's
  block and text (except while it grows, forks, execs, swaps in, or lends pool pages), a block whose mmap lock
  is held, and a block still being filled. Nothing sleeps while blocks
  move, and the kernel is uniprocessor and not preemptible, so no task runs
  in a block while it moves.
- **Growth in place.** A block that grows has the blocks around it slid
  away (and may move itself), so it needs only the growth free, not a
  second, bigger block.
- **Elastic.** The pool's free space at its top is lent to the page
  allocator when the kernel side runs short:
  - to a waiting allocation through a shrinker in direct reclaim, when free
    pages are below the high watermark;
  - to an FDPIC `mmap` copy that finds no free run (exactly the run it
    needs);
  - down to `atrans_pool_min=` (2 MiB by default), and only once the page
    cache (the file LRUs) is mostly gone. tmpfs pages are unevictable and
    don't count.

  It grows back into free pages past its end when a block needs them.
  kswapd lends nothing: space lent comes back only if nothing unmovable
  lands right after the pool, and lending to keep kswapd's watermarks would
  leave the pool at its minimum with megabytes free in pieces no block fits.
- **Swap when lending isn't enough.** When the pool has nothing to lend (no
  free space, or none it can gather at its top because a block can't move
  just then), the waiting allocation still comes first: the shrinker swaps
  out the ATRANS process asleep longest to make room
  ([atrans-swap.md](atrans-swap.md)).
- **The kernel's reserve.** Blocks, the pool growing and FDPIC copies take
  free pages only down to the high watermark: the pages between min and
  high are the kernel's, so the pool growing back for a swap-in can't take
  what the shrinker just lent the kernel. Only when swap can't make room
  either does a last try go down to the low watermark.
- **Growth before a second block.** A process that grows first has others
  swapped out to make room for just the growth, in place, before it asks
  for a second, bigger block (old and new at once).
- **Bounded waits.** Waiting for a block (exec, fork, growth) swaps others
  out for 3 s at most, then fails with ENOMEM.
- **Outside the pool.** When the pool can't satisfy a request, the page
  allocator takes it ([atrans.md](atrans.md), "Where blocks come from").

`/proc/atrans` lists the pool's blocks, compactions, moves, the longest
move, and what was lent and taken back. `/proc/atrans-swap` counts the
swap-outs made for the kernel side.

### The high pool

With a 16 MiB chip and **PSRAM past 8 MiB** set to Linux's programs in
setup ([boot-and-io.md](boot-and-io.md); unused by default, and **Find and
test the PSRAM** checks the whole chip first), PSRAM 8–16 MiB is a second
pool (`high pool` in `/proc/atrans`; `atrans_pool_high=0` on the command
line leaves it unused even then).

- **Blocks go there first**, data and shared text, which leaves the
  kernel's RAM to the kernel; then to the pool in the kernel's RAM; then the
  high pool compacted, rather than the other pool growing into the kernel's
  pages. Each pool is compacted on its own; a block grows within its pool,
  or moves to wherever a new block is found.
- **Fixed size.** Nothing else can use that memory, so it neither lends nor
  grows.
- **No kernel address.** A block there has a "kva" of `CONFIG_DRAM_BASE` plus
  its device offset, as every block does, so the windows and the uncached
  alias reach it the same way, but it is never dereferenced. The two places
  that read or write a block through its kernel address go through bounce
  pages there: the shared text loader (a page) and swap I/O (up to 64 KiB,
  taken at swapon).
- **Swap.** A swap-out for the kernel's side (the shrinker, FDPIC copies,
  the low-watermark fallback) picks only processes whose blocks are in the
  kernel's RAM: one in the high pool frees no kernel pages. A block request
  swaps out whichever pool's blocks free the room for the least.
- **Counted.** `MemTotal` includes it (`si_meminfo`, patched), and
  `ATransPool` and `ATransPoolFree` are both pools together.

## Failing the newcomer

Memory pressure should fail the request that caused it, not kill a program
already running:

- An ATRANS block (exec, fork, `brk`, `mmap`) that can't be had after
  compaction, swap and cache drops is ENOMEM for that call. So are an FDPIC
  `mmap` copy, fork's kernel stack, and a tmpfs write.
- If the OOM killer runs anyway, it takes the process whose allocation
  failed (`vm.oom_kill_allocating_task=1`, set by `S02memlimits`; "Out of
  memory (oom_kill_allocating_task)" in the log). Stock 6.12 registers the
  OOM sysctls only with an MMU; `mm/oom_kill.c` is patched to register them
  here.
- It never takes `dropbear`, `telnetd`, `watchd` or the other daemons
  (`S99oomadj`: -1000, and -999 for the ones that start sessions or jobs),
  even when the daemon's own allocation is the one that failed (stock
  exempts only -1000). -999 is reset to 0 at exec, so what those daemons
  start doesn't inherit it (`mm/oom_kill.c`, `fs/exec.c`, patched).
- When it has to choose (the allocating task is one of those daemons, or a
  kernel thread), it takes the process with the most resident memory, as
  with an MMU: its RSS ([below](#what-free-top-and-ps-report)) plus
  `oom_score_adj`. Swap isn't counted, unlike stock: killing a process that
  is swapped out frees no RAM (`mm/oom_kill.c`, patched).
  `/proc/<pid>/oom_score` shows the ranking.

## Bounded tmpfs

`/tmp` is 512 KiB, `/run` and `/dev/shm` 256 KiB, the root overlay 1 MiB. A
big file fails with ENOSPC instead of waking the OOM killer. Without an MMU
there is no `CONFIG_SHMEM`, so tmpfs is ramfs, and ramfs ignores `size=`:
the kernel adds it (`linux/fs/ramfs/rp2350-size.inc`; `df` shows it), and a
ramfs page that can't be had fails the write with ENOMEM.

## Kernel memory

Kernel memory can't move or be swapped, so it is kept small:

- **No BSD ptys**: they made 3000 of the 5000 sysfs nodes.
- **Smaller bio and squashfs reserves.**
- **exec drops the page cache** of what it copied into the process (FDPIC
  and ATRANS).
- **A small printk ring** (`CONFIG_LOG_BUF_SHIFT=13`): the default takes
  about 530 KiB with its descriptor arrays.
- **TCP socket buffers** are capped at 64 KiB (`S02memlimits`).
- **ttys.** A line discipline keeps 1 KiB read and echo buffers instead of
  4 KiB (canonical lines up to 1023 characters): 4 KiB per tty instead of a
  16 KiB order-2 allocation, two per pty pair. And a tty holds at most
  16 KiB that nobody has read yet, against 640 KiB in stock Linux; a program
  writing to a pty whose reader is swapped out would otherwise fill kernel
  memory.
- **FDPIC `mmap` copies** (`do_mmap_private`) that find no free power-of-two
  block take an exact run, the pool's lent space, a cache drop or a
  swap-out (`rp2350_alloc_exact`).

Unreclaimable slab comes to about 1.2 MB.

`/proc/memstat` and `/proc/memmap` (`CONFIG_RP2350_MEMSTAT`,
`linux/mm/rp2350-memstat.inc`) show slab by cache, large kmallocs by
caller and page kinds, and one character per page of RAM.

## What free, top and ps report

The kernel's own figures count the ATRANS pool and swap, so `free`, `top`,
`htop`, `ps` and `pulse` show the truth unchanged.

- **Free memory.** The pool is taken from the page allocator, so its free
  space would count as used. `MemFree` in `/proc/meminfo` and `freeram` from
  `sysinfo()` are the free pages plus the pool's free space, and
  `MemAvailable` adds the pool's free space too (`mm/show_mem.c`, patched).
  Used memory (`MemTotal` minus `MemFree`, `Buffers` and `Cached`) is then
  the kernel, FDPIC programs and ATRANS blocks, each shared text once.
- **Swap.** `SwapTotal` and `SwapFree` (`sysinfo()`'s `totalswap` and
  `freeswap`) are ATRANS swap ([atrans-swap.md](atrans-swap.md)), through
  `si_swapinfo` (`include/linux/swap.h`, patched; `total_swap_pages` stays
  0, so reclaim never tries to swap LRU pages). `/proc/swaps` lists the
  device or file, and `/proc/vmstat`'s `pswpout` and `pswpin` count the pages
  written and read (`CONFIG_VM_EVENT_COUNTERS`).
- **The pool**, at the end of `/proc/meminfo`: `ATransPool` (its size now:
  it lends and grows back), `ATransPoolFree`, `ATransBlocks` (every ATRANS
  block, data and text, in the pool or not) and `ATransText` (the shared
  text blocks).
- **Per process.** Stock nommu keeps no RSS counters; here they are kept,
  and `/proc/<pid>/stat` (VSZ, RSS), `statm`, `status`
  (`VmSize`, `VmHWM`, `VmRSS`, `RssAnon`, `RssFile`, `VmData`, `VmExe`,
  `VmSwap`, in the MMU kernel's format: `fs/proc/rp2350-task.inc`),
  `getrusage()`'s `ru_maxrss` and the OOM killer read them:
  - **An ATRANS process:** its block is `RssAnon`, its shared text
    `RssFile`, and what swap holds of it `VmSwap` (`set_block()` in
    `rp2350-atrans.c`, and the swap code). Swapped out, it has `RssAnon` 0;
    its shared text stays resident while another user is in RAM and is
    evicted once every user of that binary is swapped out (reloaded from
    the executable on swap-in); its VSZ is still its block's size plus its text.
  - **An FDPIC process:** each of its mappings whose pages are RAM, while it
    is mapped: a private writable one as `RssAnon`, a read-only or shared
    file mapping as `RssFile` (`mm/nommu.c`, patched). Text run in place
    from flash or SRAM (busybox, uClibc) costs no RAM and doesn't count.
  - Shared text is in the RSS of every process that shares it, as file
    pages are with an MMU, so adding up RSS counts it more than once; the
    totals above count it once.

## Kernel configuration notes

- `physmap` rounds each window down to a power of two, which suits
  GPIO-banked flash; `apply.sh` patches it to use the exact size when there
  are no address GPIOs, so the 416 KiB `sram-text` MTD isn't cut to 256 KiB.
- romfs needs `CONFIG_MISC_FILESYSTEMS`; without it the config merge drops
  `ROMFS_FS` silently.

## Limitations

- `AnonPages`, `Mapped` and `Committed_AS` in `/proc/meminfo` read 0:
  nommu maps no pages through page tables and does no overcommit
  accounting, which is what keeps them. `ATransBlocks` and `MmapCopy` have
  the user memory.
- An ATRANS process has at most 4 MiB of data, in one contiguous block.
- The kernel's RAM is at most 8 MiB, whatever the chip: PSRAM past that is
  only for ATRANS blocks.
- FDPIC memory and kernel memory fragment the RAM outside the pool, and
  nothing can move them.
