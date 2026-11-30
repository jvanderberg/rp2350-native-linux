# crystalX on the board

The board's X server: the core X11 protocol of
[crystalX](https://github.com/jvanderberg/crystalx), cut down for the
RP2350. It is meant for the HDMI (glass) display, one program at a time:
each Linux console that runs an X program has its own server and display
number, and the console on the screen owns the display's SRAM.

> **Not on glass yet.** It runs on the board headless: it draws into its
> own memory, and `dump` saves what the screen would show. The display's
> framebuffer modes and keyboard and mouse input are still to come.

## What it is

- **The screen** is 640x480 by default (`--size`), at depth 4 (StaticColor,
  the 16 VGA colours) or 2 (StaticGray, four greys); 24 (TrueColor) is
  there for tests. Programs get the nearest colour to what they ask for.
  Nothing is anti-aliased: text is drawn where its glyph is at least 37.5%
  covered, which keeps small letters whole.
- **No window manager.** A program's main window is fitted to the screen
  (within its size hints) and centred, a dialog goes where the program put
  it or in the middle, and menus are kept on the screen (`screen.rs`).
- **Only the core protocol** and BIG-REQUESTS: no RENDER, XKEYBOARD or
  HIDPI. `extras/lib/x11.h` programs draw their plain way without RENDER;
  Xt/Athena programs (xterm, xedit, xcalc, xclock) work as they are.
- **Small.** The board's process has 4 MiB for everything:
  - pixels are stored in as few bits as their depth needs (`raster.rs`
    `Buf`): a 640x480 window at depth 4 is 150 KiB;
  - the fonts (the repository's four DejaVu faces, `../fonts`) are read
    in place with ab_glyph and drawn a glyph at a time, and font names are
    generated when asked for, not kept;
  - images and copies are worked a band of rows at a time;
  - threads have 64 KiB stacks.

  The server takes 12 KiB of heap when it starts; with xterm 390 KiB, with
  xmaze (and its 3,040-pixel sky) 760 KiB. Its text is 660 KiB.

## Building

```sh
xserver/build.sh          # for the board: target/thumbv7em-atrans-linux-musleabi/release/crystalx
xserver/build.sh host     # for this machine, to test with its X clients
```

The board build is the first Rust program on the board to use the real
standard library. It compiles std from source for a Thumb-only ARMv7E-M
Linux musl target (`board/thumbv7em-atrans-linux-musleabi.json`, with
`-Z build-std` and RUSTC_BOOTSTRAP on the pinned toolchain) and links it
with rust-lld against the board's ATRANS musl, whose thread pointer is
the word the kernel keeps at 0x11000000. Rust's own musl targets are A32
code, which the M33 can't run. It needs:

- the pinned toolchain's rust-src (`rustup component add rust-src`);
- the board's sysroot: `out/atrans-sysroot.tar.gz` (atrans/run-build.sh),
  or ATRANS_SYSROOT, or `~/.cache/rp2350-native-work/tcc-sysroot-board`
  (rsc/harness/native-setup.sh).

`build.sh` also adapts `atrans-v3.ld` for lld (no `ALIGNOF(NEXT_SECTION)`)
and gives std an empty libunwind (panic=abort). The program defines its
own `mprotect`, which succeeds and does nothing: std sets up guard pages
for its stack overflow handler, and the nommu kernel has no mprotect.

## Testing

Commands on stdin drive it, as in crystalX: `list`, `dump DIR` (DIR/screen.png
and a PNG of each window), `mem` (the heap now and at most), `move X Y`,
`click B`, `key NAME`, `type TEXT`, `quit`.

```sh
(sleep 20; echo mem; echo "dump /mnt/sd/shots"; echo quit) | ./crystalx :5 --depth 4 &
DISPLAY=:5 ./xterm
```

qemu-arm can't run the board build; test it on the board.

## Files

| File | What it is |
|---|---|
| `main.rs` | Options, the main loop |
| `screen.rs` | The screen with no window manager, and its picture a row at a time |
| `server.rs`, `window.rs`, `draw.rs`, `font.rs`, `raster.rs`, `proto.rs`, `net.rs`, `keymap.rs`, `colors.rs`, `visual.rs`, `control.rs`, `png.rs` | From crystalX, cut down |
| `face.rs` | TrueType faces through ab_glyph, in fontdue's terms for font.rs |
| `mem.rs` | The heap, counted |
| `build.sh`, `board/` | The board build |
