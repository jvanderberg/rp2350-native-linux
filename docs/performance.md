# Performance

Measured on the board, with both cores at 348 MHz, the flash and the PSRAM
at 116 MHz and the SD card's bus at 43.5 MHz.

## Summary

| | |
|---|---|
| CoreMark, gcc -O3 | 886 |
| CoreMark, gcc -O2 | 850 |
| CoreMark, built on the board with tcc | 163 |
| Syscall | 0.84 µs |
| `fork` + `exit` + `wait`, small ATRANS process | 5 ms |
| `vfork` + `exec` | 8.3 ms |
| Context switch between two ATRANS processes | about 180 µs |
| PSRAM read | 41 MB/s |
| PSRAM write | 13 MB/s |
| CRNG seeded (from the hardware TRNG) | 0.6 s after the kernel starts |
| Init started | 2.6 s after the kernel |
| ssh reachable | about 7 s after a reset |

## The benchmark suite

`tools/perf-bench.py` against `docs/perf-baseline.json` (PR #46), on the
Pimoroni board (SD bus at 87 MHz), with a `busybox-atrans` shell resident.
"Combined" is the median of three runs with all three of: kernel stacks and
the shell's hot code in SRAM ([below](#the-free-sram-kernel-stacks-and-the-shells-hot-code)),
ATRANS memory written through the uncached alias
([atrans.md](atrans.md#writing-blocks-the-uncached-alias-in-bursts)), and
the SD changes ([below](#sd-card)).

| | Baseline | Combined | Change |
|---|---|---|---|
| `getpid` | 650 ns | 644 ns | -1% |
| Pipe round trip, ATRANS | 372 µs | 263 µs | -29% |
| Pipe round trip, FDPIC | 84.4 µs | 68–74 µs | -14% |
| ATRANS switch | 82.5 µs | 58.2 µs | -29% |
| `brk` growth, 256 KiB | 17.9 ms (14.7 MB/s) | 5.0 ms (52.5 MB/s) | -72% |
| Anonymous `mmap`, 256 KiB | 17.9 ms (14.6 MB/s) | 5.0 ms (52.8 MB/s) | -72% |
| File `mmap`, 256 KiB | 57.7 ms | 24.8 ms | -57% |
| Small fork | 2.40 ms | 1.65–1.71 ms | -30% |
| Fork with 512 KiB in use | 27.1 ms | 23.4 ms | -14% |
| `vfork` + exec `true` | 4.67 ms | 2.86 ms | -39% |
| `vfork` + exec `lua` | 116 ms | 45 ms (60 ms in the first run) | -61% |
| 2000-iteration `ash` loop | 880 ms | 134 ms | -85% |
| XIP cache hits in the `ash` loop | 94.1% | 99.7% | |
| 30 × `echo x \| cat` | 364 ms | 255 ms | -30% |
| `seq 3000 \| sed \| grep` | 415 ms | 161 ms | -61% |
| `md5` in MicroPython (xip) | 148 ms | 128 ms | -14% |
| `md5sum` 512 KiB | 180 ms | 156 ms | -13% |
| Lua compute | 401 ms | 293 ms | -27% |
| SD file write, 4 MiB | 2.52 s (1.67 MB/s) | 1.25 s (3.37 MB/s; one run 2.15 s) | -50% |
| SD file read, 4 MiB | 1.07 s (3.92 MB/s) | 0.64 s (6.51 MB/s) | -40% |
| SD read slot waits | 750 | 45 | -94% |
| SD CRC mismatches | 0 | 0 | |

All 13 SRAM stacks served every fork in the runs (`/proc/sram`: no
page-allocator fallbacks). The SD write's spread is the card's busy time.

## ATRANS processes

| | |
|---|---|
| `fork` + `exit` + `wait`, small process | about 3 ms |
| ...with 1 MiB of heap in use | about 46 ms (the copy runs at about 24 MB/s) |
| Growing the heap by 256 KiB in place | about 5 ms, nearly all of it zeroing the new heap (52 MB/s, uncached) |
| Growing with a copy (512 KiB to 1 MiB) | about 71 ms |
| Switch: cache flush and ATRANS write | about 58 µs (kernel stacks in SRAM) |
| Pipe round trip (two switches) | about 0.26 ms, against 0.07 ms between FDPIC processes |

Most of a switch is refilling the 16 KiB XIP cache, which the switch empties
and which also holds the kernel's data and the kernel code that isn't in
SRAM ([qmi-atrans.md](qmi-atrans.md)).

## Where code runs

The XIP cache is the bottleneck for code: at a tight shell loop it hits
about 95% of the time, and the misses are about half the run time. What
runs from SRAM doesn't miss ([memory.md](memory.md)).

### The kernel's hot code

Pipes, fork and exec, ttys, the network and the SD card spend most of their
time in the kernel, and the kernel runs from flash: with all of it there, a
pipe round trip between FDPIC processes is 93% kernel time, spread over
hundreds of functions, most of it waiting on flash. `CONFIG_RP2350_HOT_TEXT`
builds the kernel with `-ffunction-sections` and links its hottest 224 KiB
into SRAM at 0x20000000: C functions one by one, and whole the exception
entry code (`.entry.text` and `entry-v7m.S`), `.sched.text`,
`.noinstr.text`, `memcpy` and `memset`. The
next 48 KiB goes first in flash `.text`, side by side. 224 KiB covers 98.5%
of the kernel's samples in the 13 workloads profiled (128 KiB covers 93%).

With the flash at 116 MHz, the same root filesystem, three runs each:

| Kernel code in SRAM | none | 20 KiB | 64 KiB | 128 KiB | 224 KiB |
|---|---|---|---|---|---|
| Pipe round trip, FDPIC | 443–492 µs | 116–165 µs | 108–128 µs | 96–113 µs | 83–99 µs |
| Pipe round trip, ATRANS | 1034–1056 µs | 494–495 µs | 364–369 µs | 353–358 µs | 337–341 µs |
| 30 × `echo x \| cat` | 0.58–0.60 s | 0.50 s | 0.43–0.44 s | 0.41 s | 0.35–0.37 s |
| 2000-iteration `ash` loop | 0.82 s | 0.80–0.81 s | 0.78–0.79 s | 0.77–0.79 s | 0.78 s |
| `seq 20000` over telnet | 11 KB/s | 20 KB/s | | 50–59 KB/s | 50–62 KB/s |
| 1.5 MB sent through ssh | 3.7 s | | | 3.1–3.3 s | 2.9–3.8 s |
| 8 MiB read from the SD card | 3.1 s | | | 2.7–2.9 s | 2.6–2.8 s |

The 20 to 128 KiB columns were measured before the IRQ and PendSV entry
and `__switch_to` (in `entry-v7m.S`, plain `.text`) were moved too. The
network and SD figures vary with the Wi-Fi and the card from run to run.

Past what the pipe benchmarks use, the extra code is the tty, the network,
the block layer and exec. The `ash` loop is user code, which runs from
PSRAM. Whether the FDPIC busybox runs from SRAM or flash makes no
difference to telnet (20 KB/s either way, with 20 KiB of kernel code in
SRAM): `telnetd` and `login` are not where the time goes.

How it is put together:

- `linux/mach-rp2350/sram-text.lds.inc` lists the input sections for
  SRAM, `hot-text.lds.inc` those that start flash `.text`, and
  `sram-marks.lds.inc` points the special sections' start and end symbols
  at their SRAM copies.
- `.sram.text` is linked ahead of `.text`, so `.text`'s wildcards don't take
  its sections, and is stored in flash right after `.head.text`, outside
  the compressed data. `__mmap_switched` copies it to SRAM before anything
  calls it.
- Calls between SRAM and flash are out of Thumb branch range: the linker
  adds a 16-byte veneer for each target.
- `core_kernel_text()` counts `.sram.text` as kernel text. The unwind table
  holds its entries first, then flash's: two sorted runs, which `unwind.c`
  searches separately.
- The sram-text MTD starts after it (`build.sh`).

To choose the lists again, profile a kernel with all its code in flash
(`CONFIG_RP2350_HOT_TEXT` off, `CONFIG_RP2350_PCSAMPLE=y`):

```sh
echo 150 > /proc/pcsample          # a sample every 150 µs or so (NMI)
WORKLOAD
echo 0 > /proc/pcsample; cat /proc/pcsample > NAME.bin
```

and run `tools/hot-text.py vmlinux System.map linux/mach-rp2350 224 48
*.bin` with that kernel's `vmlinux` and `System.map`. Every workload weighs
the same. A function that is renamed or gone just stops matching; after a
build, every `*(.text.NAME)` in `sram-text.lds.inc` should name a symbol
below `__sram_text_end` in `System.map`. An assembly file's code is in
plain `.text`, so it moves only if it is in the script's `ASM` table.

### busybox

Shell benchmarks for the FDPIC busybox, in seconds:

| busybox's text | uClibc | 2000-iteration `ash` loop | 30 × `echo x \| cat` | `md5sum` 512 KiB | `seq 3000 \| sed \| grep` |
|---|---|---|---|---|---|
| SRAM | flash, in place (the default) | 0.51 | 2.45 | 0.12 | 0.50 |
| SRAM | PSRAM (page cache) | 0.61–0.69 | 2.42 | 0.11 | 0.38 |
| flash | flash | 1.34 | 2.69 | 0.14 | 0.67 |
| PSRAM | PSRAM | 1.22 | 2.49 | | 0.50 |

uClibc from flash costs little except in the `sed` pipeline, and saves its
copy in RAM. Through the uncached alias the romfs is far slower (11 s for
the `echo` pipelines), so it is read through the cached one.

Linking the kernel's `.data` and `.bss` into SRAM (`SRAM_DATA=1`) gains
about 3%, within run-to-run noise: kernel data is not where the misses are.

### The free SRAM: kernel stacks and the shell's hot code

These measurements use the older `GLASS_UTEXT=0` layout.
Without the HDMI display, the 168 KiB of SRAM between the kernel's hot code
and the I/O area goes to what misses the XIP cache most
([memory.md](memory.md#the-free-sram)): thirteen 8 KiB kernel stacks for
the tasks ATRANS processes fork, and 64 KiB of `busybox-atrans`'s hottest
code (`busybox-atrans-sram`, [atrans.md](atrans.md#the-sram-text)).

`tools/perf-bench.py`, each column in the same boot, the features turned
off at run time (`echo "stacks off" > /proc/sram`; `busybox-atrans-sram`
unbound), with a `busybox-atrans` process resident throughout:

| | neither | stacks | SRAM text | both |
|---|---|---|---|---|
| Pipe round trip, ATRANS | 379–382 µs | 303–305 µs | 381–382 µs | 302–306 µs |
| ATRANS switch | 83.6–84.3 µs | 70.9–71.5 µs | 83.3–85.0 µs | 70.8–72.0 µs |
| Small fork | 2.44–2.48 ms | 1.78–1.81 ms | 2.46–2.53 ms | 1.73–1.80 ms |
| `vfork` + exec `true` | 4.58–4.61 ms | 3.48–3.61 ms | 4.57–4.58 ms | 3.37–3.62 ms |
| 2000-iteration `ash` loop | 0.88 s | 0.88 s | 0.14 s | 0.14 s |
| XIP cache hits in the `ash` loop | 94.1% | 94.1% | 99.6% | 99.6% |
| 30 × `echo x \| cat` | 0.37 s | 0.31 s | 0.32 s | 0.27 s |
| `seq 3000 \| sed \| grep` | 0.42 s | 0.41 s | 0.17 s | 0.16–0.17 s |
| `md5sum` 512 KiB | 0.18 s | 0.17 s | 0.17 s | 0.16–0.17 s |

"neither" is the baseline (`docs/perf-baseline.json`) within noise; brk,
mmap and `getpid` don't change. The stacks take a seventh off every
ATRANS switch and a quarter off `fork`: a kernel stack in PSRAM is dirty
in the XIP cache at every switch's flush and missing after it. The SRAM
text makes the shell loop six times faster: at 94% hits, the misses were
most of its time, and with 99% of the shell's samples in SRAM almost none
are left.

The SRAM text holds 59 of its 64 KiB: the 318 functions with the most samples per
byte in six shell workloads, about 98% of `busybox-atrans`'s samples
(`hot-utext.py` estimates 16 bytes of veneers a function; the linker adds
376 veneers). 32 KiB would cover 87%, 48 KiB 96.5%. To choose them again,
profile `busybox-atrans` with a `CONFIG_RP2350_PCSAMPLE` kernel (user-mode
samples are odd addresses), then

```sh
tools/hot-utext.py busybox_unstripped.map atrans/busybox-sram.lds.inc 62 *.bin
```

with the map of the `busybox-atrans` that was profiled (`/work/atrans-busybox`).

With no `busybox-atrans` process running, every exec of an applet loads
its 468 KiB of text again, and a `vfork` + exec of `true` takes about
0.4 s instead of 4.6 ms: benchmark with a shell logged in, which keeps it
resident, on the console or over ssh.

## SD card

32 MiB with `dd bs=64k` after `drop_caches`, writes with `conv=fsync`:

| | Time | Rate |
|---|---|---|
| raw write, `/dev/mmcblk0p2` | 13.7 s | 2.45 MB/s |
| raw read, `/dev/mmcblk0p2` | 11.7 s | 2.86 MB/s |
| file write, FAT | 15.7 s | 2.14 MB/s |
| file read, FAT | 11.9 s | 2.81 MB/s |
| ATRANS swap-out / swap-in | | 3.18 / 3.13 MB/s |

The bus's ceiling at 43.5 MHz is 5.4 MB/s. The rest of a block's time is
core 1's work per block (waiting for the card's data token, the commands)
and, for reads, Linux copying the slots out. (Measured with one request in
flight; see below for what changed.)

Since then the driver keeps two requests queued (`queue_depth=2`), core 1
copies each 128-byte write chunk from PSRAM to SRAM while the DMA sends the
previous one (the DMA hardware sniffer computes the CRC; the fallback table
is a 32-byte nibble table), core 0 copies read slots out through the uncached
alias (`rd_uncached`), core 1 rings core 0's doorbell once per two blocks
(`rd_batch`), and requests go up to 128 KiB. Core 0 no longer checks each
copied block's CRC: `verify_crc=1` (`/sys/module/rp2350_sd/parameters`)
turns that back on for testing (stats: `mismatch`). On the Pimoroni board
at 87 MHz, 4 MiB through FAT went from 1.67 to 3.4 MB/s written and from
3.9 to 6.5 MB/s read, and read slot waits from 750 to about 45 per 4 MiB
([the benchmark suite](#the-benchmark-suite)).

The SD card clock setting ([boot-and-io.md](boot-and-io.md#sd-card))
overclocks the bus. On the Pico LiPo 2 XL W at 336 MHz (PIO0, a 6-pin
adapter on the header, a 32 GB card), 32 MiB raw read and 8 MiB file
written, rates from the stats counters: the bus's while it moves data
blocks (`bytes` / `xfer_us`), and the requests' (`bytes` / `busy_us`):

| Clock | Read, bus | Read, requests | Write, requests |
|---|---|---|---|
| 42 MHz (PIO0 with even bits, as the PL022) | 5.2 MB/s | 4.8 MB/s | |
| 48 MHz (Normal, the default) | 6.0 MB/s | 5.4 MB/s | 3.3 MB/s |
| 56 MHz (Fast) | 6.9 MB/s | 6.2 MB/s | 3.3 MB/s |
| 67.2 MHz | 8.3 MB/s | 7.2 MB/s | 3.7 MB/s |
| 84 MHz (Super) | 10.4 MB/s | 8.3 MB/s | 3.9–4.4 MB/s |

Writes are mostly the card's busy time. The same card in the RedBoard's
slot (SPI1, CPU at 348 MHz) reads at 4.2 MB/s at Normal, 43.5 MHz (bus
4.5), and 7.8 MB/s at Super, 87 MHz (bus 9.0): the PL022 leaves more
time between bytes than the PIO.

## Flash

The kernel's text runs from flash, so most XIP cache misses in the kernel
are flash reads. The boot stub runs the flash's QSPI clock at 116 MHz
(CLKDIV 3), the PSRAM's clock on the same bus. At 348 MHz, every RXDELAY
from 2 to 7 reads the flash correctly and 1 does not; the stub uses 4.
Against 87 MHz (CLKDIV 4), the same kernel, three runs each:

| | 87 MHz | 116 MHz |
|---|---|---|
| Pipe round trip, FDPIC | 534–556 µs | 443–492 µs |
| Pipe round trip, ATRANS | 1248–1263 µs | 1034–1056 µs |
| 30 × `echo x \| cat` | 0.65 s | 0.58–0.60 s |
| 2000-iteration `ash` loop | 0.84 s | 0.82 s |

The shell loop barely changes: its text is the ATRANS busybox's, in PSRAM.
Reads still send the 0xEB command with every access (no continuous-read
mode).

A 4 KiB erase of `/home` stalls the whole system for about 45 ms, since
both cores are parked while the boot ROM runs.

## Pins

From the two-board pin tests ([pin-tests.md](pin-tests.md)):

- PIO square waves within 0.001% at 1 kHz, 100 kHz and 1 MHz.
- GPIO edge events through the GPIO v2 uAPI: every edge at 5 ms spacing;
  PIO edge capture down to 5 µs apart.
- PIO DMA echo at about 18 M words a second.
