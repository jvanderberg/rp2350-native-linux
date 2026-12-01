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

All small: about 30 lines in all (split_bytes, the extra `let`, the size
polling in keys.rs). The one visible cost is G226: mc notices a resize up
to half a second late, wakes twice a second while idle, and can't restore
the terminal on SIGTERM/SIGHUP.
