# xasteroids

[xasteroids](../../games/xasteroids.c) in the Rust subset that tinyrust
compiles on the board: a vector rocks-in-space shooter in an X11 window, with a
flying saucer that shoots back. It speaks the X11 protocol itself (`x11.rs`,
the part of [`../../lib/x11.h`](../../lib/x11.h) it needs), through the C library
only, so there is no Xlib and no C of its own.

Keys: left/right or a/d turn, up or w thrust, space or Ctrl fire, down, s
or h hyperspace, p pause, q or Escape quit; space or Enter starts a game.
`-demo` lets the computer play; `-frames N` stops after N frames and prints
the time and bytes a frame took.

| File | What |
|---|---|
| main.rs | the game: steps, drawing, the main loop |
| x11.rs | the X11 client: connecting (a socket, TCP with the xauth cookie for `ssh -Y`, or the glass display's own server), the palette, keys, segments, rectangles, canvases, fences |
| os_linux.rs | the board's musl: `extern "C"` and `#[repr(C)]` structs |
| os_macos.rs | the same for macOS, only for checking with rustc |

## Building and running

On the board: `./build.sh` (tinyrust), then `./xasteroids` on a glass console (it
starts that console's X server), or with DISPLAY set to another one. On a
Mac: `rustc --edition 2021 -O main.rs -o xasteroids`.

## How it draws

On the glass display the program draws in the window itself (no back
buffer), so nothing is cleared: each frame draws the last frame's segments
again in black, then the new ones, and only the rows that changed are
copied to the screen. On any other server (a back buffer, perhaps over a
network) a frame is cleared with one rectangle, and the text that stays
put is drawn once into a canvas and ORed in each frame: about 0.7 KB a
frame. The text is a stroke font drawn as segments, since the board's X
server draws its own text in floating point.

The game takes two steps a frame: 40 a second, drawn 20 times a second,
which is what the glass display shows.

## Checks

- rustc 1.97 on the Mac, against the board's X server built for the Mac
  (xserver/build.sh host): depth 4 and 24, the title screen, demo play.
- The board's tinyrust under armrun on the Mac: no workarounds needed.
  1,652 lines, 293 functions, text 44,598 bytes; peak 2180 KiB, data
  block high-water 1524 KiB.
- That object linked with the cross tcc and run on the board against
  `crystalx :9 --depth 4`: 200 frames in 10.4 s, 23 ms of work a frame,
  as the C build.
