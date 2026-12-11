# doom

Doom on the board's HDMI display, in 256 colours: [doomgeneric](PROVENANCE)
(Chocolate Doom cut down for porting), drawing straight into the display's
SRAM through [`../lib/glass.h`](../lib/glass.h), with the keyboard and mouse
from the USB port, and sound effects and OPL2 music through `/dev/sound`
([`../lib/rp2350-sound.h`](../lib/rp2350-sound.h)) when I2S audio is
enabled in setup (silent otherwise).

It needs the display on (setup's Display line, any mode) and a boot stub
whose core 1 shows 320x200 with 8-bit pixels (`FEATURE_DEPTH8`,
[docs/display.md](../../docs/display.md)). The picture is 320x200, doubled
to 640x400 in the middle of the screen.

The shareware's three demos, run as fast as they go (`-timedemo`) on a board
at 336 MHz:

| Built with | Frames a second |
|---|---|
| gcc -O2 (the release bundle) | 34 to 36 |
| tcc (`./build.sh` on the board) | 22.5 to 23.5 |

The game itself runs at 35 frames a second at most. It uses about 2.3 MB of
the board's memory: a zone of 1.5 MiB (`-mb 2` gives it more, `-mb 1` less;
the shareware runs in 1), with the WAD's lumps read from the SD card as
they are needed. On a board with 8 MB of PSRAM that leaves little for
anything else while it runs: a new ssh login can fail for want of memory
(dmesg says "no 164 KiB block"); `-mb 1` leaves half a megabyte more.

## Getting the game data

The data isn't in this repository. Fetch it on the board, from the
extras bundle (it uses the bundle's `xweb` to download and `unarc` to
unpack):

```
# cd /mnt/sd/extras/doom && ./fetch-shareware.sh
```

or on a computer with curl, and `unarc` (`../unarc/build.sh host`) or
7-Zip (`brew install sevenzip`):

```
$ ./fetch-shareware.sh
```

This downloads the shareware, version 1.9, checks its MD5 and puts
`doom1.wad` in this directory, where `./doom` looks for it, with id's
`README.TXT`, saying what it does as it goes (`./fetch-shareware.sh DIR`
puts them in DIR instead). The shareware is free to
copy as it comes. The registered or Ultimate Doom's `doom.wad`, or Doom
II's `doom2.wad`, work too (`-iwad`); they may need a bigger zone.

## Building and running

Put `extras/` on the board as in the [extras README](../README.md) (the
build needs `../lib/glass.h`, `../lib/x11.h`, `../lib/lz4.c`, `../lib/lz4.h`
and `../lib/rp2350-sound.h`),
then, if you fetched the data on a computer, copy it next to the program:

```
$ ssh root@BOARD 'cat > /mnt/sd/extras/doom/doom1.wad' < doom1.wad
```

On the board, build it (a few minutes), or use the release bundle's:

```
# cd /mnt/sd/extras/doom && ./build.sh
```

Run it on one of the display's consoles, from the same directory, since it
looks for the WAD there (or give `-iwad PATH`):

```
# ./doom
```

From somewhere else, such as an ssh session, name the console to show it
on: `GLASS_VT=1 ./doom`. It takes the console from glassterm and gives it
back when it ends; Alt-Fn switches consoles while it runs, and its picture
comes back when its console does.

The keys are Doom's: the arrows move and turn, Ctrl fires, Space opens
doors, Shift runs, Alt with the arrows strafes (or , and .), 1-7 pick a
weapon, Tab is the map, Esc the menu, F1-F11 as in Doom. The mouse turns
and moves, its left button fires, the right strafes and the middle moves
forward.

A USB gamepad on the board's USB port (`../lib/pad.h`; plug it in before
or while Doom runs) moves with the left stick, turns with the right one
(the left one on a pad without one) and moves and turns with the D-pad.
Its buttons, as most USB gamepads number them:

| Button | In the game | In the menus |
|---|---|---|
| R2, or X (square) | fire | |
| A (cross) | open doors, switches | choose; yes |
| B (circle) | | back; no |
| L2 | run | |
| L1, R1 | the previous, the next weapon | |
| Start | the menu | leave the menu |
| Select | the map | |

`default.cfg` says which pad button each of these is
(`joystick_physical_button0` to `9`, numbered as `../lib/pad.h`'s `PAD_*`)
and which axes turn, move and strafe (`joystick_x_axis`, `joystick_y_axis`,
`joystick_strafe_axis`: 0 and 1 the left stick, 2 and 3 the right, -1
none). A `default.cfg` written before had other buttons: delete its
`joyb_*`, `joystick_*` and `use_joystick` lines to have these.

Settings (`default.cfg` and `doomgenericdoom.cfg`) and saved games
(`.savegame/`) go in the directory it runs in, on the SD card.

## In an X window

Without the HDMI display (it is off, or the program can't find a console
of it) and with DISPLAY set, such as in `ssh -Y`, Doom opens a window on
that X server instead; `-x11` asks for the window even when the display is
there. The picture goes as pixels, the rows that changed each frame, and
is shown at twice the size (`-scale N` for 1 to 4); the X server does the
scaling where it has the RENDER extension (most do), so a frame is at
most 256 KB. A palette change (the red when hit, the gold of a pickup)
sends it all again. So it is as fast as the link carries it: the third
demo ran at about 5 frames a second from a board on Wi-Fi to a Mac
(about 1 MB/s) through XQuartz. crystalX, in its window or in the
browser (`crystalx-web`), has two extensions for this: the frame goes as
Doom has it, a byte a pixel and the palette (INDEXED-IMAGE), compressed
with LZ4 (COMPRESS-REQUESTS), about 20 KB instead of 256, which plays
well. On quitting, Doom says how many bytes it sent. `X11_INDEXED=0` and
`X11_LZ4=0` turn the extensions off, to compare. The keys are the same; of the mouse only its buttons
count, since the window doesn't hold the pointer. It is a fallback: the HDMI display is the way to play.

## How it draws

The display area has room for two 320x200 framebuffers of 8-bit pixels
and their palette of 256 colours. Doom draws in the one core 1 isn't
showing; at the end of a frame core 1 is told to show it from its next
frame, and once it does, the frame is copied (SRAM to SRAM, a fraction of
a millisecond) to the other one, which Doom draws in next. So no frame
tears, and what Doom draws only when it changes (the status bar, the
border) is in both. The engine's pointers into the screen follow it from
one framebuffer to the other (`i_glass.c`). Palette changes (the red when
you are hit, the gold of a pickup) are 256 words written for core 1, which
makes its table from them every frame.

## How it sounds

- **Sound effects** are uploaded once each to the driver as 8-bit clips at
  their own rate (11 kHz), and Doom's eight channels are the mixer's eight,
  with its left and right volumes for the stereo separation. When the
  driver's 64 slots or 512 KiB are full, the sound used least recently is
  given up.
- **Music** is Doom's MUS, played ahead of time through Doom's own OPL2
  instruments (the WAD's GENMIDI) into OPL2 register writes at 140 Hz
  (`mus_opl.c`), which core 1's synth plays and loops. One OPL2 has nine
  voices, so each instrument plays its first voice only. The driver takes
  64 KiB of writes; the longest song in the shareware, the intermission's,
  is cut at about 2:50 (of 3:20) and loops from there.

## License

The engine is doomgeneric's, under the GNU GPL version 2
([LICENSE-GPL-2.0](LICENSE-GPL-2.0)); see [PROVENANCE](PROVENANCE) for where
it came from and what changed. `i_glass.c`, `i_x11.c`, `i_x11.h`,
`i_rpsound.c`, `mus_opl.c`, `mus_opl.h` and the scripts are MIT, like the rest of the repository. The
game data is id Software's and is not included.
