# rsc M6: codegen as its own phase (item C-P1)

C, 2026-11-30, at rsc6/codegen b229774d: T1-free, C5, lazy impls and lazy
scopes in; 64 KiB stack. The question was whether codegen should run as a
separate process, so that programs whose peak is in codegen (many_blocks was
the example) fit the user's 2.5 MB ceiling. Short answer:

- **many_blocks doesn't peak in codegen.** It peaks in the IR builder, with
  one 2,000-block fn. No phase split helps it (section 3).
- **The largest lever isn't in rsc.** It's the kernel's block growth. With
  `kernel-growth/grow-eighth.patch` (which I measured, not flashed), 22 of
  the 24 programs over the ceiling fit (section 1).
- **Codegen as its own phase, in the same process, is worth doing** after
  that, or instead of it if the patch isn't flashed. Codegen state is
  130–360 KiB of each over-budget program's peak, held on top of all of
  sema's tables (section 2). A separate process costs more text and gains
  little over an in-process phase (section 4).

All figures are from `harness/memcheck.sh` (armrun -atrans: the board
kernel's ATRANS block, emulated) and, for where the heap goes, the heapsnap
interposer on rsc-host (host sizes, 64-bit). The board's heap peaks are
within a few percent of the host's live peaks on these programs.

## 1. Where the 24 over-budget programs' memory goes

Peak = text (636 KiB, shared) + the data block's high-water. The block holds
the 64 KiB stack, data/bss, brk room, the heap's mmaps, the holes between
them, and the kernel's growth slack.

| program | peak | block | heap peak | block over heap |
|---|---|---|---|---|
| real_calc | 2636 | 2000 | 1144 | 856 |
| real_cal | 2588 | 1952 | 1156 | 796 |
| ord_traits | 2576 | 1940 | 1168 | 772 |
| real_adventure | 2684 | 2048 | 1436 | 612 |
| real_traits_math | 2684 | 2048 | 1548 | 500 |
| std_btree | 2684 | 2048 | 1700 | 348 |
| many_blocks | 4732 | 4096 (the window) | 3404 | |

(the other 17: block 1940–2048 KiB, heap 1172–1472 KiB)

- **The 1.5× growth step dominates.** `grow_target` grows a block to
  max(need + 32 KiB, 1.5 × old), capped at need's power of two. Once a
  compile needs a little over ~1.4 MiB of block, the block steps to
  ~2 MiB, and ru_maxrss counts all of it.
- **Under grow-eighth.patch** (need + max(32 KiB, old/8); `memcheck.sh`
  with `ATRANS_MODE=-atrans8`):

  | | today | grow-eighth |
  |---|---|---|
  | over 2560 KiB | 24 of 523 | **2** (many_blocks, std_btree) |
  | median peak | 1620 KiB | 1388 KiB |
  | p90 | 2172 KiB | 1796 KiB |
  | hello_board | 1404 | 1232 |
  | real_calc | 2636 | 2188 |
  | real_traits_math | 2684 | 2404 |

  That is the user's change, and it's the user's call (C-R1 waits on it).
  The numbers are here so the decision has them.

## 2. The heap at the peak (host, heapsnap)

By owner, KiB, at each program's live-heap peak:

| program | live | codegen of the body | IR in flight + mono | object | std import | sema tables |
|---|---|---|---|---|---|---|
| real_adventure | 1469 | 358 | 674 | 54 | 235 | 95 |
| real_wa_hexdump | 1498 | 364 | 708 | 52 | 237 | 89 |
| real_huffman | 1374 | 281 | 608 | 54 | 279 | 99 |
| real_calc | 1199 | 187 | 596 | 52 | 237 | 90 |
| std_iter_adapters | 1502 | 138 | 1001 | 57 | 170 | 91 |
| real_traits_math | 1659 | 193 | 1055 | 51 | 179 | 117 |
| std_btree | 1850 | 294 | 1250 | 0 | 170 | 112 |

(all 24: `~/.cache/rsc-share/c-p1-codegen-phase/phases.txt`, with memcheck's res files today and under grow-eighth; the categories are
mono-others' phase.py)

- **22 of the 23 ports and std tests peak inside isel** (`lower_body_lir`,
  the body being lowered), with the whole front end live: sema's tables,
  std's import, the instance tables, and the IR still waiting. real_json
  (like many_blocks) peaks in `ir::build`'s `finish`.
- "IR in flight + mono" is mostly not one body. For std_btree it's
  `Fns.own` (one 256 KiB block of instance FnDefs), `Infos.own` (104 KiB),
  `Tcx::tys` (128 KiB) and the instance symbols: per-instance tables, which
  both phases need. For the ports it's the body's IR plus the decoded
  generic bodies being instantiated.
- **What a phase split removes from the peak:** the codegen column and the
  object (~190–420 KiB) from the front-end phase, and sema's tables, the
  std import and the IR (~500–1000 KiB) from the codegen phase. The peak
  becomes the larger of the two phases, not their sum at isel.

## 3. many_blocks: the IR builder, not codegen

One fn of ~2,000 blocks (300 steps, each an if/else or a match). The peak
(host 4.9 MB live; board heap 3.4 MB, block at the 4 MiB window) is inside
`ir::build`:

| site | host KiB |
|---|---|
| `B::new_block` (the block Vec, doubling: 3 live copies at the peak) | 1376 |
| `B::seal` (each block's statements, from binop/goto/cond/switch) | 1290 |
| `B::stmt` (temps, assigns) | 770 |
| `B::finish` | 422 |

The fix is in the IR builder's storage (a block is large and the Vec of
them doubles with old and new both live), not in codegen. Filed as its own
item.

## 4. Design: codegen after analysis, in the same process

**Today.** `Front::body` (driver.rs) hands each checked body to
`Session::add_body` as sema finishes it, so codegen runs inside analysis,
and both sets of state are live at every isel.

**Proposed.**
1. `Front::body` encodes each borrow-checked body with `encode_body` (on the
   board already, for the generic store: about 1/17 of the in-memory
   `Body`), appending it to a spill:
   - in memory below a threshold;
   - to a file next to the output above it (the board's SD card).
2. When analysis returns, drop everything of sema but what codegen reads:
   `Tcx` and the sources for panic locations. That frees sema's tables
   (scopes, impls, infos, traits, typeck scratch), std's import (Remap,
   the lazy readers) and the generic store.
3. Decode the spilled bodies one at a time and `add_body` each, then
   `finish`.

**What it costs.**
- Text: the spill loop and a writer for the file, perhaps 300–600 B.
  `encode_body` and `decode_body` are already in the board binary.
- Time: one encode and one decode per body. That's cheap next to isel.
- Memory: the spilled blobs (~1/17 of the IR; the board's SD card when
  they're large).

**What it needs to be correct.**
- Codegen reads only `Tcx`, the body and the sources. Session::add_body's
  signature says so today: `(tcx, body, srcs)`.
- Instances made during analysis are bodies like any other.
- `-Z emit=ir` and the `--emit=obj` order of functions must not change.
  Encode in the order they come and lower in that order.
- Diagnostics: codegen errors (`cg_err`) are reported after analysis's
  today. That stays the same.

**Why not a separate process.**
- The board would need the `.rmeta` writer (host-only today, ~10+ KiB of
  text) to hand `Tcx` across.
- It would also need an exec and a second read of std's import.
- It gains only a fresh block (no fragmentation from phase 1). An
  in-process phase gets most of it: the heap's freed chunks and munmapped
  blocks are reused by phase 2, and the block's high-water is the larger of
  the two phases.

**Expected.** About −190 to −420 KiB of heap at the peak of each of the 24
over-budget programs. Under today's growth rule that's enough to bring most
of the ports back under the 1.4 MiB step (block 1536 KiB, peak ~2.2 MB),
but not std_btree or many_blocks.

**Done (G190).** `Front::body` encodes each body into a spill of 32 KiB
chunks (in memory); `front_end` lowers them in order once analysis has
returned, freeing each chunk after it. Over the budget: 20 -> 7 programs
(real_adventure heap 1416 -> 1144 KiB, real_huffman 1284 -> 1036,
real_json and 12 others now under 2560 KiB); board text +1580 B. The spill
stays in memory: no program's spill was large enough to want the SD card.

## 5. Items

- **C (new): codegen after analysis** (section 4).
- **C (new): the IR builder's block storage** for fns of thousands of
  blocks (many_blocks, section 3).
- **User/coordinator:** `grow-eighth.patch` (section 1; C-R1 waits on it).
- Known, smaller: `BodyStore::at` is a Vec indexed by FnId (C4's pattern:
  it spans std's FnIds, ~12 KB).
