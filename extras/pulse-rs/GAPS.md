# rsc gaps found porting pulse

Each gap is something rustc 1.97 accepts that rsc (plan head 5273d62f)
rejected. Each has a minimal repro in `~/.cache/rsc-share/pulse-NAME/`
(repro.rs, expected.stdout from rustc, rsc.stderr) and a queue item.
There were no miscompiles and no crashes: once it compiled, the rsc build
wrote the same bytes as C pulse and as rustc's build (below).

| Item | Owner | Gap | Hits | Workaround |
|---|---|---|---|---|
| G252 | L | `<[T]>::copy_within` is missing (E0599) | 1 (Hist::push) | `rotate_left(1)`, then set the last element |
| G253 | L | `String::from_utf8_lossy` returns `String`, not `Cow<str>`: `.into_owned()` is E0599, and matching `Cow::Owned`/`Borrowed` is E0308 | 2 (data.rs clip, sys.rs c_field) | `.to_string()`, which both compile |
| G254 | L | `std::slice::from_mut` and `from_ref`: "this part of the standard library is not supported in rsc" | 2 (the intr and ctxt counters) | a one-element array, copied back |

Each spot carries a `// rsc gap G<n>:` comment.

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
  344,246 bytes; four cores 100x32, 352,782; four cores 80x24, 250,747).
  `test/sigtest.py`: SIGTERM gives exit 0 and a restored terminal, as C.
- **Mac, rsc under armrun:** rsc-host's build and a rustc build for
  armv7-unknown-linux-musleabi, both run under armrun with pipes
  (`drive.py --pipe`; armrun has no terminal ioctls and no statfs64,
  syscall 266): byte-identical (326,640 bytes).
- **Board:** see below.

## Building it on the board

armrun (`-atrans8`, RSC_TMP set) for the board rsc on main.rs: 457
functions, text 44,486 bytes, object 111,244 bytes; peak 2376 KiB, data
block high-water 1712 KiB, rsc's heap peak 1292 KiB, stack 25 KiB. That's
under the 2.5 MB small-program ceiling though the port is 1,893 lines (as
compiled; os_macos.rs is left out). The object is bit-identical to
rsc-host's.
