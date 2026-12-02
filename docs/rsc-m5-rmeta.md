# rsc M5 step 6: std on `.rmeta` (design note)

Workstream F (meta and codegen), for review by the coordinator, E (sema) and
H (std-lite) before code. Scope: plan 4.2 and M5 step 6 ("`.rmeta` plus the
SD IR store, with std moved onto it"), the format version the coordinator
asked for, where the files live and how rsc finds them, the staleness
check, and a text estimate.

## 1. What changes

Today std-lite is Rust source embedded in rsc (`sema/stdsrc.rs`, 9 files),
parsed and collected on every compile. After step 6 it is built once, on
the host, by `rsc-host` into two files:

- **`std.rmeta`**: the existing format (`meta/rmeta.rs`: strings, files,
  types, ADTs, fns, data, lang items, sema's trait and impl tables, the
  strings' index, and the IR blobs of generic and `#[inline]` fns), plus
  the header of section 3;
- **`libstd.a`**: std's non-generic code. It is an ordinary object
  archive, one member per fn (section 5), with Global symbols under the
  names that user objects call. This needs the FnDef `exported` flag of rsc-m5-sema.md
  section 3, and stable symbol names: section 5.

A user compile reads `std.rmeta`'s index with `pread` (section 3 of the
format: the footer, then the trailer), imports the tables into its `Tcx`
(std's strings and fn symbol prefixes stay in the file: the strings'
index finds a string by hash, and each is read when first used),
fetches a generic body's blob when an instance needs it, and links
`libstd.a` next to `librsrt.a`. Embedded std stays the host's fallback
only while step 6 lands (section 6), and then goes.

## 2. Where the files live, and the lookup order

They go in the directory `librsrt.a` already comes from: `runtime_dir`
(driver.rs). All three files come from the same directory, never a mix:

1. `RSC_LIB=DIR`, if set;
2. `PREFIX/lib/rsc/` when rsc runs as `PREFIX/bin/rsc` (the rootfs:
   `/usr/bin/rsc` gives `/usr/lib/rsc/`);
3. `lib/` beside rsc anywhere else (the SD extras:
   `/mnt/sd/extras/rsc/rsc` gives `/mnt/sd/extras/rsc/lib/`);
4. without its own path, `/mnt/sd/extras/rsc/lib`.

The directory is resolved once per compile. A missing `std.rmeta` is an
error that names the path it looked at ("no std: DIR/std.rmeta"), not a
silent fallback, so a stray build can't use a different std from the one
it links. `pack-board.sh` and the SD extras install copy `std.rmeta` and
`libstd.a` with `rsc` and `librsrt.a`, made from the same tree.

## 3. The format version, and the header

The header is 24 bytes: the magic, unchanged, then three fields:

```text
"RSCMETA1"                    magic, unchanged
u32 format                    FORMAT: the encoding, bumped on any change
u32 flags                     bit 0: this is std
u64 build                     BUILD_ID of the rsc that wrote it (section 4)
...                           body blobs, sections, trailer, footer as today
```

The format number is a constant in `meta/rmeta.rs`, bumped by hand with
any change to the encoding of a section, a record or a blob. That includes
the encoder, so `meta/body.rs` changes count. A test pins the current
number next to a digest of a small encoded crate, so an encoding change
without a bump fails `cargo test`.

The reader checks, in order, and each failure is its own error:

| check | message |
|---|---|
| magic and footer | "DIR/std.rmeta: not an rsc metadata file" |
| `format == FORMAT` | "DIR/std.rmeta: format N, this rsc reads M: rebuild it" |
| `build == BUILD_ID` (std only) | "DIR/std.rmeta: from another rsc build (X, this is Y): rebuild std" |

G's `param_bounds` and E's statics changed the encoding without a bump.
That is fine, because no files exist yet. Step 6 starts at format 1.

## 4. Staleness: one build id for rsc, std.rmeta and libstd.a

The format number catches an encoding change. It doesn't catch the usual
stale case: an SD card with last week's `std.rmeta` and `libstd.a` and this
week's `rsc`, where std's source or rsc's layout or calling convention
changed. Then the index or the code no longer fits.

`BUILD_ID` is a 64-bit FNV-1a hash of rsc's own source (`rsc/src/**/*.rs`)
and std-lite's (`rsc/std/*.rs`), computed at build time. No crates are
involved: either a `build.rs` that walks the two trees and writes
`OUT_DIR/build_id.rs`, or a `const fn` over `include_bytes!` of the files
(their bytes are used only in const evaluation, so none reach the binary).
Any change to either tree means a new id. That is stricter than necessary,
but it is exact, and rebuilding std on the host takes a fraction of a
second.

- **std.rmeta** stores the id, and the reader compares it (section 3).
- **libstd.a** defines one data symbol, `rs_std_<16 hex digits of the
  id>`. Every user object that uses std references it, with one undefined
  symbol and one relocation. A stale `libstd.a` then fails at the link
  with "undefined symbol rs_std_…". rsc runs tcc, so it can recognize the
  name in tcc's error and say "libstd.a is from another rsc build:
  rebuild std". This catches a `libstd.a` that didn't come with its
  `std.rmeta`, which the index check can't see.

User `.rmeta` files (library crates on the board, M6 or later) carry the id
too. A dependency's id must equal the reading rsc's, for the same reason.

## 5. Symbols across crates

Today every symbol is local to one object (`rs.NAME`, `rs.drop.N`,
`rs.clone.N`). Across crates (as built):

- **Names are sema's, unchanged.** `unique_symbol` already makes each
  unique in its crate: a clash gets `.2`, `.3` (`String.PartialEq.eq.2`
  for the second impl's method). The names depend only on std's source
  and the collect order, so they are stable within one `BUILD_ID`. The
  coordinator's two collisions (a trait method against an inherent one,
  two impls for different instantiations) are such clashes.
- **Every fn std.o defines is Global** (`CgOpts::lib`): the non-generic
  fns, std's own instances (`rs.std.vec.Vec.push.inst`), and its glue
  (`rs.drop.31`, `rs.str_eq`). All of them are in libstd.a's index.
- **One member per fn.** tcc has no `--gc-sections`, but it loads an
  archive member only when it defines a symbol still undefined. So
  `libstd.a` holds one member per fn (`Obj::split`, `codegen/elf.rs`), and
  a program links only the std fns it reaches. As built: 98 members (90
  fns, 7 shared constants, the build id), 95958 B against 18894 B as one
  object. Linked against the 50 run-pass programs that use std, the text
  is 5.57 KiB smaller on average (3.3 to 6.4 KiB); programs that don't use
  std are unchanged. The split:
  - A *unit* is a symbol's bytes up to the next symbol in its section.
    Each Global (a fn) is its own member. A local (a string, a constant
    blob, an `rs_loc` record) that exactly one member references joins
    that member, to a fixpoint. A local that several reference becomes a
    Global `rs_std_<id>.<n>` in its own member, so the name can't clash
    with a user symbol and changes with the id. A local that nothing
    references is dropped.
  - Text keeps its offset mod 4 (literal pools), padded with `nop`; data
    keeps its alignment, up to 8.
  - In a library compile `define_fn` keeps calls between std's fns as
    relocations (`Obj::keep_calls`) instead of resolving them in place,
    since caller and callee may land in different members. The flag and
    the split are host-only (`cfg(not(feature = "board"))`): board text
    is unchanged.
  - `rs_std_<id>` is alone in its member, so the staleness check of
    section 4 is the same. `driver::tests::libstd_members_resolve` checks
    that every undefined `rs.*` name is defined once, that the id is
    alone, and that the index is right.
- **The user crate:** the import makes std's non-generic fns `Foreign`;
  instances of std generics are made locally, from the blobs, as local
  symbols. The import marks every std symbol used in `unique_symbol`
  (H), so no user name can take one.
- **Data** (std's string literals, `rs_loc` records) stays local to the
  object that uses it. Records in `libstd.a` point into its own strings.

## 6. The build, and the host

- `rsc-host -Z build-std -o DIR` compiles the std that rsc embeds today
  (`STD_FILES`: `rsc/std/NAME.rs` is `std::NAME`, and `std/host/` is
  never read), with an empty root crate and sema's `Options::lib` and
  `all_std`, and writes `DIR/std.rmeta` and `DIR/libstd.a`. rsc-host
  writes the archive itself, with the symbol index tcc needs
  (`codegen::elf::archive`), so the build has no `ar` step. `build.sh
  --board` and `pack-board.sh` run it, and so does the harness before its
  first compile (`RSC_LIB` points at the result).
- **The reader:** `meta::StdLib` (`open` checks the format, the std flag
  and the build id; `import`; `sema`; `body(f)` by the crate's fn id).
  `std.rmeta` is read whole (45 KiB today) through `Sys::read_file`; a
  `pread` in `Sys` waits until its size or the heap peak says so.
- **The host takes the same path,** so run-pass exercises the board's
  std: rsc-host reads `std.rmeta` and links `libstd.a`. Embedded source
  stays for one step as `-Z std=source`, to bisect, and is then removed
  (−20 KiB of board text: section 8).
- **The writer** (`RmetaWriter`) is host-only until library crates are
  built on the board: `#[cfg(not(feature = "board"))]`.

## 7. The IR store on SD

`meta::BodyStore` keeps the encoded generic bodies in memory, appended once
each and read back by offset. Behind the same interface the blobs can move
to a file once they pass a threshold:

- the file `/mnt/sd/.rsc-tmp/.rsc-PID.ir`, in the directory rsc already uses
  for its temporary object;
- moved at the threshold in one write, appended after, read with `pread`;
- removed at exit, and at the next start if a crash left it (by its PID's
  absence);
- no staleness question: it lives for one compile.

**Threshold:** 256 KiB (estimate), set from the store's bytes on the largest
programs (`-Z time-passes` reports them). Nothing in the corpus comes near
it yet, so the spill can wait until a program does. Its code is the file
half of `Pread` plus an append, about 0.3 KiB.

## 8. Text and time

Board text (measured where marked, otherwise estimated):

| | text |
|---|---:|
| `.rmeta` reader: open, import, fn and ADT records, a body blob, the sema section | **+9.1 KiB** (measured: a probe on the board build, 588264 → 597324) |
| sema: std's items, traits and impls from the index instead of collected source (E) | +2 to 5 KiB (estimate) |
| `Pread` over files, the header checks and their messages | +0.5 KiB |
| the writer | 0 (host-only) |
| embedded std source gone | **−20.2 KiB** (measured: 20239 bytes squeezed, as embedded today; raw 28451) |
| **net** | **about −6 to −9 KiB now** |

**As built** (board text, `build.sh --board`):

| step | text | delta |
|---|---:|---:|
| before (rsc/lower 574f3a7) | 588876 | |
| H's sema import merged (decoder 3848 B; the reader reachable) | 600084 | +11208 |
| the driver reads std.rmeta, links libstd.a | 602584 | +2500 |
| embedded std source out of the board build | 575828 | −26756 |
| **net** | | **−13048 B (−12.7 KiB)** |

More came out than the source's 20.2 KiB: on the board nothing parses
std any more, so what only that did is gone too. The host keeps the
source (`-Z build-std` compiles it, and `-Z std=source` for one step).
std.rmeta is 52896 B (with sema's section) and libstd.a 15888 B today
(per-fn members, section 5: 95958 B; only the members used are linked).

Step 4 measured +42 KiB for embedded std. That figure includes the
compiler code that came with it (the prelude, lang items, lazy bodies),
which stays. Only the source goes, at about 0.7 bytes of board text per
byte of std source. std-lite still grows in M5 and M6 (HashMap, iterators, `fmt`), so the
saving grows with it. The reader's cost doesn't.

Step 4 kept std embedded because of time (rsc-m5-sema.md section 3:
+180 ms, under the 300 ms rule). The reason to move now is text, with
230 KiB left for M5 and M6. Time per compile: hello's analysis with embedded std measured 209 ms
against 29 ms without (step 4). Reading the index is estimated at 50–100 ms
(rsc-m5-sema.md section 3), and linking `libstd.a` adds 50–150 ms to the
link (plan 4.1). Both are to be measured on the board at step 6.

## 9. Open questions

1. **The build id's input:** all of `rsc/src`, or only what decides
   layout, the calling convention, symbol names and the encoding? All of
   it is simpler and safe. It costs a std rebuild on every rsc change,
   which the build does anyway. Recommended: all of it.
2. **Symbol names** (section 5): settled. sema's names, unique by
   `unique_symbol`, every one std.o defines Global.
3. **`-Z std=source`** for one step, or straight to `.rmeta`?
   Recommended: one step, then delete it.
