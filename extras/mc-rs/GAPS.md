# rsc gaps found porting mc

Each gap is something rustc 1.97 accepts that rsc (plan head b5171d0e)
rejects, miscompiles or crashes on. Each one has a minimal repro in
`~/.cache/rsc-share/mc-NAME/` (repro.rs, expected.stdout from rustc,
rsc.stderr) and a queue item. The port works around each one, with a
`// rsc gap Gn:` comment at the spot.

| Item | Owner | Gap | Workaround | Hits |
|---|---|---|---|---|
| G224 | L | `<[T]>::split(pred)` on slices is missing (`str::split` works) | `util::split_bytes`, a 12-line loop | 2 (path_normalize, dlg_query) |
| G225 | S | `(if c { 512 } else { w }) as usize`: rsc types the literal from the cast target and reports E0308; rustc takes the cast target only as a hint | the if/else gets its own `let`, then the cast | 1 (Ui::text) |
| G226 | S | no `extern "C" fn` definitions and no C fn pointer types, so no signal handlers | resizes are found by polling the terminal size every 500 ms while waiting for a key; SIGTERM/SIGHUP keep their default action (the terminal stays raw if mc is killed) | 1 (screen.rs, keys.rs) |
| G227 | L | `char::encode_utf8` is missing | `util::utf8_push` (the C version had its own encoder anyway) | 0 in the port (found by a probe) |
| G228 | C | (info) the whole 6.7k-line crate peaks at 3320 KiB, above the 2.5 MB ceiling for small programs; user crates have no separate compilation, so it can't be built in pieces | none needed when the pool has room: the build takes a 2660 KiB data block. Deferred: large programs are out of the 2.5 MB target | build |
| G230 | C | a board compile started with 1004 KiB largest free in the ATRANS pool hung the board (off the network, probe reset needed) instead of failing with ENOMEM or an OOM kill | check `/proc/atrans` first and start only with the data block plus ~200 KiB free (2860 KiB for this port) | build |

## Building it on the board

`./build.sh` on the board (rsc from `rsc/harness/pack-board.sh`, plan
head b5171d0e):

| | rsc, whole port | tcc, C mc (`c-ref/`) |
|---|---|---|
| time | 39.5 s | 16 s (one file at a time) |
| peak memory | 3172 KiB max RSS (armrun: 3320 KiB, 2660 KiB data block) | 1.2 MB per file |
| functions | 886 | |
| text | 90.4 KB, plus 20.3 KB rodata | 85.4 KB, plus 7.3 KB rodata |
| binary | 209,101 bytes | 185,225 bytes |

Without the user menu (usermenu.rs) the port compiles in 33 s and 2976
KiB. Splitting the crate would not bring it under 2.5 MB: mc without the
viewer still needs 2980 KiB, and the viewer alone 2608 KiB.

On the board, the mc-rs that rsc built and the tcc-built C mc write the
same bytes to the terminal (97,597 bytes for script 2) and leave the same
files, under the same scripts as on the Mac. They respond about as fast:
6.9 s against 7.2 s for script 2's 75 steps over ssh, 5.3 s against 5.7 s
for script 3.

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

The gap workarounds are small: about 30 lines in all (split_bytes, the
extra `let`, the size polling in keys.rs). The one visible cost is G226:
mc notices a resize up to half a second late, wakes twice a second while
idle, and can't restore the terminal on SIGTERM/SIGHUP.

The by-design workarounds cost more. sys.rs, os_linux.rs and the
byte-buffer struct readers are about 500 lines that std's fs, Path and
Command would make unnecessary. G228 and G230 cost nothing in the code,
but a board build needs a quiet pool.
