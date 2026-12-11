# wolf3d

Wolfenstein 3D on the board: on its HDMI display in 256 colours, as
[Doom](../doom/README.md) is, or in a window on an X server such as XQuartz
on a Mac. It is [Wolf4SDL](PROVENANCE), the SDL port of id Software's
released source, with SDL replaced by `xwolf.c`, which draws on the display
through [`../lib/glass.h`](../lib/glass.h) or talks to the X server through
[`../lib/x11.h`](../lib/x11.h), and `id_sd.c`, which plays AdLib (OPL2) music
and SFX, PC Speaker effects, and 8-channel digitized sound through `/dev/sound`
([`../lib/rp2350-sound.h`](../lib/rp2350-sound.h)) when I2S audio is enabled
in setup (falling back silently otherwise). No Xlib and no SDL.

On the display it is the original's 320x200, doubled to 640x400, with its
palette fades, red and gold flashes and fizzle. In an X window, with the
shareware episode at 640x400, it runs at about 45 frames a second, sending
about 8 KB a frame. Either way it uses about 1.3 MB of the board's memory.

## Getting the game data

The data isn't in this repository. Fetch it on the board, from the
extras bundle (it uses the bundle's `xweb` to download and `unarc` to
unpack):

```
# cd /mnt/sd/extras/wolf3d && ./fetch-shareware.sh
```

or on a computer with curl, xxd, and `unarc` (`../unarc/build.sh host`)
or 7-Zip (`brew install sevenzip`):

```
$ ./fetch-shareware.sh
```

This downloads the shareware, version 1.4, checks its MD5 and puts the eight
`*.wl1` files in this directory, where `./xwolf` looks for them, saying
what it does as it goes (`./fetch-shareware.sh DIR` puts them in DIR
instead). The shareware is free to copy as it comes; see `READ1ST.TXT`.
It also makes `signon.wl1`, the picture shown while the
game starts, from Wolf4SDL's `signon.c` (the commit in [PROVENANCE](PROVENANCE)),
which is too big for tcc to compile on the board. Without it the sign-on
screen is only its red background.

## Building and running

Put `extras/` on the board as in the [extras README](../README.md) (the build
needs `../lib/x11.h` and `../lib/rp2350-sound.h`), then, if you fetched the
data on a computer, copy it next to the program:

```
$ scp *.wl1 root@BOARD:/mnt/sd/extras/wolf3d/
```

On the board, build it (about a minute):

```
# cd /mnt/sd/extras/wolf3d && ./build.sh
```

Run it on one of the display's consoles, from the same directory, since
the game looks for its data there:

```
# ./xwolf
```

From somewhere else, such as an ssh session, name the console to show it
on: `GLASS_VT=1 ./xwolf`. As with Doom, it takes the console from glassterm
and gives it back when it ends, and Alt-Fn switches consoles while it runs.
It needs a boot stub whose core 1 shows 320x200 with 8-bit pixels
(`FEATURE_DEPTH8`, [docs/display.md](../../docs/display.md)).

Don't run it in an X window on the board's own X server (crystalx, the
console's `DISPLAY`): that server draws everything on the board's CPU in 16
colours, a few frames a second, and core 1 then falls behind with the
sound. `--x11` asks for that anyway.

For a window on a Mac, allow network clients (XQuartz: Settings >
Security) and run `xhost +BOARD`. Then on the board, from ssh:

```
# DISPLAY=MAC:0 ./xwolf
```

Arrows move and turn, Ctrl fires, Space opens doors, Shift runs, Alt
(Option on a Mac) with the arrows strafes, 1-4 pick a weapon, Esc is the
menu. On the display the mouse turns and its buttons fire, strafe and open
(Mouse Enabled, on the menu's Control screen). The window can be resized: the picture
is scaled by a whole number to fit.

A USB gamepad on the board's USB port (`../lib/pad.h`; plug it in before
or while the game runs) moves and turns with the left stick or the D-pad.
A (cross) opens doors and chooses in the menus, B (circle) strafes with
the stick and goes back in the menus, X (square) and R2 fire, Y (triangle)
and Select pick the next and the previous weapon, L1 and R1 strafe, L2
runs and Start is the menu: in the menus it goes back as B does, and in a
game's menu Start, B or Esc go back to the game (Quit, in the menu,
quits). The menu's Control screen changes them (Customize Controls); a
config saved before keeps its own.

Settings and saved games go in `$HOME/.wolf4sdl`; `--configdir DIR` puts
them elsewhere, such as on the SD card. `--nowait` skips the opening screens.

## How it draws

On the display, the engine draws everything itself into its 8-bit buffer,
and each update copies that to the display's framebuffer with the engine's
palette (`xwolf.c`, the glass part).

In an X window, sending the picture as pixels would take 256 KB a frame, a few frames a
second at best over the board's network. So the X server keeps the
pictures, and the board sends what to do with them:

- **The 3D view** never reaches the engine's 8-bit buffer. Hooks in
  `wl_draw.c` and `wl_scale.c` give `xwolf.c` what the raycaster found for
  each column. Each wall texture is uploaded once, and the server keeps it
  scaled to each height it has been seen at; a column of wall is then one
  28-byte copy. The weapon, and anything seen at the same size two frames
  running, is kept on the server with a mask, and drawn with one masked copy.
- **Everything else** (menus, the status bar, intermissions) goes as
  rectangles of one colour, for the pixels that changed since the last
  frame.
- **Flashes** when you are hit or pick something up are a dither drawn over
  the picture, instead of a palette change that would mean sending all of it
  again.

`XW_STATS=1 ./xwolf` prints, when you quit, the frame rate and where each
frame's bytes and time went. `XW_SOFT=1` draws the 3D view with the engine's
own renderer instead, as pixels: slow, but useful for comparing.

To fit the board's memory, VSWAP pages and graphics are read from their
files when needed instead of all at startup ([PROVENANCE](PROVENANCE) lists
every change to the engine).

## License

The engine is Wolf4SDL's, under the GNU GPL version 2 ([LICENSE-GPL-2.0](LICENSE-GPL-2.0));
see [PROVENANCE](PROVENANCE) for where it came from and what changed.
`xwolf.c`, `SDL.h` and the scripts are MIT, like the rest of the repository.
The game data is id Software's and is not included.
