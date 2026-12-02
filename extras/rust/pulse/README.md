# pulse-rs

A port of [pulse](../../pulse), the colourful terminal system monitor, to the
Rust subset that tinyrust compiles on the board. It behaves as C pulse does,
down to the byte: the CPU and memory meters and history graphs (per-core
strips when there's room), net and disk panels, the process list with
selection, paging, the four sort keys and reverse, interval changes,
resize (SIGWINCH) and quit (q, or SIGINT/SIGTERM/SIGHUP with the terminal
restored).

Keys: up/down or k/j select, PgUp/PgDn page, s sort (cpu, mem, pid, name),
r reverse, + and - change the interval, q quits.

| File | What |
|---|---|
| main.rs | input and the main loop (pulse.c) |
| data.rs | sampling /proc, the history (pulse_data.c) |
| draw.rs | drawing (pulse_draw.c) |
| term.rs | the terminal (../../lib/ansi.h) |
| sys.rs | safe wrappers over the C library |
| os_linux.rs | the board's musl: `extern "C"` and `#[repr(C)]` structs |
| os_macos.rs | the same for macOS, only for checking with rustc |

`$PULSE_PROC` (default `/proc`) reads another proc tree; the tests use it.

## Building

On the board, with tinyrust's board tree in `/mnt/sd/extras/tinyrust/` (from
`tinyrust-board/pack-board.sh`): `./build.sh`. It needs about 1.7 MiB of contiguous ATRANS pool; see
GAPS.md for the figures. On a Mac: `rustc --edition 2021 -O main.rs`.

## Tests (test/)

- `fixtures/board/proc`: a /proc snapshot captured on the board.
- `mkfixtures.py`: proc trees made from it, one core and four, each as
  `cur` and `b` (some ticks later), with made-up processes in states R, D
  and Z, a name containing `)`, and a UTF-8 name the 23-byte cut splits.
- `cref.sh OUT [CC]`: C pulse, reading `$PULSE_PROC` like pulse-rs.
- `drive.py`: one scripted session in a pty (or over `ssh -tt`): j/k,
  arrows, PgUp/PgDn, every sort key, reverse, +/-, three resizes, q.
  It records every byte and snapshots a small screen model after each key.
- `run.sh A B`: drive.py on three cases (one core 100x32, four cores
  100x32 with per-core strips, four cores 80x24 with the per-core line),
  comparing A's bytes with B's.
- `board.sh A B`: the same cases with the programs on the board.
- `shape.py`: compares two runs on live /proc by layout only.
- `sigtest.py`: SIGTERM after the first frame; exit status and terminal
  restore.
