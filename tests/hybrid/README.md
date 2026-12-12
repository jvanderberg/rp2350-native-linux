# Shared ATRANS mappings with r9-relative globals

This standalone RP2350 prototype runs an SRAM supervisor and two separately
linked Thumb programs from PSRAM. The ring program walks a linked list.
The mix program adds a rolling hash checked independently by the supervisor.
Each has its own executable page in ATRANS7 and a private 16 KiB data and
stack slot in ATRANS4. A third task forks from ring and shares its text.

## Results on the 8 MiB board at 150 MHz

Three consecutive runs each passed 41,824 yield checks, both expected
MPU faults and the allocation and buffer checks. All times below are
medians. The first experiment moves one program's data, then its code,
then returns each to the shared mapping. It checks the number of flushes
at every step.

| Mapping during dispatch | Switches | Switch flushes | µs per switch |
|---|---:|---:|---:|
| Both mappings shared | 4,000 | 0 | 2.07 |
| Only data differs | 200 | 200 | 89.50 |
| Both differ | 200 | 200 | 89.57 |
| Only text differs | 200 | 200 | 89.56 |
| Both shared again | 4,000 | 0 | 2.21 |
| Fork siblings at identical virtual addresses | 200 | 200 | 88.79 |

Each interval includes the application loop, SVC, state checks, register
and MPU switch, exception return and any mapping change. The first also
includes the second task's startup. Moves between these phases are untimed.
A further 128 child moves check pointer stability before the pressure test.

## Compaction and runtime affinity

The same three live tasks run with and without regrouping. Each policy
gets four identical initial layouts and reproducible allocation sequences
(seeds 0x2350 through 0x2353). The supervisor fills a 256 KiB arena with
variable-size buffers of one to four pages, checks that exhaustion rejects
an allocation, frees alternating buffers in physical order, then requests
five contiguous pages. Compaction slides live blocks down, including task
stacks and executable pages. The test checks every word in the surviving
buffers before releasing them.

| Across four rounds per policy | Control | Affinity |
|---|---:|---:|
| Total elapsed | 1,624,487 µs | 1,021,955 µs |
| Switches requiring a flush | 16,384 / 16,384 | 8,704 / 16,384 |
| All flushes including maintenance | 16,396 | 8,732 |
| Successful buffer allocations | 88 | 88 |
| Expected full-arena failures | 4 | 4 |
| Compactions | 4 | 4 |
| Pages copied by compaction | 133 | 133 |
| Compaction time | 83,564 µs | 83,564 µs |
| Additional pages moved for affinity | 0 | 72 |
| Regrouping time including copies | 0 | 46,177 µs |

Total elapsed includes fragmentation, compaction, both observation and
replay, regrouping, and buffer verification. Resetting the layout between
rounds and calibrating page-copy cost are outside the timer. The control
always runs first. These are synthetic cooperative switches, not Linux IPC.

Each round has two epochs. Mix alternates with one of the fork siblings,
favoring one about seven times out of eight. The preferred sibling reverses
in the next epoch. After observing 1,024 switches, the policy selects the
busiest pair with distinct data addresses. It searches for matching data
translations first and then matching code translations, minimizing pages
copied at each step. It assumes all other edges will miss and compares
the predicted savings against measured copy and flush costs. It refuses
to move for a single switch or to pair tasks with the same private address.
The test repeats the same 1,024-switch trace to measure the effect. Across
all eight replays the adaptive run needed 1,016 flushes in 8,192 switches.

This deliberately tests a predictable workload with a poor starting
layout. Short or changing bursts may never recover migration cost. The
planner considers one pair per epoch and does not evict other allocations
or search for a globally optimal layout.

## Build and run

Use Pico SDK 2.3.1 (tested at 079c6f3), Arm GNU Toolchain 14.2.Rel1 including
GDB on PATH, Python 3, Ninja, CMake and probe-rs. Set PICO_SDK_PATH.
The board preset here selects RP2350B with PSRAM CS on GP47. Use a matching
preset on other boards. At least 8 MiB is required.

From the repository root run

    cmake -S tests/hybrid -B /tmp/hybrid-build -G Ninja \
        -DPICO_BOARD=waveshare_core2350b -DPICO_NO_PICOTOOL=1
    cmake --build /tmp/hybrid-build

The next step resets the board and overwrites volatile memory. Sync mounted
disks first. With the SWD probe connected, run in one terminal

    bash tools/board-lock.sh acquire hybrid
    probe-rs gdb --chip RP235x --reset-halt

In another terminal run

    arm-none-eabi-gdb -batch -x tests/hybrid/run.gdb /tmp/hybrid-build/hybrid.elf

GDB prints results at the completion breakpoint and exits nonzero on a
failed check. A nonzero error identifies a line of main.c, 10000 plus a
line of pressure.c, or 0xffffffff for HardFault. Stop the GDB server, then restore the installed firmware

    probe-rs reset --chip RP235x
    bash tools/board-lock.sh release hybrid

## How the pieces fit

* **Build.** GCC compiles ordinary C globals with r9 reserved. The linker
  places writable data at logical offset zero. pack.py reserves wide
  literal loads before assembly, then uses the linked relocations and
  disassembly to replace global address loads with same-size ADDW from r9.
  Both images use offsets 4 and 0 from r9. No loads through
  ordinary pointers are rewritten. Inspect the final bytes with
  `arm-none-eabi-objdump -D -marm -b binary -Mforce-thumb /tmp/hybrid-build/ring/user.bin`.
  Substitute mix for ring to inspect the second program. Each intermediate
  user.elf retains the original literal loads. Both are linked at 0x11c00000.
  Their code uses local branches and PC-relative literals, so the loader
  can place mix at 0x11c01000. Absolute text pointers are unsupported.
* **Launch.** The supervisor allocates the first free slot in the identity
  mapping, zeroes it, copies initialized data, rebases the static head
  pointer once, and creates a frame with r9 set to the slot's virtual base.
  The test keeps pointers to a stack variable and a ring of 128 nodes.
* **Switch.** SVC saves r4–r11 alongside the hardware frame on the private
  process stack. The next task needs the ATRANS4 page base given by
  (physical offset − virtual window offset) modulo 16 MiB, divided by 4096.
  ATRANS7 uses the equivalent translation for the selected text page.
  A change to either or both bases incurs one clean and invalidate pass.
  The MPU allows one executable page and one writable, execute-never slot. Each original
  task tries a single read from its neighbor before the main loop. The
  supervisor checks the MemManage fault, address and exact load instruction.
* **Move and copy.** Clean and invalidate, copy through the uncached physical
  alias, then update the task's physical location. Virtual addresses remain
  fixed. The fork test copies a suspended task, including its saved stack,
  and supplies different SVC return values to parent and child. The child
  resumes the same instruction stream with its own writable memory.

## Limits

The packer is specific to this GCC output and trusted test image. It handles
local data and BSS literals and initialized private pointer fixups, rejects
unsupported relocation records, and does not validate arbitrary machine
code. Direct addressing currently limits private static data to 4 KiB.
The node array models heap pointers without a malloc implementation.
There are three task records, cooperative scheduling, two executable pages,
and no Linux syscall layer, asynchronous preemption, TLS or swap. The
fork test exercises memory and register semantics only. A Linux port would
also need to track all dirty slots in a mapping before moving, freeing or
accessing any of them through an alias. The current Linux driver tracks one
loaded block, so changing its switch comparison alone would be incorrect.
