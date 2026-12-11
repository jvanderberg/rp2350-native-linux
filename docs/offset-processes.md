# Offset processes: a plan

**Status: a plan, prototyped on branch `proto/offset-processes`. What the
prototype does and what it measured: [offset-processes-results.md](offset-processes-results.md).**

An offset process is an ATRANS process ([atrans.md](atrans.md)) without
ATRANS. Its programs are compiled so that no data address is ever stored
anywhere. A data pointer is an offset into the process's block, and one
register holds the block's base. Moving a process to another place in
PSRAM is then a copy and a register change. That covers fork, swap,
compaction and growth. The XIP cache is never flushed at a switch, a
process can be larger than 4 MiB, and the QMI's address translation is
set once at boot and never written again.

The work is mostly in the toolchain. The kernel side reuses what ATRANS
already has: the pool, the swap, the MPU regions and the uaccess hooks.

## Why

ATRANS gives each process the same addresses by remapping a window at every
switch. That works, but it costs ([performance.md](performance.md#atrans-processes)):

- **Every switch flushes the XIP cache.** The flush and the ATRANS write
  take about 58 µs. Refilling the 16 KiB cache afterwards brings a switch to
  about 130 µs. A pipe round trip between two ATRANS processes takes about
  0.26 ms, against 0.07 ms between two FDPIC processes.
- **A process has at most 4 MiB of data**, the size of the window.
- **One CPU.** The windows and the XIP cache are shared by both cores, so
  two cores can't each show a different process ([atrans.md](atrans.md#limitations)).
- **No DMA into user buffers.** DMA through the window would follow
  whichever process is current.
- **The upper 8 MiB of a 16 MiB chip is a special case** (the high pool,
  [memory.md](memory.md#the-high-pool)). The kernel can't map it linearly,
  because two of the four windows are kept free for processes.

## The idea

A pointer is only a problem when memory moves. A pointer stored in data
still holds the old address, and no one can find it afterwards to fix it,
because a word on the heap that holds 0x11000040 could be a pointer or an
integer. ATRANS avoids the problem by never letting the addresses change.

Offset processes avoid it by never storing an address. Every data pointer,
in a register or in memory, is an offset from the start of the process's
block. One register, r9, holds the block's base. The compiler makes every
load and store add r9. Moving the process is a copy of the block, then a
new r9.

The rule is strict and simple to check:

> At every instruction boundary, only r9 and sp hold data addresses.
> Every other register and every word of memory holds offsets.

So the kernel can stop a process at any instruction, copy its block, fix r9,
sp and PSPLIM in each of its threads, and let it run on.

Protection stays with the MPU. The rule makes a program movable. It doesn't
make it safe, and doesn't have to: the MPU keeps every process inside its
block, as now. A program that breaks the rule can only break itself, for
example by crashing after a move.

## The ABI

### Registers

- **r9: the base.** The ARM ABI calls r9 SB, the static base, and reserves
  it for a platform use like this one. Programs never write it. The kernel
  sets it at exec and changes it when it moves the process. GCC reserves it
  with `-ffixed-r9`, LLVM (Rust) with `+reserve-r9`.
- **sp: absolute.** The hardware stacks exception frames through sp, so sp
  must be a real address. The kernel rebases it, with PSPLIM, on a move.
- **Everything else holds offsets, or values that aren't addresses.**
- **Code addresses are absolute.** Return addresses, function pointers and
  signal handlers are real addresses in the text, which doesn't move (see
  "Text").

### The block

```
r9 ──► ┌──────────────┐ offset 0
       │ guard        │  belongs to whatever lies below; outside the MPU region
       ├──────────────┤ offset GUARD: the block starts here
       │ TLS word     │  read-only for user mode (MPU region 1), as now
       │ stack ↓      │
       │ ELF headers, .tdata, init arrays, .rodata, .data, .bss
       │ heap → brk   │
       │ mmap pages   │
       └──────────────┘ offset GUARD + size
```

r9 points GUARD bytes (a few KiB) below the block's first byte. Null and small offsets
from null land below the block, outside the process's MPU region, and fault.
The guard costs no memory: those addresses are simply another block's, or
nothing's. The block is in the kernel's linear, cached map of PSRAM.

### Pointers

- **Globals:** data is linked at small addresses (from GUARD upwards), so
  the address of a global is already its offset. It needs no relocation.
- **Locals:** a pointer to a local is `sp - r9 + imm`. The compiler makes it
  from sp in a single instruction (`sub rX, sp, r9`), so it is an offset as
  soon as it exists.
- **Heap:** `brk` and `mmap` return offsets.
- **Comparisons and differences** work unchanged: offsets are canonical.

### Text

- Each binary's text is loaded once, at an address the kernel chooses, and
  shared by every process running it, as ATRANS v3 shares it now.
- The text is **pinned** while any process runs it. Return addresses and
  function pointers in every process's stack and heap point into it.
- Different binaries' text sits at different addresses, so a switch remaps
  nothing.
- The text holds only code and data reached PC-relatively. **`.rodata`
  moves into the block** and is copied for each process. Code passes
  pointers to string literals and const tables (`printf`'s format, applet
  names), and every data pointer has to be an offset (see "Costs").
- The SRAM text ([atrans.md](atrans.md#the-sram-text)) stays as it is: code
  at a fixed address.

### The binary

- A static ELF executable, marked as an offset program by an ELF note.
- Compiled without PIC. Data segments are linked from GUARD upwards, so a
  data address in the code is already an offset and needs no relocation.
- The text is linked at a placeholder address and the binary keeps its
  relocations (`ld --emit-relocs`). The loader applies the ones that point
  into the text (`R_ARM_ABS32`, `R_ARM_THM_MOVW_ABS_NC`,
  `R_ARM_THM_MOVT_ABS`): in the text once, when it loads it, and in the data
  (function pointer tables) at each exec.
- Thumb-2 for ARMv7E-M, soft-float EABI, as now.

### What the kernel passes

Every user address the kernel hands to a process, or reads back from one, is
an offset:

- argv, envp and auxv (`AT_PHDR`, `AT_RANDOM`, ...)
- `brk` and `mmap` results
- the `siginfo` and `ucontext` pointers given to a signal handler, and the
  sp saved in `ucontext` (sp is saved as an offset)
- `clone`'s child stack and TLS
- `sigaltstack`
- futex addresses

Pointers that go into system calls are converted in one place: the uaccess
helpers (`copy_from_user`, `get_user`, `put_user`, `strncpy_from_user`,
the futex operations) add the base. Pointers nested in structures (iovec,
msghdr, ioctl arguments) are read through the same helpers, so they need
nothing more.

## The toolchain

Four compilers make the system's programs, and all four have to follow the
rule:

| Compiler | Runs on | Produces | Builds |
|---|---|---|---|
| GCC 15 (`atrans-gcc`) | the host (the build container) | assembly, then objects | musl, busybox, the Buildroot packages, tinyrust's `librsrt.a` |
| rustc (LLVM) | the host | objects (assembly on request) | claude-guest-mcp, the tinyrust compiler binary |
| tcc | the board (and the host) | objects directly; it is also the board's linker | programs built on the board |
| tinyrust | the board (and the host) | objects directly, linked by tcc | Rust programs built on the board, its `libstd.a` |

The change to the code is the same whichever compiler made it ("The
rewrite", below). Where it happens is open: in each compiler (option A), or
in one tool that rewrites object files at link time (option B). Phase 0
needs neither, and the choice is made after it.

### The rewrite

GCC can't compile for this ABI by itself. Clang's `-frwpi` comes closest:
it reaches globals relative to r9, but the pointers it stores are still
absolute, so data still can't move. So every load and store that doesn't go
through sp is rewritten, the way software fault isolation systems (Native
Client, for one) rewrite compiler output. The compiler only has to leave r9
alone.

| The compiler wrote | Rewritten | Extra |
|---|---|---|
| `ldr r0, [r1]` | `ldr r0, [r9, r1]` | none |
| `ldr r0, [r1, #8]` | `add r0, r1, #8` · `ldr r0, [r9, r0]` | +1 (the destination is the temporary) |
| `str r0, [r1, #8]` | `add r1, r1, #8` · `str r0, [r9, r1]` · `sub r1, r1, #8` | +2 (r1 stays an offset throughout) |
| `ldr r0, [r1, r2, lsl #2]` | `add r0, r1, r2, lsl #2` · `ldr r0, [r9, r0]` | +1 |
| `ldr r0, [r1], #4` | `ldr r0, [r9, r1]` · `add r1, r1, #4` | +1 |
| `ldm r1, {r2-r4}`, `ldrd`, `strd`, `stm` | one `ldr`/`str` per register, through r9 | per register |
| `ldrex`, `strex` | the address in a scratch register for one instruction; an interrupted attempt fails and retries | +1 to +3 |
| `add r0, sp, #16`, `mov r11, sp` | `sub r0, sp, r9` · `add r0, r0, #16` | +1 |
| `mov sp, r0` | `add sp, r9, r0` | none |
| `ldr r0, [sp, #12]`, `push`, `pop` | unchanged | none |

Thumb-2 has `[Rn, Rm]` and `[Rn, Rm, lsl #n]` forms for every plain load
and store (word, halfword, byte, signed), so a dereference needs nothing
more. The rare case with no free register (`str r1, [r1, #8]`) spills one
around the access. A frame pointer made from sp becomes an offset like any
other sp-derived value, so code that reaches its locals through a frame
pointer pays the +1 on each. tcc does that (r11), so tcc's locals cost more
than GCC's. Whatever can't be rewritten is refused, with its place.

### Option A: in each compiler

- **GCC:** an assembly rewriter in the `atrans-gcc` wrapper: `gcc -S
  -ffixed-r9`, the rewriter, then `as`. Buildroot's packages, musl and
  busybox need no changes of their own. Hand-written assembly (musl's `.s`
  files, inline asm) goes through the same rewriter.
- **rustc:** cargo builds every crate, `std` included, into objects. To get
  one assembly file per program: `-Z build-std`, fat LTO, one codegen unit,
  `--emit=asm`, then the same rewriter, with `+reserve-r9` in
  `thumbv7em-atrans-linux-musleabi.json`. It's a heavier build, but only a
  few programs are cross-built in Rust.
- **tcc:** it writes machine code itself, so its ARM code generator
  (`arm-gen.c`, through `tcc/patches/`) emits the forms. Loads and stores
  go through a few routines there. Its built-in assembler (`.S` files,
  inline asm) needs the same rewrite, or must refuse what doesn't conform.
  Its register allocator uses only r0–r3 and r12 (and r11 as the frame
  pointer), so r9 is already free.
- **tinyrust:** the same forms in its code generator, and a new target next
  to `thumbv7em-atrans-linux-musleabi`. Not yet sized: its code generator
  hasn't been read for this.

For: each compiler can choose its code with the rule in mind (an addressing
mode that avoids the displacement temporary, for example), so the code can
be a little faster than a rewrite of finished output. Each piece is small.

Against: four pieces of work in four code bases, two of them compiler forks
to keep up. And **mixed links**: tcc links musl built by GCC, and tinyrust
links its own `libstd.a` with `librsrt.a` built by GCC or tcc. One
unconverted object in a link breaks the rule silently. Each compiler has to
mark its objects, and the link has to set the binary's note only when every
input carries the mark.

### Option B: one object-file rewriter, at link time

One tool takes every input of a link (objects and archive members), rewrites
its code, and hands the result to the linker. On the host it's a linker
wrapper. On the board it runs inside tcc's link, which links everything
built there. It would be written in C, small enough to run on the board.

What the compilers still have to do: leave r9 alone. That's `-ffixed-r9`
for GCC and `+reserve-r9` for LLVM. tcc already leaves it alone. tinyrust is
to be checked.

What the tool has to handle. Expanding an instruction moves everything
after it, and the assembler has already resolved a section's internal
PC-relative references, so the tool has to find and fix them itself:

- telling code from data in a section: the `$t` and `$d` mapping symbols.
  GCC and LLVM emit them; tcc's and tinyrust's objects are to be checked.
- branches, with their limits. `cbz` and `cbnz` reach only 126 bytes
  forward, and a 16-bit conditional branch ±256 bytes. A branch that no
  longer reaches becomes a longer form or a branch around.
- IT blocks: an expanded instruction inside one can overflow its four
  instructions, so the block is split or turned into a branch.
- literal-pool loads (`ldr rX, [pc, #imm]`, 4 KiB reach) and `adr`
- `tbb` and `tbh` jump tables, whose entries are distances in the code
- symbol values, relocation offsets, `.ARM.exidx` ranges and debug
  information (or debug information dropped)

For:

- one tool for all four compilers, and no compiler forks
- a normal `cargo build` for Rust, with no LTO-to-assembly detour
- prebuilt archives covered as they are
- **mixed links can't happen:** every input goes through the tool at the
  link, so an unconverted object can't get in

Against: it's the single hardest piece, a Thumb-2 binary rewriter with
all of the above, and a bug in it shows up as a wrong program rather than
a compile error. The code is a little slower than option A's could be,
since the compiler made its choices without knowing about the rule.

### The choice

Phase 0 uses a quick assembly rewriter on GCC's output either way: it only
has to produce the overhead number. After phase 0, choose between A and B,
with two facts checked first: whether tcc's and tinyrust's objects carry
mapping symbols, and whether tinyrust leaves r9 free. The current leaning is
option B, for the single tool and because it rules out mixed links.

### The check

`atrans/check-atrans.py` learns the offset contract: no load or store
through a register other than r9 (as `[r9, rX]`) or sp, no write to r9,
sp set only from r9 plus a register, and the ELF layout above. It runs on
every final binary the build makes, whatever compiler made it. It catches
rewriter mistakes and unconverted hand-written assembly. It isn't a
security check: the MPU is that.

## The kernel

Offset processes are a third kind, next to FDPIC and ATRANS, while
everything is converted. Most of the work is in
`linux/drivers/rp2350/rp2350-atrans*.c` and `linux/include/asm/`.

- **The loader:** recognises the note, takes a block from the pool, copies
  the data in (with `.rodata`), loads the text once per binary and applies
  its relocations, builds the initial stack with offsets, and starts the
  thread with r9 = block - GUARD and sp at the stack's top.
- **The switch:** r9 is restored with the other registers, so there is
  nothing to do for it. The MPU regions (the block, the TLS word, the text,
  the SRAM text) are written at the block's real address. There is no
  ATRANS write and no cache flush, in either direction.
- **uaccess:** the helpers add the base and check against the block, where
  they now check against the window (`access_ok`, `rp2350_atrans_ro()`).
- **fork:** copies the block's used part to a new block (as "fork copies
  only what is in use" does now), shares the text, and gives the child its
  own r9, sp and PSPLIM.
- **Moving a process** (growth by copy, compaction, swap back in at another
  address): copy, then fix r9, sp and PSPLIM in every thread. Allowed at any
  instruction. The kernel is uniprocessor and not preemptible, so no thread
  of the process runs during the move.
- **Growth:** no 4 MiB cap. A block grows in place or moves, up to what the
  pool can give.
- **Signals:** the frame is built on the user stack as now, but the
  pointers passed to the handler are offsets, and the sp saved in the frame
  is an offset. `sigreturn` converts it back.
- **Threads:** `clone` with `CLONE_VM` shares the block and r9. The child
  stack and TLS arrive as offsets.
- **mmap:** anonymous and private file mappings are pages in the block, as
  now, returned as offsets.
- **Swap** ([atrans-swap.md](atrans-swap.md)): unchanged, except that a
  process can come back anywhere.
- **`/proc`:** reports blocks and offsets.

While ATRANS processes still exist, offset blocks live only in the kernel's
linear 8 MiB. They have no window, so they can't use the high pool.

## musl

- `_start`: nothing to set up. The kernel gives it r9.
- `__aeabi_read_tp`: a load from r9 + GUARD. The TLS word holds an offset.
- `setjmp`, `longjmp` and `sigsetjmp` save sp as an offset (`sp - r9`) and
  restore it as `r9 + offset`.
- `clone` and thread start: the stack is an offset.
- Everything else is C, or assembly that the rewriter takes.

## What works and what doesn't

| | Offset processes | Now (ATRANS) |
|---|---|---|
| fork | yes: copy, then new registers | yes: copy |
| vfork, exec | yes | yes |
| threads | yes | yes |
| brk, anonymous and private `mmap` | yes, with no 4 MiB cap | yes, up to 4 MiB |
| swap back in at another address | yes | yes |
| compaction | data blocks yes; text pinned while in use | data and text |
| DMA into user buffers | possible: buffers have real addresses while the block stays put | no |
| two cores running processes | possible later: each core has its own r9 and MPU | no |
| writable `MAP_SHARED`, SysV shm, process-shared futexes | no: a process reaches only its own block | no |
| shared libraries, `dlopen` | no | no |
| `mprotect` | no | no |

## Costs

### CPU

Every load and store through a pointer pays the rewriter's extra
instructions: none for `[r1]`, one for a load with a displacement, two for a
store with one. Locals on the stack cost nothing. The total depends on how
pointer-heavy the code is. Nobody has measured it on the M33. Phase 0 does
that, before anything else is built.

### RAM: `.rodata` is copied

Today a binary's `.rodata` lives in its shared text. Here each process
carries its own copy. For `busybox-atrans`, built from this tree:

| Section | Size | Now | Offset processes |
|---|---|---|---|
| `.text` | 388 KiB | shared | shared |
| `.rodata` | 83 KiB | shared | per process |
| `.data` + `.bss` | 6.6 KiB | per process | per process |

So a busybox process's own static data grows from about 7 KiB to about
90 KiB. Ten busybox processes (shells, ssh sessions, tmux panes, daemons)
cost about 0.8 MiB more than today: about 10% of an 8 MiB chip, 5% of a
16 MiB one. 57% of that `.rodata` is strings. A scan of the disassembly
found about 20% used only inside the function that loads it, which could
stay in the text. Ways to win the rest back are under "Decisions for
later".

### Text is pinned

Today the pool can move a text block that isn't current. Here a text block
can't move while any process runs that binary. To keep pinned text from
fragmenting the memory that does move, text is allocated from the top of
the pool and data from the bottom. Binaries in the xip romfs run their text
from flash and take no PSRAM at all.

## The order

Each phase ends with something measured on the board.

### Phase 0: measure the cost, with no kernel change

With r9 = 0, an offset is an address, and a rewritten program runs as an
ordinary ATRANS process on today's kernel. `[r9, r1]` is `[r1]`, and
`sub rX, sp, r9` is sp. So the rewriter can be built and measured before
the kernel changes at all.

1. Write a quick assembly rewriter for GCC's Thumb-2 output. It's for the
   measurement only, whichever option is chosen later.
2. Build CoreMark, Lua and busybox through it with `-ffixed-r9`, linked as
   ATRANS v3 programs, with `_start` setting r9 to 0.
3. Run them on the board next to the unrewritten builds:
   `tools/perf-bench.py`, CoreMark, the Lua and `ash` benchmarks.

Exit: the slowdown per benchmark, and the code-size growth. That number
decides whether the rest is worth doing.

### Phase 1: the toolchain

1. Choose option A or B ("The toolchain").
2. Option A: the rewriter inside `atrans-gcc`, covering musl's assembly and
   the packages' inline assembly. Option B: the object-file rewriter as the
   host's linker wrapper.
3. The offset contract in `check-atrans.py`.
4. The whole ATRANS userland built through it, still with r9 = 0, and
   still running on today's kernel. `atrans/test-qemu.sh` and the board's
   tests pass.

Exit: a full userland that follows the rule, checked on every binary.

### Phase 2: the kernel

1. The loader, the new link script, and the musl changes.
2. Switch, uaccess, signals, clone, brk and mmap.
3. fork and moving a process. A test moves a process while it runs
   (compaction forced from `/proc`) and checks that it carries on correctly.
4. Swap back in at another address.

Exit: busybox, dropbear, tmux and tcc run as offset processes beside ATRANS
ones. The pipe round trip between two offset processes is measured against
0.26 ms (ATRANS) and 0.07 ms (FDPIC).

### Phase 3: everything converted

1. tcc, then tinyrust. Option A: their code generators. Option B: the
   object-file rewriter inside tcc's link, plus r9 left free in tinyrust.
2. Every ATRANS program rebuilt as an offset program.

Exit: no ATRANS process left in a normal boot.

### Phase 4: retire ATRANS

1. Leave the QMI's translation at its reset state: the RP2350 datasheet
   (figure 140) maps each window 1:1, so PSRAM is linear at 0x11000000.
   On an 8 MiB chip, set SIZE to 0 for ATRANS6 and ATRANS7, so the upper
   half's alias becomes a bus error.
2. Move the kernel's RAM from 0x11400000 to 0x11000000, at the chip's full
   size. The high pool goes away.
3. Remove the window switching and its cache rules.

Exit: 8 MiB and 16 MiB chips run the same way, with all their PSRAM
linear and cached.

Two cores running processes would come after this, as its own plan.

## Decisions for later

- **Where the rewrite happens:** in each compiler (option A) or one
  object-file rewriter at link time (option B). The leaning is B. Decided
  after phase 0 ("The choice").
- **Sharing `.rodata` again.** Two options. Leave the never-escaping part in
  the text: about 20% of busybox's, so it helps a little. Or tagged
  pointers: small values are offsets, large ones are absolute, and the
  dereference checks which. That keeps all of `.rodata` shared, but each new
  pointer then costs about 3–4 instructions instead of 1. Phase 0's numbers
  decide whether that's affordable.
- **A second reserved register** (r11) holding base + offset, which the
  kernel also rebases. Several fields of one structure would then cost one
  `add` instead of one each, and stores would get cheaper. GCC can reserve
  r11 (`-ffixed-r11`). LLVM's ARM backend reserves only r9
  (`+reserve-r9`), so Rust would need an LLVM patch.
  Phase 0 can measure both.
- **Masking instead of adding** (`bfi`, keeping a pointer's low bits and
  taking the high bits from the base). Stored pointers could then stay
  absolute and be fixed when used. But blocks must be aligned to their size
  rounded up to a power of two, and pointer comparisons need masking first.
- **Movable text:** returns and indirect calls masked into the text's
  current location, the way software fault isolation confines code. That
  costs a reserved register and an instruction per return. Only worth it if
  pinned text turns out to fragment the pool.

## Risks

- **The slowdown is unknown** until phase 0. Pointer-chasing code (lists,
  trees, interpreters) pays the most.
- **Rewriter coverage.** Inline assembly in packages, and compiler output
  the rewriter didn't expect. The check catches what slips through, at build
  time rather than as a crash.
- **Option B's difficulty.** Thumb-2 binary rewriting (branch ranges, IT
  blocks, literal pools, jump tables) is the hardest single piece of the
  plan, and its bugs produce wrong programs, not build errors. It needs its
  own test corpus: every compiler's output, rewritten and run against the
  unrewritten program's results.
- **Register pressure.** Losing r9 costs a little in register-hungry code.
- **RAM for `.rodata`,** above.
