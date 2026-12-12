# Hybrid ATRANS Linux pilot

Build with `./build-all.sh` from the repository root. The standard root
filesystem includes a small multicall ELF, two X clients and a compiler. Run these from
the Linux shell.

```sh
hybrid-test
hybrid-mandel 30 | cksum
hybrid-bogomips
grep '^hybrid ' /proc/atrans
```

Each hybrid-test case runs 500 round trips over two pipes. The fork
case keeps identical virtual addresses. The exec case gives the peer
a new slot. In the relay case that peer clones a sibling for the caller
and exits, freeing its original slot. This gives the kernel a chance to
move the sibling into the gap. Both ends check their private state during
the exchange. Use the joins counter to confirm whether a move happened.
The times include Linux scheduling and pipe I/O.

The expected Mandelbrot output is 2212 bytes with POSIX checksum
1195226944. To exercise the suite at boot, append `hybrid.smoke=1` to
the device tree's chosen bootargs. S98hybrid uses /run for output and
logs through /dev/kmsg. Look for `hybrid smoke complete` after the legacy
forktest3 startup check. The regular image leaves this off.

## Full applications

Run `/usr/share/hybrid/heavy.sh` or set both `hybrid.smoke=1` and
`hybrid.heavy=1` for the boot suite. It uses /tmp, a local headless
CrystalX display :15, and the installed samples. It compiles and runs
Mandelbrot, compiles and links XMaze, runs that output, benchmarks 30
synchronous frames in hybrid-xmaze and asks the server to list
hybrid-xpulse's window. The two XMaze runs use different compilers and
ABIs, so their frame rates cannot isolate the cost of the ABI.

* `hybrid-cc` is the native Thumb TinyCC compiler built for v4. It still
  emits the usual v3 programs using the board sysroot.
* `hybrid-xmaze` and `hybrid-xpulse` are the actual extras sources built
  with GCC for v4. The test runs these binaries. CrystalX stays on v3.
* The full build adds them in the pic stage after native-build.sh creates
  TinyCC's board configuration. Rebuild just these programs with
  `atrans/run-build.sh pic`, followed by `./run-build.sh rootfs`.

The applications and their private musl build use GCC's single PIC base
in r9. The linker puts the GOT first at nominal address 0x11010000.
The writable segment carries flags 0x30000006. At startup a short Thumb
loop adjusts GOT entries and initialized pointers by the slot displacement.
The build derives that list from GOT contents and ARM ABS32 relocations
before stripping. Only addresses in the private window move. Other pointer
dereferences are ordinary native accesses. Musl uses the get_tls syscall.
This profile has a 64 KiB stack region, up to 512 KiB of data and BSS,
and an initial 256 KiB for brk and mmap. It rejects user TLS sections
and constructor arrays. The pool can extend a slot in place, compact to
make room or copy the whole slot into a larger block. The virtual address
stays fixed. Growth is limited by contiguous free memory and the end of
the 4 MiB window. Slots keep their high water mark until exit.

## ABI and placement

The linker puts read-only code and constants at 0x11c00000 in ATRANS7.
For the small multicall program the writable PT_LOAD is a marker with flags 0x10000006, file size zero,
memory size 4096, and nominal VA 0x11004000. The loader reserves 20 KiB
per process. Its first 32 bytes hold the protected thread pointer, the
stack grows down from 16 KiB, and r9 starts at the following page of
zeroed private globals. The sample declares its state explicitly with
GCC's global register variable extension. The link fails if ordinary
writable data, BSS, GOT or TLS remains. A small syscall and output layer
lets the samples in extras/samples run without libc. This is a pilot ABI
for ported programs. There is no automatic conversion of arbitrary C.

At exec the allocator picks a physical block. Its offset modulo 4 MiB
relative to DRAM becomes the small program's virtual slot offset, falling
back to zero if the block would straddle the window end. PIC programs
take the offset modulo 1 MiB to leave at least 3 MiB of virtual space. The translation base is
the physical block address minus that offset. Two tasks can retain
both translations when this base and the shared text block match.
The kernel switches the MPU bounds and thread pointer. Ordinary pointers
remain native. A fork copies the whole slot and keeps its virtual address,
so parent and child require different translations until exec or exit.

Pool compaction preserves the slot VA and drains dirty cache lines before
moving a block. This can change which tasks share a translation. After 32
eligible transitions from a different translation with matching text, the
kernel tries to move the current slot on return to user mode. The exact
destination must be free in the same pool. Equal virtual offsets cannot
join. The pilot uses the full build's ATRANS swap resume hook for this
deferred work. It never evicts another task to improve affinity.

The hybrid line in /proc/atrans counts execs, switches that retained both
translations (hits), switches into a slot that required remapping (misses),
physical slot moves, and successful affinity joins over attempts. These
are cumulative. Hits can come entirely from initial placement.

The small profile starts without a heap reservation. Neither profile supports mremap,
whole-process swap, direct Glass DMA or SRAM text. Legacy programs keep the existing ABI. Separate
executables with distinct text blocks still require a full switch.

## Board run

One full Linux boot on the 8 MiB RP2350 board, with both test flags,
gave the following results. Timings include pipe I/O and scheduling.

| 500 round trips per case | Mean per round trip |
| --- | ---: |
| Fork, same private VA | 371.20 µs |
| Exec, compatible slots | 58.21 µs |
| Relay, including regrouping | 81.17 µs |

The first counter sample recorded 1,939 hits, 1,104 misses and one
successful affinity join in one attempt. The legacy startup check passed.
The v4 compiler built and ran Mandelbrot with the expected checksum,
then compiled XMaze to a 126,108-byte object and linked a 154,336-byte
v3 executable. That executable ran at 9.5 fps and the GCC v4 build at
9.8 fps in single 30-frame runs at 640×400. CrystalX reported a mapped
pulse window. The final counters were 11 v4 execs, 1,939 hits, 1,261
misses, two moves and one successful join. The heavy suite added no
hits because its clients and server do not share a text image.
