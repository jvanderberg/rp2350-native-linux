# Is a hybrid ATRANS ABI worth adopting?

2026-12-12 · RP2350 with 8 MiB PSRAM · `t3/explore-software-mmu-traps`

**Recommendation — keep v3 as the default and pause v4 development.**
The prototype made a carefully matched pair of processes much faster.
The compiler and X11 workloads added **zero** switches that reused both
mappings. Frequent pipe traffic is uncommon in the intended use of this
board. We need evidence of a benefit during ordinary use before taking on
another ABI.

The prototype builds on `c7bdf8b9`. See the [Linux pilot](../atrans/hybrid/README.md)
for build and test instructions, the [globals benchmark](../tests/globals/README.md)
for addressing costs and the [standalone supervisor](../tests/hybrid/README.md)
for compaction and affinity tests. Generated board images stay out of Git.

## What we tried

We started with the cost of relocating a process without an MMU. The
[existing ATRANS design](atrans.md) gives processes a common virtual
layout. Changing which physical memory backs it requires cleaning and
invalidating the virtually tagged, write-back XIP cache. The experiment
asked whether two processes could leave the hardware mappings alone.

* Give each process a stable slot inside the 4 MiB ATRANS4 data window.
  The allocator chooses the initial offset at exec. Subtract that offset
  from the backing block address to get the translation base. Ordinary
  pointers, including those on the heap and stack, remain native.
* Use r9 for private globals. Small programs access a state structure
  directly. Larger ones use a GCC single-base GOT, a PIC build of musl
  and a startup list of private pointer fixups from the linker output.
* Reuse both mappings when the translation base and the ATRANS7 text
  block match. Switch MPU bounds and the thread pointer. A fork preserves
  all pointer values, so the two copies occupy the same virtual slot and
  require different mappings.
* Keep the virtual slot stable when compaction moves its backing block.
  After 32 eligible transitions, the Linux pilot tries to move a peer
  into a free gap in the same pool on return to userspace. The move costs
  a cache flush and a copy. It can pay off only if the pair keeps running.

Earlier standalone tests at 150 MHz separated the costs. A 200,000-step
linked ring walk took 9,334 µs with fixed, GOT and direct globals. A
global update loop took 28,000 µs with fixed or direct r9 access and
30,667 µs with the GOT. A separate synthetic compaction test cut switch
flushes from 16,384 to 8,704 by regrouping tasks. It replayed predictable
traffic from a deliberately poor starting layout.

## Full Linux board run

The pipe benchmark timed 500 round trips per case, including scheduling
and I/O. These are three cases within v4. There was no matched v3 pipe
baseline or shell pipeline throughput measurement.

| Case | Mean round trip | What changed |
| --- | ---: | --- |
| Fork | 371.20 µs | Same virtual slot, separate backing blocks |
| Exec | 58.21 µs | Distinct slots, same translation and shared executable |
| Relay | 81.17 µs | A peer freed a gap and Linux regrouped the pair during the run |

The compatible pair completed round trips about 6.4 times as fast as the
fork pair. The relay verified pointer and state preservation. The kernel
recorded one successful affinity join in one attempt.

The full build also ran the following workloads on the board.

* **TinyCC v4** compiled Mandelbrot, whose output passed checksum
  1195226944. It compiled XMaze to a 126,108-byte object and linked a
  154,336-byte executable. The compiler itself used v4 and emitted v3.
* **XMaze** rendered 30 synchronized frames at 640×400 on headless
  CrystalX. The board-built v3 executable achieved 9.5 fps and the
  GCC-built v4 client 9.8 fps. Both compiler and ABI changed, so this
  single run cannot isolate an ABI effect.
* **XPulse v4** opened a window that the v3 CrystalX server listed as
  mapped. BogoMIPS and the legacy startup check also completed.

The decisive measurement came from two snapshots of the hybrid line in
`/proc/atrans`. Across the heavy suite, v4 execs rose from 5 to 11 and
misses from 1,104 to 1,261. Hits stayed at 1,939. The distinct executables
could not reuse the same text mapping. These counters cover switches into
v4 slots only. They do not measure total CPU time lost to flushes.

## Costs and lessons

The implementation touches the compiler flags, linker, ELF checks,
startup code, libc, loader, MPU, user access checks, fork, memory growth,
compaction and scheduler. Dirty cache lines can belong to a noncurrent
slot, so moving, freeing or accessing one through a physical alias needs
extra care. The pilot excludes whole-process swap, mremap, direct Glass
DMA and SRAM text for v4.

Two failures mattered for realistic tests. A fixed 1 MiB heap reservation
failed during compilation. The larger profile now starts with 256 KiB
beyond its image and grows in place or moves the block. Also, the XMaze
object and executable together exceeded the 256 KiB /run filesystem.
TinyCC reported success with a truncated file. Using /tmp and executing
the linked result caught and resolved the test issue.

## What would change the recommendation?

Measure stock v3 during an interactive shell session, a compile and an
X11 session. Capture elapsed time and deltas of switch counts and
cumulative cycles, accounting for counter wrap. The existing
`/proc/atrans` average is cumulative and rounded. Expose a wide cycle
total for accurate intervals. The timed path includes remapping as well
as cache maintenance, so measure the flush separately if it dominates.

Then count which transitions could actually reuse both mappings. Only
that fraction of the measured cost is recoverable with this design.
If X11 dominates but the server and clients always require different
text mappings, investigate shared text placement before expanding v4.
For a fair comparison, use the same compiler, optimization flags and
workload across repeated runs and include migration costs.
