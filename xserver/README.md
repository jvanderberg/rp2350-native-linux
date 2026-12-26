# crystalX on the board

The board's X server: the core X11 protocol of
[crystalX](https://github.com/jvanderberg/crystalx), cut down for the
RP2350. It is meant for the HDMI (glass) display, one program at a time:
each Linux console that runs an X program has its own server and display
number, and the console on the screen owns the display's SRAM.

> `--glass` shows the server on the HDMI display's framebuffer (a boot
> stub and kernel with the framebuffer modes, `boot/glass/src/fb.rs`),
> with keyboard and mouse from /dev/input; without it the server runs
> headless, and `dump` saves what the screen would show.

## On glass

Console N's display is :N. glassterm (consoles 1-4 at boot) listens on its
socket, `/tmp/.X11-unix/XN`, and a login in it gets `DISPLAY=:N`
(`/etc/profile.d/glass-x.sh`), so any X client finds it. The first client
to connect starts `crystalx :N --glass N --listen-fd L --conn-fd C`
(`$CRYSTALX` names another server): glassterm hands over the socket and
that client's connection, and listens again once the server has ended.
Its messages go to `/run/crystalx.N.log`.

A program built with `extras/lib/x11.h`, run on a console with DISPLAY
unset (the plain console, without glassterm), is display :N on console N
and starts `crystalx :N --glass N` itself if that display isn't running.
glassterm's `/run/glassterm.N` ("PID PTY on|off") says which console a
glassterm pty is on, and
the server takes the console from glassterm (SIGUSR1, as for a switch
away) and gives it back when it ends (SIGUSR2).
The first client's `GLASS` picks the new server's screen (glassterm reads
it from the client's environment): `640x480x4` (the default),
`640x480x2`, `320x200x4` or `320x200x2`:

```sh
GLASS=320x200x2 ./xeyes      # on console 3: display :3, four greys, doubled
```

The server then:

- takes its console into graphics mode, its keyboard off as text, and
  asks to be told of switches (VT_PROCESS);
- while the console is on view, has the display: the framebuffer's format
  and palette, then the pixels of the rows that changed, at most 20 times
  a second (`glass.rs`); core 1 draws the pointer over the picture, so
  moving it draws nothing;
- reads all the keyboards and mice from /dev/input (`input.rs`); Alt-Fn
  shows another console;
- lets the display go when switched away from and holds its client: the
  client's requests wait (it blocks once its socket is full), so both
  sleep and the kernel can swap them out to the SD card; switched back to,
  it takes the display, draws it all and lets the client go on. A held
  client that ends still ends its server (poll() for the hang-up);
- ends with its last client, and gives the console back as it was.

### Fast enough for the board

The board's programs are soft-float (no FPU: every f32 and f64 operation
is a library call), and the pixels are in PSRAM behind the XIP cache the
code runs through. So:

- Shapes are drawn in integers: whole ellipses a span a row with an
  integer square root (`draw.rs`, `ellipse_spans`, `ring_spans`), thin
  solid lines by Bresenham (`thin_spans`), polygons in 16.16 fixed point
  with an active edge list (`raster.rs`, `fill_polys`). Partial arcs, wide
  and dashed lines and text still use floats.
- Packed 4-bit pixels have the framebuffer's order (the first in a byte's
  top bits), and copies between them are byte-wise.
- The server's copy of a window is its back buffer: x11.h draws in the
  window itself on a paletted screen, with no back buffer of its own (that
  cost a full-window copy a frame). Nothing drawn is seen until the
  server presents it: when one borderless window is the whole screen, the
  rows that changed are copied straight from its pixels to the
  framebuffer; anything else (a dialog, a menu, children shown) is
  composed a band at a time.
- Damage is by rows: each drawing request notes the rows it drew in
  (`Server::damage_rows`), so a moving pupil copies a few rows, not the
  window. A window that changes shape or place is all damage.
- The pointer is core 1's (`FEATURE_POINTER`): the server gives it the
  arrow once and then only where it is, one word a move.
- Flips: when two framebuffers fit the display's SRAM (640x480x2, and
  320x200 at either depth: all but 640x480x4, which is all of it), the
  rows go to the one not shown and core 1 shows it from the next frame's
  start, so no frame shows half a draw. The next draw first copies those
  rows into the other one (SRAM to SRAM, fast) once core 1 shows the new
  one. `CRYSTALX_NOFLIP=1` turns flips off, `CRYSTALX_ARROW=1` core 1's
  pointer (and with it flips).
- 640x480x4 has one framebuffer: the screen is the server's own, in
  PSRAM, and the rows drawn (the first to the last, one copy) go to the
  framebuffer by DMA, `RP_GLASS_CHASE`, with no tear. Core 1 feeds the
  copy to the XIP stream only rows it has read of the frame on its way
  (`FEATURE_COPY`, `boot/src/video.rs` `copy_step`), so that frame
  shows none of the draw and the next all of it; each row has about a
  frame to be written in, which the stream does even when PSRAM is busy
  (10 MB/s and more; core 1 reads 10). The copy runs on a thread; until
  it is done the server handles input but nothing that can draw
  (`Glass::settle`). A program that redraws the whole screen every frame
  goes about a quarter slower for that (xtear: 86 s against 67 s for 1,200
  frames); the pointer doesn't wait. On the board (2026-12-01): 1,201
  presents watched by the driver (`vbl_check`) with none late or early,
  and no torn frame in 15 grabbed through an HDMI capture card, where the
  CPU's copy (`CRYSTALX_NOCHASE=1`, or an older core 1) tore 2 in 15.

#### DMA presents: tried, off by default

The kernel can copy those rows by DMA (`RP_GLASS_PRESENT` on /dev/glass,
linux/drivers/rp2350/rp2350-glass.c); `CRYSTALX_DMA=1` makes the server
use it. What was found (2026-11-30, 640x480x4):

- A DMA reading PSRAM directly (its uncached alias) does about 41 MB/s, a
  full screen in 3.7 ms, but the display loses sync while it runs: every
  channel shares the DMA's one read port, each PSRAM read holds it for
  hundreds of ns, and core 1's channels (SRAM to the HSTX, whose FIFO
  holds well under a microsecond) starve. Another channel doesn't help.
- Fed from the XIP streaming FIFO through XIP_AUX (paced by
  DREQ_XIP_STREAM, the stream using the QMI's idle cycles) the display
  keeps sync, but the copy is about 16 MB/s (9.3 ms a full screen): not
  much faster than the scan reads the framebuffer (about 9 MB/s).
- The present waits for core 1's frame counter (it ticks at the first
  active line) and then for the copy, and the server's one thread waits
  with it: the mouse hitches (xmc), and starting late after the tick the
  copy can be caught by the scan, so xeyes showed more tearing than the
  CPU's copy, which costs a few ms of CPU per full screen and starts at
  once.

To be worth it a present would have to return at once (the server only
waiting before the next one) and the copy run in the vertical blank
(about 1.4 ms, some 20 KB a frame at the stream's speed), which needs
core 1 to say when the active part ends.

What came of it (2026-12-01) is `RP_GLASS_CHASE`, above. Timed from Linux
(an hrtimer) a copy started at the picture's end was late now and then:
the timer ran up to 1.7 ms late, and the blank leaves about 0.5 ms; started
earlier, an idle stream (up to 45 MB/s) overtook core 1. Core 1 starting
it from its NMI was never late, but with every load at once it had no rows
to spare. Fed behind core 1's reads, a row has a frame. (The server no
longer has `CRYSTALX_DMA`.)

## What it is

- **The screen** is 640x480 by default (`--size`), at depth 4 (StaticColor,
  the 16 VGA colours) or 2 (StaticGray, four greys); 24 (TrueColor) is
  there for tests. Programs get the nearest colour to what they ask for.
  Nothing is anti-aliased on paletted screens: small and medium fonts use
  hand-tuned 1-bit X11 bitmap strikes (`../fonts/glass-bitmaps.bin`, built
  by `tools/pack-bitmap-fonts.py` from X.Org `misc-fixed` and Adobe
  Helvetica/Times/Courier BDFs), falling back to DejaVu outlines (drawn
  where at least 37.5% covered) for large sizes and missing glyphs. Depth 24
  TrueColor stays anti-aliased from DejaVu.
- **No window manager.** A program's main window is fitted to the screen
  (within its size hints) and centred, a dialog goes where the program put
  it or in the middle, and menus are kept on the screen (`screen.rs`).
- **Only the core protocol** and BIG-REQUESTS: no RENDER, XKEYBOARD or
  HIDPI. `extras/lib/x11.h` programs draw their plain way without RENDER;
  Xt/Athena programs (xterm, xedit, xcalc, xclock) work as they are.
- **Small.** The board's process has 4 MiB for everything:
  - pixels are stored in as few bits as their depth needs (`raster.rs`
    `Buf`): a 640x480 window at depth 4 is 150 KiB;
  - the fonts (`../fonts/glass-bitmaps.bin` for paletted glass screens and
    the four DejaVu faces for fallback/TrueColor) are read in place with
    zero heap allocation for bitmap glyphs, and font names are generated
    when asked for, not kept;
  - images and copies are worked a band of rows at a time;
  - threads have 16 KiB stacks;
  - the heap is dlmalloc (best fit, coalescing) rather than musl's
    mallocng: the process's heap is one block that grows and shrinks only
    at its top, and mallocng's mapping per group, with groups part-used
    across its size classes, held about twice what was in use.

  The server takes 12 KiB of heap when it starts; with xterm 390 KiB, with
  xmaze (and its 3,040-pixel sky) 760 KiB. Its text is 660 KiB.

## Building

```sh
xserver/build.sh          # for the board: target/thumbv7em-atrans-linux-musleabi/release/crystalx
xserver/build.sh host     # for this machine, to test with its X clients
```

The board build is the first Rust program on the board to use the real
standard library. It compiles std from source for a Thumb-only ARMv7E-M
Linux musl target (`atrans/thumbv7em-atrans-linux-musleabi.json`, with
`-Z build-std` and RUSTC_BOOTSTRAP on the pinned toolchain) and links it
with rust-lld against the board's ATRANS musl, whose thread pointer is
the word the kernel keeps at 0x11000000. Rust's own musl targets are A32
code, which the M33 can't run. It needs:

- the pinned toolchain's rust-src (`rustup component add rust-src`);
- the board's sysroot: `out/atrans-sysroot.tar.gz` (atrans/run-build.sh),
  or ATRANS_SYSROOT, or `~/.cache/rp2350-native-work/tcc-sysroot-board`
  (tinyrust/harness/native-setup.sh).

It links with `atrans/atrans-v3-lld.ld`, `atrans-v3.ld` for lld, and
gives std an empty libunwind (panic=abort). The program defines its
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
| `glass.rs`, `input.rs` | The glass display and its console, the keyboards and mice |
| `screen.rs` | The screen with no window manager, and its picture a row at a time |
| `server.rs`, `window.rs`, `draw.rs`, `font.rs`, `raster.rs`, `proto.rs`, `net.rs`, `keymap.rs`, `colors.rs`, `visual.rs`, `control.rs`, `png.rs` | From crystalX, cut down |
| `bitmap_font.rs` | Packed 1-bit X11 bitmap strikes for paletted glass screens |
| `face.rs` | TrueType faces through ab_glyph, in fontdue's terms for font.rs |
| `mem.rs` | The heap, counted |
| `build.sh`, `board/` | The board build |
