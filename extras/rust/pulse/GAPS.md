# tinyrust gaps found porting pulse

Each gap is something rustc 1.97 accepts that tinyrust (plan head 5273d62f)
rejected. Each has a minimal repro in `~/.cache/tinyrust-share/pulse-NAME/`
(repro.rs, expected.stdout from rustc, tinyrust.stderr) and a queue item.
There were no miscompiles and no crashes: once it compiled, the tinyrust build
wrote the same bytes as C pulse and as rustc's build (below).

| Item | Owner | Gap | Hits | Workaround |
|---|---|---|---|---|
| G252 | L | `<[T]>::copy_within` is missing (E0599) | 1 (Hist::push) | `rotate_left(1)`, then set the last element |
| G253 | L | `String::from_utf8_lossy` returns `String`, not `Cow<str>`: `.into_owned()` is E0599, and matching `Cow::Owned`/`Borrowed` is E0308 | 2 (data.rs clip, sys.rs c_field) | `.to_string()`, which both compile |
| G254 | L | `std::slice::from_mut` and `from_ref`: "this part of the standard library is not supported in tinyrust" | 2 (the intr and ctxt counters) | a one-element array, copied back |

Each spot carries a `// tinyrust gap G<n>:` comment.

Two more are in armrun (`tinyrust/harness/armrun`), the runner for tinyrust's
program tests, and keep pulse from running there as it does on the
board. The port itself needs no workaround; the test does:

| Item | Owner | Gap | Effect | Workaround |
|---|---|---|---|---|
| G258 | C | statvfs fails: statfs64 (syscall 266) is unsupported | the disk panel shows "0% of 0B" | none |
| G259 | C | tcgetattr/tcsetattr fail on a tty (TCGETS gives ENOSYS, TCSETS ENOTTY) | pulse takes its piped-input path: O_NONBLOCK on stdin, the same pty as stdout, so frames are cut | `drive.py --pipe`: stdin and stdout as pipes, size from $COLUMNS/$LINES, no resize steps |

## What the workarounds cost

Very little: 8 more lines, no new functions. `rotate_left(1)` moves each
of 13 histories (512 words) once per sample, as `copy_within` would.
`to_string()` on the lossy result copies a String that `into_owned` would
have moved: three short strings (uname's fields), once, and a few per
sample (the load averages, the net and disk names).

## What it uses that works

Everything else the port needed compiled as written, including several
features that landed recently:
- `#[repr(C)]` structs for termios, winsize, pollfd, timespec, utsname
  (`[u8; 65]` fields), statvfs and sigaction, the last with an
  `extern "C" fn(i32)` field: the SIGWINCH, SIGINT, SIGTERM and SIGHUP
  handlers are `extern "C" fn`s that set `static mut` flags.
- musl's time64 names through `#[link_name]` (`__clock_gettime64`,
  `__nanosleep_time64`), `ioctl` and `fcntl` with fixed arguments.
- `fs::read_dir` and `DirEntry::file_name` (G170), `File::open` with
  `Read::read`, `env::var`.
- `HashMap` built with `collect()`, `sort_by` with `Ordering::then` and
  `reverse`, `impl Iterator<Item = &[u8]>` returns built from slice
  `split` (G224), `filter` and `take_while`, `rposition`, `?` on Option,
  `let [a, b, c] = &array;`, `{:<w$}` and `{:>5}` formats.

## Checks

- **Mac, rustc:** `test/run.sh` (C pulse from `test/cref.sh` against
  pulse-rs): byte-identical output in all three cases (one core 100x32,
  317,575 bytes; four cores 100x32, 325,461; four cores 80x24, 232,404).
  `test/sigtest.py`: SIGTERM gives exit 0 and a restored terminal, as C.
- **Mac, tinyrust under armrun:** the host tinyrust's build and a rustc build for
  armv7-unknown-linux-musleabi, both run under armrun with pipes
  (`drive.py --pipe`, for G258 and G259): byte-identical (326,640 bytes, with the earlier fixed-step drive.py).
- **Board:** `test/board.sh pulse-c pulse` (C pulse from `test/cref.sh`
  built there with tcc, against pulse-rs built there by tinyrust), the same
  three cases, each in three sessions (the board is too slow to fit every
  step between two samples): all nine parts byte-identical, all 18
  sessions exit 0. The resizes go through ssh's window-change, so SIGWINCH
  works. SIGTERM: exit 0 and the screen restored, as C. On live /proc,
  next to the stock C pulse (`/mnt/sd/extras/pulse/pulse`):
  `test/shape.py` finds the same layout; the only differences are live
  data (process order).

## Building it on the board

armrun (`-atrans8`, TINYRUST_TMP set) for the board tinyrust on main.rs: 457
functions, text 44,486 bytes, object 111,244 bytes; peak 2376 KiB, data
block high-water 1712 KiB, tinyrust's heap peak 1292 KiB, stack 25 KiB. That's
under the 2.5 MB small-program ceiling though the port is 1,893 lines (as
compiled; os_macos.rs is left out). The object is bit-identical to
the host tinyrust's.

On the board (rebooted first: before that the pool's largest free block
was 1656-1908 KiB for 30 minutes; after the reboot it was 1908 KiB, 4 KiB
short of the rule's 1712 + 200, and the user said to go ahead):

| | tinyrust, pulse-rs | tcc, C pulse |
|---|---|---|
| time | 17.7 s (analysis 8.5 s, borrowck 1.5 s, codegen 4.7 s, link 2.5 s) | 4.4 s (three files, then link; cref.sh) |
| peak memory | 2376 KiB (heap 1292 KiB), as armrun said | not measured |
| functions | 457 | |
| own code | 44,486 bytes text | |
| binary | 96,837 bytes | 58,280 (the stock build; 79,390 with cref.sh's redirect) |

No wall was hit: the peak is under the 2.5 MB small-program ceiling.
The board's binary is bit-identical to the host tinyrust's object linked on the
Mac with the cross tcc.
