# tinyrust gaps found porting mc

Each gap is something rustc 1.97 accepts that tinyrust (plan head b5171d0e)
rejected, miscompiled or crashed on. Each one has a minimal repro in
`~/.cache/tinyrust-share/mc-NAME/` (repro.rs, expected.stdout from rustc,
tinyrust.stderr) and a queue item.

| Item | Owner | Gap | Fixed | Workaround it replaced |
|---|---|---|---|---|
| G224 | L | `<[T]>::split(pred)` on slices was missing (`str::split` worked) | 02cce976 (also `rsplit`, `splitn`) | `util::split_bytes`, a 12-line loop, in 3 places |
| G225 | S | `(if c { 512 } else { w }) as usize`: tinyrust typed the literal from the cast target and reported E0308; rustc takes the cast target only as a hint | 06a96406 | the if/else in its own `let` (Ui::text) |
| G226 | S | no `extern "C" fn` definitions and no C fn pointer types, so no signal handlers | cf4c9648 | polling the terminal size every 500 ms; SIGTERM/SIGHUP left the terminal raw |
| G227 | L | `char::encode_utf8` was missing | 02cce976 | none (`util::utf8_push` stays: C has the same encoder, and screen cells are `u32`s that need not be valid `char`s) |
| G228 | C | (info, deferred) the whole 6.7k-line crate peaks well above the 2.5 MB ceiling for small programs; user crates have no separate compilation, so it can't be built in pieces | | none: a board build needs a big enough pool |
| G230 | C | a board compile started with 1004 KiB largest free in the ATRANS pool hung the board (off the network, probe reset needed) instead of failing with ENOMEM or an OOM kill | | check `/proc/atrans` first; start only with the data block plus ~200 KiB free |

The port now has no `// tinyrust gap` workarounds. Since merging the plan at
02cce976 it uses slice `split`, the one-expression cast, and SIGWINCH,
SIGTERM and SIGHUP handlers as in C: they set `static mut` flags that
key_get turns into K_RESIZE and K_QUIT. Those fixes were checked:

- **Mac (rustc):** the three scripts give the same screens and files as C
  mc. Script 3's terminal output is byte-identical; scripts 1 and 2
  differ only where the Mac's free disk space changed between runs.
  sigtest.py (resize the pty, then SIGTERM) gives the same result for C
  and Rust: an immediate redraw at 100x30, then a restored terminal and
  exit status 0.
- **Board:** built on the board by tinyrust (below). The binary is
  bit-identical to one built on the Mac by the same tinyrust (tinyrust-host, linked
  with the board's tcc). It writes the same bytes as the tcc-built C mc
  for scripts 2 and 3 (97,597 and 40,460 bytes) and leaves the same
  files. Over `ssh -tt` it redraws at the new size after a window change
  and exits 0 with the terminal restored on SIGTERM, as C mc does. The
  old build, without handlers, dies on SIGTERM (status 255) and leaves
  the terminal raw.

## Building it on the board

`./build.sh` on the board (tinyrust from `tinyrust/harness/pack-board.sh`):

| | tinyrust, port before the fixes (b5171d0e) | tinyrust, with the fixes (02cce976) | tcc, C mc (`c-ref/`) |
|---|---|---|---|
| time | 39.5 s | 36.7 s | 16 s (one file at a time) |
| peak memory | 3172 KiB (board); armrun 3320 KiB, 2660 KiB data block | 3108 KiB (board, heap 2044 KiB); armrun 3400 KiB, 2740 KiB data block | 1.2 MB per file |
| functions | 886 | 898 | |
| own code | 96,966 bytes text | 97,694 bytes text, 22,604 rodata | 85,438 text, 7,323 rodata |
| binary | 209,101 bytes | 211,430 bytes | 185,225 bytes |

The fixed source needs 80 KiB more at peak and 728 bytes more text than
the old one: 12 more functions, from the slice `split` closures and the
two signal handlers. The plan merge itself didn't change the peak for
the old source. armrun figures are with `TINYRUST_TMP` set, as on the board;
without it they are about 250 KiB higher.

The board compile with the fixes needs a big pool: armrun's 2740 KiB
data block plus slack. It ran after a reboot. On the board the peak was
lower than armrun's (3108 against 3400 KiB), as it was before the fixes
(3172 against 3320).

Without the user menu (usermenu.rs) the old port compiled in 33 s and
2976 KiB. Splitting the crate would not bring it under 2.5 MB: mc
without the viewer still needs 2980 KiB, and the viewer alone 2608 KiB.

On the board, the mc-rs that tinyrust built and the tcc-built C mc respond
about as fast: 6.9 s against 7.2 s for script 2's 75 steps over ssh,
5.3 s against 5.7 s for script 3.

## Not gaps (by design, worked around)

- `std::process::Command`: fork, execvp and waitpid through `extern "C"`
  (run.rs).
- `fs::read_dir`, `create_dir`, `OpenOptions`, `Path`/`PathBuf` (not
  landed yet): opendir/readdir, mkdir, creat and plain byte-string paths
  through `extern "C"` (sys.rs). Paths are bytes anyway, because the
  board's FAT card hands out ISO 8859-1 names.
- No `#[repr(C)]` structs for `extern "C"`: struct stat, termios,
  statvfs, dirent and winsize are byte buffers read at musl's offsets
  (os_linux.rs).
- No variadic `extern "C"` declarations: `open` is declared with two
  arguments (no O_CREAT), and files are created with `creat`. ioctl is
  declared with three; on the board's EABI a variadic call passes them
  the same way.
- `Instant`: clock_gettime through `extern "C"` (sys::now_us).

## What the workarounds cost

The gap workarounds are gone. sys.rs, os_linux.rs and the byte-buffer
struct readers, about 500 lines, are what std's fs, Path and Command
would make unnecessary. G228 and G230 cost nothing in the code, but a
board build needs a quiet pool.
