# extras/rust

Ports of C extras to Rust, written in the subset that [tinyrust](../../tinyrust/README.md),
the board's own Rust compiler, accepts and compiled on the board with it.
Each one was a test of tinyrust on a real program. Each port's GAPS.md lists
the tinyrust gaps it found, with their work items, and how the port worked
around them while they were open.

| Directory | Port of | Size | On the board |
|---|---|---|---|
| [`mc/`](mc/README.md) | [`../mc`](../mc/README.md), the Midnight Commander lookalike | about 6,700 lines, 15 modules | builds in 36.7 s at a 3,108 KiB peak; its output is byte-identical to the C mc on the scripted sessions |
| [`pulse/`](pulse/README.md) | [`../pulse`](../pulse/), the terminal system monitor (not xpulse) | about 1,500 lines | needs about 1.7 MiB of contiguous memory to build; it matches the C pulse byte for byte |
| [`stackfall/`](stackfall/README.md) | [`../games/stackfall.c`](../games/stackfall.c), the falling-block game | about 1,200 lines, with a C terminal helper | its `--demo` output matches the C game's byte for byte |
| [`xasteroids/`](xasteroids/README.md) | [`../games/xasteroids.c`](../games/xasteroids.c), asteroids in an X11 window | about 3,000 lines; speaks X11 itself, no Xlib | 200 frames in 10.4 s against the glass display's X server, as the C build |

[`glassbrot/`](glassbrot/README.md) isn't a port: a Mandelbrot explorer on
the HDMI display, 320x200 in 256 colours, about 2,200 lines with a C helper
for the display. tinyrust has no `asm!`, so it assembles its inner loops
(7 cycles an iteration) when it starts.

## Building

Each directory's `build.sh` compiles the port with tinyrust on the board. It
uses tinyrust's board tree in `/mnt/sd/extras/tinyrust/`, or in
`./tinyrust/` when there is one, and puts scratch files in
`/mnt/sd/.tinyrust-tmp`. The release's extras zip has the tree as
`extras/tinyrust/`, so unzipping it onto the card puts it there;
[`tinyrust-board/pack-board.sh`](../../tinyrust-board/README.md) makes it
from a checkout. The zip also has each program prebuilt (`mc/mc` and so on):
the host's tinyrust compiles it to an object and the ATRANS gcc links that
with the same std and runtime ([`tools/release.sh`](../../tools/release.sh)),
so `build.sh` is only needed after changing the source:

```
# ./build.sh && ./mc
```

tinyrust compiles a crate as a whole, so a large port needs one free memory
block about as big as its peak. Check `cat /proc/atrans` ("largest free")
first. A freshly booted board has about 2.1 MB free.

On a Mac, each port also builds with rustc, which is how they were checked
before being compiled with tinyrust: `rustc --edition 2021 -O main.rs`.
