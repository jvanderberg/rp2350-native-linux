# Swapping ATRANS processes

nommu Linux has no swap: `CONFIG_SWAP` needs page tables. But an ATRANS
process ([atrans.md](atrans.md)) lives in one PSRAM block, and its window
addresses never change. So the whole block can go to disk while the process
sleeps and come back at another physical address when it wakes, the way
classic Unix swapped whole processes.

`linux/drivers/rp2350/rp2350-atrans-swap.c` does this. The rest of the
kernel needs only a few hooks: at the end of `schedule()`, on the way back to
user mode, and in the user-access checks. On the board, the swap device is
the SD card's second partition (`/dev/mmcblk0p2`), or a swap file on its FAT.
A process keeps its copy in swap after it comes back, so the next swap-out
writes only the pages that changed. Without a card, processes can be kept
LZ4-compressed in memory instead.

## Using it

```sh
atrans-mkswap /dev/mmcblk0p2          # once: a Linux swap signature (busybox has no mkswap on nommu)
echo /dev/mmcblk0p2 > /proc/atrans-swap
cat /proc/atrans-swap                 # statistics and the swapped-out processes
echo out 123 > /proc/atrans-swap      # swap out process 123 now (EBUSY if it isn't idle)
echo off > /proc/atrans-swap          # swap everything back in, then stop (EBUSY if it doesn't fit)
echo off force > /proc/atrans-swap    # the same, but kill what doesn't fit
echo low 1536 > /proc/atrans-swap     # background swap-out below 1536 KiB free (0: off)
echo age 10 > /proc/atrans-swap       # ...of processes asleep at least 10 s
echo z 1536 > /proc/atrans-swap       # compressed tier: up to 1536 KiB of images (0: off)
echo verify 1 > /proc/atrans-swap     # testing: check each page read back against its hash
```

- **Swap space** is a block device or a regular file with a Linux swap
  signature, the same format as `mkswap`, so a partition made with `mkswap`
  on a PC works. Page 0 is the header, and slots are pages 1 to `last_page`.
- **A file** (for example `/mnt/sd/atrans.swp` on the SD card's FAT) is
  mapped to device sectors once, with `bmap`, as `swapon` does. After that
  the I/O goes straight to the device, bypassing the filesystem. The file is
  marked `S_SWAPFILE`, so it can't be written or truncated while in use. It
  must have no holes. The board makes `/mnt/sd/atrans.swp` itself (below);
  by hand, `dd if=/dev/zero of=FILE bs=64k count=1024` (64 MiB) and
  `atrans-mkswap FILE`. Don't use `bs=1M`: dd then needs a 1 MiB buffer in
  one piece, which fragmented memory rarely has.
- **At boot,** `/etc/init.d/S04atransswap` runs `atrans-swapon`, and so does
  `S03sd` when a card goes in. `atrans-swapon` takes the first block device
  with a swap signature, or else `/mnt/sd/atrans.swp`, and does nothing if
  swap is already on. On a card with neither (and 80 MiB free) it makes
  `/mnt/sd/atrans.swp` in the background: 64 MiB of zeros, 1 MiB at a time,
  each synced, as `atrans.swp.new`, renamed when whole, then
  `atrans-mkswap` and swap on, about 30 s after the card is mounted. A file
  `/mnt/sd/atrans.swp.off` keeps a card without one. `S04atransswap` sets
  `age 10` and `low 1536` first, whether or not swap is on yet: with less
  than 1.5 MiB free (free pages plus the pool's free space), a process
  asleep for 10 s goes to the card, one a second. When the card comes out,
  `S03sd` writes `off`.
- **Without `low`,** processes are swapped out only when a block can't be
  found, or when the kernel side is short of memory (below).

`free` and `top` show it as swap (`SwapTotal`, `SwapFree`; `/proc/swaps`
lists the device or file). A swapped-out process keeps its VSZ in `ps`; its
RSS drops to its shared text, which stays resident, and `VmSwap` in
`/proc/<pid>/status` is what swap holds of it ([memory.md](memory.md#what-free-top-and-ps-report)).
`/proc/<pid>/maps` shows `[swapped out]`. Killing it with SIGKILL gives its
slots back.

## How it works

### When, and who

- **On demand.** `block_alloc()` in rp2350-atrans.c serves exec, fork,
  growth and swap-in. When the pool, the page allocator and dropping the
  clean caches all fail, it calls `rp2350_atrans_swap_reclaim()`, which
  swaps out the processes in the way (next section), and retries while that
  succeeds. A waiting exec, fork or growth gives up with `ENOMEM` after
  about 3 s.
- **For the kernel side.** When a kernel or FDPIC allocation is short of
  memory and the ATRANS pool has no free space to lend, the pool's shrinker
  swaps out the process asleep longest, so its room can be lent
  ([memory.md](memory.md)). An idle session goes to the card instead of the
  OOM killer taking something.
- **In the background,** below the `low` threshold (above).
- **Victims** are ATRANS processes none of whose tasks is current or inside
  swap code. Each of their tasks must be off the CPU in a way that resumes
  through the swap-in hook: blocked, stopped, or preempted. A task that has
  never run starts in `ret_from_fork` instead, so its process is ruled out.
- **Order:** stopped processes first, then blocked ones, then runnable ones
  that weren't swapped in during the last second (so runnable processes
  don't just take turns). Within each group, the one that ran least
  recently (`se.exec_start`) goes first.
- **Not one about to wake,** if there is another way. A process asleep on a
  timer (nanosleep, poll or select with a timeout, a timed futex wait) that
  fires before its swap-out and swap-in could be done, about 0.8 ms per KiB
  of its block and at least 50 ms, ranks after the other blocked processes.
  The swapper finds those timers in the hrtimer queues, by their function
  (`hrtimer_wakeup`, static in hrtimer.c, whose address a sleeper
  initialised in the driver gives). When making room for a block, it first
  tries without them, and only if that frees nothing tries again with them.
  The background worker never takes them. In the soak, a third of the
  swap-outs were cancelled because the victim woke during the write; this
  rule cut how late the timed wake-ups were from 610 ms to 400 ms on
  average (`others chosen over ones waking soon` in `/proc/atrans-swap`).
- **Never chosen:** a process in the middle of fork, exec or growth, or
  swapping itself in. A task waiting for swap carries `TIF_ATRANS_SWAP`. A
  task allocating a block in its own fork or growth carries
  `TIF_ATRANS_ALLOC`: once the allocation returns, it copies straight from
  its window, which must still be there. (Without that flag, another task's
  reclaim could pick the forking process while it slept in `block_alloc`.
  An SD swap-out is usually cancelled when the process wakes, but a
  compressed one commits at once, and `fork` then copied from an empty
  window, a kernel BusFault the soak found.) Fork sets it from the moment
  it checks that the parent is resident until the copy is made, since
  `dup_mmap` has let go of the mmap lock by then. Growth holds the mmap
  lock throughout, which the swapper only ever trylocks. A process blocked
  while it holds its own mmap lock is skipped for the same reason.
- **A new task** of an ATRANS process (fork, a thread, vfork) starts with
  `TIF_NOTIFY_RESUME` set. Its process may be swapped out while `clone`
  sleeps, before the new task is on the thread list where swap-out would
  flag it, so it checks on its first way to user mode.
- **A task inside a bio submission is fine.** One preempted at the
  `cond_resched()` in `mtd_queue_rq`, reading the root filesystem, swaps in
  only when it touches user memory or returns to user mode, never from
  inside the submission. (A swap-in from there would queue its reads on the
  task's own `bio_list`, behind the submission it hasn't finished, and wait
  on them for ever while holding `swap_lock`.) As a safety net, the swap-in
  kills a process that tries it from inside a submission anyway, with a
  warning, instead of hanging.
- **Not retried at once:** a process whose swap-out was just cancelled (it
  woke during the write) isn't tried again by the shrinker or the background
  worker for 2 s. It is awake, so a second write would be cancelled too.

### Making room for a contiguous block

What `block_alloc` needs is one physically contiguous run, not just free
memory. So the swapper doesn't simply evict the oldest sleeper:

1. It classifies every page of the zone as free (a free buddy block), part
   of an idle ATRANS process's block (a candidate), or pinned. Pinned means
   kernel memory, page cache, FDPIC programs, shared text, or running
   processes.
2. It slides a window of the requested size over the zone, keeps only
   windows without a pinned page, and picks the one whose candidates have
   the fewest pages between them.
3. It also prices the pool's way: compaction makes any free space in the
   pool usable, so swapping out pool blocks until the pool has enough free
   space in all also works. The cheaper of the two wins.
4. It swaps exactly those candidates out (`targeted` in
   `/proc/atrans-swap`).

If neither way exists, swapping can't help and `block_alloc` gets ENOMEM at
once, instead of evicting everything in turn. If the window is already free
but a watermark refused it, the process that ran least recently goes
instead, to free memory elsewhere.

### Swap-out

1. Take the mmap lock (trylock) and check again that the process is idle.
2. Collect what it uses, by the same rule as fork: the stack from the page
   holding sp (all of it if several tasks share the mm), the image up to
   `brk`, and the mapped runs. Shared text stays resident.
3. Decide which pages to write (the swap cache, below). New pages get one
   contiguous run of slots if there is one, so the SD card gets long
   sequential writes; otherwise they get runs as they come. Pages to write
   whose slots follow each other go in one bio even when the pages don't
   (a zero page between them, say): the card charges per command, about
   1.3 ms for a single page against 1.0 ms per page in a long run.
4. Set the state to OUT. Write back the window's cache lines, but leave the
   window pointing at the block (see "Races and locks"). Write the pages with
   bios over the block's own `struct page`s, up to 1 MiB per bio, all in
   flight at once.
5. Clean and invalidate the XIP cache. If nothing cancelled the swap-out,
   set `atrans_kva = atrans_size = 0`, empty the window if it shows the
   block, and free the block.

If the device has no room for the pages, the compressed tier (if on) takes
the process instead.

### The swap cache: writing only what changed

A process keeps its slots after it is swapped back in. For each page of its
window it keeps the slot, an xxh64 hash of what the slot holds, and an "ok"
bit (`struct rp2350_atrans_keep`). The next swap-out hashes every page in
use and writes only those whose hash differs (or that have no valid slot),
each back into its own slot. Unchanged pages are already on the card.

- **Swap-in costs nothing extra:** it reads the slots as before, and leaves
  them allocated.
- **Hashing** runs at about 14 MB/s, against the card's 2 to 3 MB/s, so it
  pays as soon as about a fifth of the pages are unchanged. In the soak,
  half were.
- **A cancelled or failed write** leaves the dirty pages' ok bits clear: the
  process ran on, and a slot may be half written. They are written in full
  next time.
- **Zero pages** are neither written nor read. A page whose hash is that of
  a page of zeros (and which then compares as zeros) gets a "zero" bit, and
  swap-in clears it instead of reading it. Such a page still keeps its slot,
  so the slots stay in the order of the pages: freeing them scattered the
  slots of pages that later stopped being zero, and the I/O that followed
  was a quarter slower per page, more than skipping the zeros saved. In the
  compressible soak (a fifth of the pages zero), this took a swap-out from
  102 to 93 ms and a swap-in from 130 to 113 ms on average.
- **Pages the process no longer uses** (heap shrunk, a run unmapped) give
  their slots back at the next swap-out.
- **When slots run out,** the swapper drops the kept copies of resident
  processes (`kept copies dropped` in `/proc/atrans-swap`), then retries.
  A resident process's copy is only an optimisation.
- `/proc/atrans-swap` shows `KiB unchanged (not written)` and the time spent
  hashing. `verify 1` makes every swap-in check each page against its kept
  hash and log a `VERIFY` line on a mismatch. That is a testing aid, which
  costs a hash per page read.

### The compressed tier

`echo z KIB > /proc/atrans-swap` turns it on. A process is compressed a page
at a time into the front of its own block, which is then cut down to what
that took. No I/O is needed, and no memory either: the image is made in
place, at the moment memory is short. It comes back decompressed into a new
block.

- **Format:** LZ4 block format, one page per block, decompressed by the
  kernel's `LZ4_decompress_safe`. The compressor is a small one in
  rp2350-atrans-swap.c (`z_compress`) with a 2 KiB table. The kernel's
  `LZ4_compress_default` clears a 16 KiB table per call, which fills the
  16 KiB XIP cache once per page: 2.5 MB/s on the board, against 8.5 MB/s
  for `z_compress`. Its output is within about 1% of LZ4's size. Zero
  pages cost nothing; pages that don't shrink are stored as they are.
- **In place:** page j's output always lands at or below page j's own
  offset, so nothing not yet read is overwritten. If, after 16 pages, the
  image is above 3/4 of the input, or over the budget, the pages are put
  back (decompressed backwards) and the process goes elsewhere (`didn't
  compress enough`). Nothing sleeps from the idle check to the commit, so no
  task of the victim runs on a half-compressed block.
- **Images are pool blocks** owned by their process, and the pool's
  compaction moves them like any other block (`images moved`).
- **Used only without a swap device, or when the device is full.** It costs
  CPU on core 0: about 60 ms, not preemptible, to compress 500 KiB. The
  card's I/O runs on core 1 ([boot-and-io.md](boot-and-io.md)), so the CPU
  is free meanwhile. With the same compressible load (`swapload 12 300 512
  z`), compressed-first made timed wake-ups 3.3 s late on average, against
  0.5 s with the card alone.
- **A failure costs as much as a success,** and the same again to put the
  pages back. So before compressing, 8 pages spread over the process are
  compressed to estimate the image; if that can't fit in the budget, it
  isn't tried. And a process that didn't fit isn't tried again until it has
  run (its data, so its image, is the same; `not tried again`). Without
  both, in the soak with no card, failures took 58 s of CPU in 300 s, more
  than the successes; with them, 3 s.
- **Without a card**, `swapload 12 300 512 z` with `z 1536` passes: about
  1,200 swap-outs of 430 MB, with no wrong word and nothing killed. That
  load needs about 5 MB on an 8 MiB board, so wake-ups are 3 s late on
  average.

### Swap-in: on first access

A swapped-out process comes back when it first needs its memory, like a page
fault with an MMU, but for the whole process:

- **A user access in a syscall.** `access_ok()`, the unchecked accessors'
  check (`rp2350_atrans_gone`) and `TASK_SIZE_MAX` for string copies call
  `rp2350_atrans_swap_self(ATRANS_SWIN_UACCESS)` first. A `read()` that
  slept while its process went out comes back here, before it copies the
  data.
- **Its own mmap hooks** (brk, mmap, munmap, fork), with the mmap lock held
  (`ATRANS_SWIN_LOCKED`).
- **The way back to user mode.** Swap-out sets `TIF_NOTIFY_RESUME` on each
  of the victim's tasks, and `resume_user_mode_work()` (patched by
  `apply.sh`) calls `rp2350_atrans_swap_user()`. The exception return
  writes a frame below the user sp, so the block must be back by then.

Each of these:

1. allocates a block (which may swap others out),
2. reads the pages back,
3. cleans the cache,
4. calls `set_block()` and `ensure_loaded()`,

in the task's own context, where it may sleep.

The hook at the end of `schedule()` (and of `cond_resched()`) no longer
swaps in. A task wakes there holding whatever it slept with: a
superblock's `s_umount`, a bio submission in progress, and so on. A swap-in
from there allocates, reclaims and does I/O, which can deadlock on those.
The hook now does only what costs nothing: it reloads the window if needed
(below), and cancels a swap-out of the task's own process that is still in
flight.

`switch_mm` to a swapped-out process empties the window, so the previous
process's block isn't exposed.

**When there is no room** even after `block_alloc` has swapped out every
idle process in the way, the task waits in 100 ms steps, with `swap_lock`
released, for others to exit or go idle. How long depends on who asks: on
the way to user mode it waits as long as it takes (killable); in a syscall,
up to 10 s, then it is killed; in its mmap hooks, 3 s, then the call fails
with ENOMEM and the process stays safely in swap. It logs one line when it
starts waiting:

```
rp2350-atrans-swap: swaptest[151] waits for a 512 KiB block (1748 KiB free)
```

When it is killed, there is a log line, and it exits without its memory:

```
rp2350-atrans-swap: swaptest[164] (336 KiB in swap) killed: no room to swap it back in (1688 KiB free, swap 500 of 508 KiB used)
```

It isn't left waiting forever because it may hold locks other processes
need: whatever it was sleeping in when it was swapped out, it still is. A
read error kills it at once the same way (`swap read error`).

**The window check.** The hook also reloads current's window whenever the
window doesn't show current's block (`window reloads` in
`/proc/atrans-swap`). `switch_mm` already repoints the window when a task
comes back to an mm a kernel thread borrowed ([atrans.md](atrans.md)); the
check is a second line of defence against a block moved by the pool's
shrinker (from kswapd) or unloaded by a cancelled background swap-out.

### Races and locks

- **A victim that wakes during its own swap-out doesn't wait.** The hook
  sees state OUT, marks it CANCEL and goes on running in its block, which is
  still intact. The swapper throws its copy away when the I/O ends. The
  victim might hold a lock the I/O needs, so waiting could deadlock. This is
  why the window stays mapped during the I/O.
- **`swap_lock` (a mutex) serialises all swapping and the slot map.** It can
  be taken while an mmap lock is held (growth, `/proc` readers), so code
  holding it only ever trylocks mmap locks.
- **The kernel side waits for the swap lock, briefly.** A swap-in or
  swap-out holds it across its card I/O. The pool's shrinker, swapping out
  for a waiting allocation, polls for it for up to 400 ms rather than giving
  up at once, and then only trylocks for a second, so one stall stays one
  stall and it can't deadlock on a lock it holds itself.
- **`TIF_ATRANS_SWAP` marks a task inside swap code.** The hook ignores the
  sleeps such a task makes, so nothing recurses, and its process is never a
  victim.
- **The SD driver** (`rp2350-sd.c`) suits this: blk-mq, completion in the
  IRQ, and nothing held across the wait.
- **A written block's CRC is of the bytes that went out.** A cancelled
  victim runs and writes its memory while the I/O is still sending it, so
  core 1 computes each block's CRC16 as it sends it
  ([boot-and-io.md](boot-and-io.md)). The swapper discards that copy anyway;
  the CRC just has to match, or the card refuses the block.

### Kernel access to a swapped-out process

- `/proc/<pid>/cmdline`, `environ` and `mem` reads (`access_remote_vm`) read
  the pages straight from swap, so `ps` doesn't bring processes back in.
  Writes fail.
- `access_ok()` swaps the process back in first (above). If that can't
  happen (it is being killed, or the caller can't sleep), it fails: the
  block size is 0.
- Signals are delivered by the process itself, after it has come back on
  its way to user mode.
- **Futex ops** run with page faults disabled, where a swap-in can't
  sleep, so on a swapped-out process they fail. Futex then calls
  `fault_in_user_writeable()` and retries; on nommu that is a `BUG()`
  (`fixup_user_fault`), so `apply.sh` makes it swap the process back in
  instead (`rp2350_atrans_fault_in`). A PI futex waiter swapped out while
  asleep on the rt_mutex takes this path when it takes the lock over.
- **Drivers that check the block themselves** under the mmap lock (the
  HDMI console's present ioctl) swap in first while they hold it.
- **When swap-in is impossible** (a read error, or no room after about 3 s),
  the process is marked DEAD, its slots are freed, and every task of it gets
  SIGKILL, with a log line. It exits without its memory, and every user
  access on the exit path fails `access_ok` cleanly. It never runs on
  garbage.

### swapoff and card removal

`echo off` first swaps every swapped-out process back in (`swapped in by
swapoff` in `/proc/atrans-swap`). No new swap-outs start meanwhile. swapoff
can't load another process's window, so a process brought back this way is
in state LOAD, and its own hook loads its window when it next runs. Then:

- **Everything is back in:** swap stops, and the file or device is released.
- **Some don't fit:** swap stays on, those processes stay safely in swap,
  and the write fails with EBUSY:

  ```
  rp2350-atrans-swap: swapoff refused: 1 swapped-out processes don't fit back in memory ("off force" kills them)
  ```

- **`off force`** kills the ones that don't fit, with a log line each, and
  stops:

  ```
  rp2350-atrans-swap: swaptest[123] (336 KiB in swap) killed: swapoff force, and no room for it (1752 KiB free, swap 336 of 508 KiB used)
  ```

- **A process whose data can't be read back** is killed in every case
  (`swapoff, and its data can't be read back`).

**Card removal.** When the card comes out, `S03sd` writes `off`. The SD
driver has set the disk's capacity to 0 by then, so swapoff treats it as
`off force`. Every read then fails, so each swapped-out process is killed
with `swapoff, and its data can't be read back` (or `swapoff with the device
gone, and no room for it` if memory is short). A swapped-out process that
wakes before the `off` arrives gets the read error itself and is killed
(`swap read error`). Either way, nothing comes back with garbage.

### Cache rules

The swap I/O goes through the block's kernel address, which nothing else
uses for a live block. A block in the high pool has none: its I/O goes
through a bounce buffer (up to 64 KiB, taken at swapon) and the uncached
alias ([memory.md](memory.md#the-high-pool)). Window lines are written back before a swap-out reads
the block. After any swap I/O the whole XIP cache is cleaned and
invalidated, so no kernel-address lines for a process block outlive the
I/O. That keeps the cache invariant in [atrans.md](atrans.md).

## Cost

On the SD card, swap-out and swap-in each run at about 3.1 MB/s, so about
330 ms per MiB ([performance.md](performance.md)). A process holding 256 KiB
comes back in well under a second. The swap cache halves what is written in
the soak: a swap-out took 117 ms on average, against 156 ms before.

What the card charges, measured on pimo by reading slots in different
shapes:

| I/O | per page |
|---|---|
| one bio of many pages | 1.0 ms |
| runs of 8 pages, in flight or one at a time | 1.02 ms |
| single pages, one at a time | 1.3 ms |
| single pages, all in flight | 1.4 ms |

So what counts is the number of commands, not whether they overlap: the
driver serves one at a time. Clearing a page through the uncached alias
takes 0.08 ms, and hashing one 0.23 ms when it isn't cached.

`swapload 12 300 512 z` with the card, each change added in turn, each run
after a fresh boot:

| | timed wake-ups late, avg | swap-out avg | swap-in avg |
|---|---|---|---|
| swap cache | 558 ms | 102 ms | 130 ms |
| + zero pages not written | 610 ms | 93 ms | 113 ms |
| + not one about to wake | 398 ms | 83 ms | 100 ms |

All three passed, with no wrong word. A third of the swap-outs are still
cancelled by the victim waking during the write. The timers can't
predict a wake-up by a pipe or a signal, and swapload's workers sleep in
pipe reads too.

The compressed tier compresses at about 8.5 MB/s and decompresses at about
9.4 MB/s, all of it on core 0.

A PSRAM-backed device works too, for testing without a card: a DTB with
`memory` at 6 MiB instead of 8, `phram` over the top 2 MiB
(`echo swap,0x11a00000,0x200000 > /sys/module/phram/parameters/phram`) and
`mtdblock` on top. It needs `CONFIG_MTD_PHRAM=y` and a read-write
`CONFIG_MTD_BLOCK=y`, which the committed fragments don't set. It runs at
about 6.9 MB/s each way.

## Testing

`swaptest` (`tests/swaptest.c`, in the image):

```sh
swaptest [N [KIB [ROUNDS]]]   # default 4 children, 512 KiB, 3 rounds
swaptest hold KIB SECONDS     # hold KIB KiB of pattern, sleep, check
swaptest wake KIB SECONDS MS  # hold it, waking every MS ms
swaptest pipes KIB            # fill pipes nobody reads
```

- `swaptest N KIB ROUNDS` forks N children. Each grows its heap by KIB KiB,
  maps 64 KiB and puts 8 KiB of pattern on its stack, fills all of that with
  a pattern of its own, and sleeps in `read()`.
- The parent wakes the children in turn. Each child checks every word,
  writes the next generation and goes back to sleep. The parent also reads
  `/proc/<pid>/cmdline` of the sleeping children.
- `swaptest wake` exercises a swap-out cancelled by its victim waking, and
  the window reload after it.

`swapload` (`tests/swapload.c`, in the image) is the soak:

```sh
swapload [PROCS [SECONDS [KIB [z]]]]   # default 12 processes, 120 s, 512 KiB
```

It forks workers that together hold far more than fits, so swap is busy the
whole time. Each sleeps (plainly, at the bottom of a deep recursion, or in a
pipe read), then checks every word it owns and does one of: rewrite, grow or
shrink its heap, mmap or munmap, fork a child that checks the copy, or exec
a child that holds memory. It reports how late the timed wake-ups were, and
counts any wrong word, failed child or killed process as a failure. `z`
makes the patterns compressible (and a fifth of the pages zero), for the
compressed tier. `swapload 12 300 512` passes on pimo with the card, and
`swapload 12 300 512 z` with the card, with `z 1536`, and with `z 1536`
and no card.

`sigxpsr ipsr` and `sigxpsr arm` (`tests/sigxpsr.c`) check that a signal
handler rewriting its saved xPSR doesn't wedge the board, and `sigxpsr
poke` that a tracer setting it with `PTRACE_POKEUSR` doesn't either (next
section).

## Tried and rejected

**A lazy stack.** The idea: swap a process in without its stack, and fault
the stack in when touched, using the M33's stack limit register (PSPLIM). It
was measured on the board with a test program and a kernel experiment.

- An instruction that moves sp below PSPLIM faults precisely (STKOF), with
  the PC on the instruction and sp unchanged, so it is restartable.
- But an interrupt taken while sp is near the limit faults while stacking
  the frame. The core then leaves PSP at the limit and writes only the PC
  and xPSR words of the frame. r0-r3 and r12 are still in registers, but
  LR is lost, at every offset tried. The process can't be resumed, so a
  lazy stack would kill processes at random.

The experiment did find a real bug. A signal handler can rewrite the saved
xPSR, and stock `valid_user_regs()` on v7-M checks nothing in it. An
exception number in it makes the exception return fail (INVPC) and retry,
about 400,000 times a second, in a non-preemptible kernel: one user program
wedged the board. `rp2350_atrans_user_regs_ok()` now keeps only the flags,
IT and GE bits and forces the Thumb bit, and `sigxpsr` tests it.
`PTRACE_POKEUSR` went round it: stock `put_user_reg()` checks a copy and
then stored the raw value, so `apply.sh` makes it store the checked copy.

**Lazy swap-in by span.** The idea: bring back only the stack at first,
fence the rest off with the MPU, and read it in when touched. Any fence has
the same hazard as the lazy stack: an interrupt arriving while sp points
into a fenced span (a thread library switching stacks, say) loses the
frame. And measured, it would gain nothing. A kernel probe (since removed)
let a swapped-in process's MPU region end at its stack, and timed the first
access past it, from user mode or from the kernel. Over 119 swap-ins of
idle `sh` and `dropbear` sessions, ssh commands and a shell loop, every
process touched the rest within 10 ms: 110 within 100 µs, 117 within 1 ms.
None was swapped out again first. C programs reach `.data`, `.bss` and the
heap at once, and the kernel's own user accesses (a `read()` filling its
buffer) do too. A swap-in took 9 ms on average, so reading the rest later
would only add a fault.

**Pre-cleaning.** The idea: while memory is getting short, write the
changed pages of processes that have slept a while to their kept slots
in the background, 128 KiB per pass, while they stay resident. Then,
when one is picked as a victim, its swap-out finds nothing changed and
only hashes. It did what it was meant to do, but nobody waited less:

- **Five idle 512 KiB holders, then a burst that forces them out.** With
  pre-cleaning, the burst's swap-outs wrote 52 KiB in 20 ms; without it,
  1,292 KiB in 403 ms. But the burst took 1.86 s against 1.78 s: the
  400 ms of writing it saved didn't make it any shorter.
- **In the soak** the card is never idle, so there was no time to pre-clean
  in: 14 passes in 300 s.

It also held `swap_lock` for each pass, a write that an allocation could
end up waiting behind. It was removed.

## Limitations

- One swap area at a time, and no priorities.
- A process goes whole or not at all: no swap-out of a single thread's
  stack.
- FDPIC processes (PID 1 and the small daemons) can't be swapped: they live
  in ordinary kernel memory, scattered.
- Pulling the card while processes are swapped out is handled by the code
  paths for capacity 0 and read errors. It hasn't been pulled by hand, but
  once, in the middle of a soak, the board was moved and the card shifted
  in its slot: a read failed and the SD driver took the card for gone (it
  came back a second later). Those paths did their job:
  each swapped-out process was killed with a `swap read error` or
  `swapoff with the device gone` line, nothing came back with wrong data,
  and `S03sd` turned swap on again when the card returned. Anything
  swapped out at that moment dies with it, dropbear included.
