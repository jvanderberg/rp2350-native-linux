# Coral Rush

An original single-player SNES time trial. Race from Coral Bay through
Summit Pass and into Neon Harbor. You have 22 seconds to reach the first checkpoint.
Each of the first two stages adds 18 seconds to the clock when you clear it.
Finish stage three with as many seconds to spare as possible. The game keeps
your best remaining time until you reset or close the cartridge.

| Action | SNES | Glass keyboard |
|---|---|---|
| Start, pause, resume or retry | Start | Enter |
| Steer | Left / Right | Left / Right |
| Accelerate | B or Up | Z or Up |
| Brake | A or X | X or S |
| Boost | Y | A |
| Toggle sound | Select | Left Shift |

Hold the accelerator and tap the steering controls to stay ahead of a bend.
Stay between the curbs. Every clean pass refills part of the N2O meter.
Hold boost on a clear stretch to reach 255 km/h. The thin cyan line under
the stage counter tracks your progress through the current stage.

## Play or rebuild

On the board, run `/mnt/sd/extras/consoles/play` from the extracted extras
bundle and select `CoralRush.sfc`. On a gamepad, press Start, hold the bottom
face button and steer with the D-pad or left stick. The left face button
boosts and the right one brakes.

You can also open [CoralRush.sfc](../CoralRush.sfc) in a SNES emulator. The cartridge is
a 512 KiB NTSC LoROM with no enhancement chip or save RAM. To build it
from the repository root, put ca65 and ld65 from cc65 on your PATH and
use Python 3 with Pillow 9.1 or newer.

```sh
make -C extras/consoles/coral-rush
cmp out/coral-rush/CoralRush.sfc extras/consoles/CoralRush.sfc
```

The build writes to `out/coral-rush/`. When updating the bundled demo,
copy the rebuilt cartridge to `extras/consoles/` and update `DEMO_SHA256`
in `tools/extras-zip.py`. The ZIP writer checks both the path and the digest.

With the [Glass player](../README.md) installed, you can stream the ROM
to the board or copy it to your SD card.

```sh
extras/consoles/play-snes out/coral-rush/CoralRush.sfc
```

Use `--host root@BOARD` before the filename if the board has a custom hostname.

## Test

Point the test at an unmodified Snes9x 2005 libretro shared library built
for the host with in-memory ROM loading and RGB565 output.

```sh
make -C extras/consoles/coral-rush test CORE=/absolute/path/to/snes9x2005_libretro.so
```

The test drives the actual cartridge through the controller interface,
checks audio, steering at full throttle, pause, collisions, timeout, retry
and a winning run, and writes
screenshots beside the ROM. It reads work RAM to decide where to steer.

## Art and sound

The title uses Mode 3 with 256 colors. During a race, Mode 1 gives the
panorama, road and dashboard separate layers. Each 320×96 panorama uses
four 15-color palettes. The camera pans across it while the road bends
using a separate horizontal scroll offset for each scanline. Car sprites
and trackside trees use those same offsets to stay on the road.

The original score *Breakwater* runs at about 164 BPM. In 32 bars, the lead
plays a hook in D minor, doubles it an octave down, moves into a bridge,
then returns with extra bass accents. The SPC700 plays kick, snare,
cymbals, bass, guitar, two melody voices and a variable-pitch motor.
Select toggles the master volume.

## Source

- `race.s` handles the game loop, controls, scrolling, display transfers
  and score timing on the 65C816. `lorom.cfg` assigns cartridge banks.
- `art.py`, `sprites.py` and `projection.py` build the tiles, sprites,
  palettes and perspective tables. The [artwork notes](artwork/README.md)
  include the prompts for the illustrated title and panoramas.
- `sound.py` builds the SPC700 driver, score and BRR instruments.
