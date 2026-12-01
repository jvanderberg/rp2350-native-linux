# mc-rs: ../mc in Rust, compiled on the board by rsc

A port of the Midnight Commander lookalike in `../mc` (C) to the subset
of Rust that rsc, the board's own Rust compiler, accepts. It is the same
program: two panels, the F3 viewer with hex and Markdown modes, copy,
move, delete and mkdir with mc's dialogs, the F2 user menu, the F9
menus, typed commands, quick search, marks and the mouse. `../mc/README.md`
describes what it does; everything there applies here except xmc.

    ./build.sh          # compile ./mc on the board with rsc (./rsc/rsc)
    ./mc [left [right]] # start, optionally in two directories

On the board it lives in `/mnt/sd/extras/mc-rs/`, with rsc's board build
in `rsc/` beside it (`rsc/rsc` and `rsc/lib/`: std.rmeta, libstd.a,
librsrt.a, from `rsc/harness/pack-board.sh`).

## How it was checked

- **Against the C version, byte for byte.** A Python script drives both
  through a pseudo-terminal with the same keys (about 140 steps: cursor
  moves, directories, the viewer in all its modes, copy with an overwrite
  question, multi-file copy, move, mkdir -p, recursive delete, marking by
  pattern, quick search, menus, the user menu with a regex `.mc.menu`,
  typed commands, the mouse) on fresh copies of the same directory tree.
  Built with rustc on the Mac, mc-rs writes exactly the same bytes to the
  terminal as the C mc (106,761 bytes for one script, 53,433 for another)
  and leaves the same files behind.
- **On the board**, built there by rsc: the same scripts over `ssh -tt`
  give byte-for-byte the same terminal output as the C mc built there by
  tcc, and the same files.

The board build takes 39.5 s and about 3.2 MB (whole crate; rsc has no
separate compilation for user crates), so start it when `/proc/atrans`
shows at least 2860 KiB largest free. GAPS.md has the figures.

## Source layout

The modules follow the C files one for one:

| File | Purpose |
| --- | --- |
| `main.rs` | screen layout, key bindings, commands, menus, help |
| `panel.rs` | reading, sorting and drawing a directory panel; marks; quick search |
| `dialog.rs` | dialog boxes: labels, input fields, buttons, lists, progress gauge |
| `menu.rs` | menu bar, pull-down menus, the function key bar |
| `fileops.rs` | copy, move, delete and mkdir, with their dialogs |
| `viewer.rs` | the F3 viewer: text, hex, search, Markdown rendering |
| `usermenu.rs` | the F2 user menu: menu file, conditions, macros |
| `run.rs` | running the editor, typed commands and user menu entries (fork/exec) |
| `screen.rs` | cell buffer; sends only the changed cells to the terminal |
| `keys.rs` | escape sequences and mouse reports to key codes |
| `util.rs` | UTF-8, number and date formatting, path helpers |
| `skin.rs` | every colour, in one place |
| `sys.rs` | safe wrappers over the C library |
| `os_linux.rs` | the board's C library (musl, 32-bit Arm, 64-bit time_t) |
| `os_macos.rs` | the same for macOS, only for checking with rustc on a Mac |

## How it talks to the system

rsc's std ("std-lite") has no `read_dir`, `Path`, `process::Command` or
terminal control, so mc-rs calls the C library through `extern "C"`
declarations, as rsc's plan (3.8) intends. rsc allows only scalars and
raw pointers there, so C structures (`struct stat`, `termios`, `statvfs`,
`dirent`, `winsize`) are byte buffers whose fields `os_linux.rs` reads
at the offsets in the board's musl headers. musl's 32-bit ports name the
64-bit-time functions `__stat_time64` and so on; `#[link_name]` picks
those. Paths are byte strings throughout, as in C, since the FAT card
hands out ISO 8859-1 names.

The same source builds with rustc for macOS (`rustc --edition 2021
main.rs`), which picks `os_macos.rs` by `#[cfg(target_os)]`. That is how
the port was checked against the C version before rsc ever saw it.

## Differences from the C version

- **No signal handlers** (rsc gap G226: no `extern "C" fn` definitions).
  A resize is noticed by checking the terminal size every half second
  while mc waits for a key, and SIGTERM or SIGHUP end mc without
  restoring the terminal.
- **What dialogs are drawn over.** C repaints the main screen under a
  dialog on every redraw; mc-rs keeps a copy of the screen as it was when
  the first dialog opened and redraws the parts that change under it.
  The result is the same, except after a resize while a dialog is open,
  where mc-rs keeps the old picture until the dialog closes.

The rsc gaps the port runs into, and their workarounds, are in
[GAPS.md](GAPS.md).
