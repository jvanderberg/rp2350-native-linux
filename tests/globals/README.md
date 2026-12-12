# Globals-only addressing on RP2350

A bare-metal SRAM test of one small group of writable globals. The same
workload is built four ways. The fixed build uses an absolute symbol,
GCC PIC uses an r9 GOT, and the last two use a C struct in a global
register variable to model direct compiler-generated field accesses.
Only the GOT build uses GCC's PIC implementation. The two direct builds
require the compiler to know the layout. Neither is a general ELF loader.

## Reproduce

Use the Pico SDK (tested at 079c6f3), Arm GNU Toolchain 14.2.Rel1 on PATH,
CMake, Ninja, and a Debugprobe connected over SWD. Set PICO_SDK_PATH.
The following resets the board. Sync any mounted disks first. Build
from this directory and start the debugger in one terminal.

    cmake -S . -B /tmp/globals-build -G Ninja -DPICO_BOARD=pico2 -DPICO_NO_PICOTOOL=1
    cmake --build /tmp/globals-build
    probe-rs gdb --chip RP235x --reset-halt

In another terminal run

    arm-none-eabi-gdb -batch -x run.gdb /tmp/globals-build/globals.elf

Stop the GDB server and run `probe-rs reset --chip RP235x` to boot from
flash. The benchmark ELF only loads into SRAM.

## Results

RP2350, 150 MHz, -Os. Each row of results.times has four microsecond
counts in the order below. Medians of seven runs of 200,000 iterations
after warm-up, with rotating order and interrupts disabled during timing.

| Workload | Fixed | GCC GOT r9 | Direct r9 | Direct r7 |
|---|---:|---:|---:|---:|
| Walk a linked ring | 9334 | 9334 | 9334 | 9334 |
| Call a global update function | 28000 | 30667 | 28000 | 25333 |

The checksums were 25500768 and 1741173312. The three relocatable variants
also alternated between two independent states for 10,000 iterations each.
The combined error count was zero. These are function calls with a changed
base register, not Linux context switches.

In earlier builds the same pointer loop varied by one cycle per node with
code placement. The final build aligns the loop and functions to matching
positions modulo 16 and times each variant on the same data. Check the
disassembly when changing compilers. The batch includes call and loop costs.
The low register permits narrow Thumb loads and stores at small offsets.
Linux ARM EABI uses r7 for syscall numbers, so an ABI using it would need
to preserve it around syscalls. The test does not measure register pressure
in large programs, XIP misses, PSRAM, ATRANS switching or fork.
