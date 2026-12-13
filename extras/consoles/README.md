# NES and SNES on Glass

The two Linux executables use FCEUmm for NES and Snes9x 2005 for SNES.
Each links one libretro core and runs one cartridge per process.
Extract the extras ZIP to your SD card to use the
standard players. The bundle includes both upstream source archives in
`source/`, the local patches, and `nes-license.txt` and `snes-license.txt`.
Snes9x is for personal, noncommercial use.

The bundle includes [Coral Rush](coral-rush/README.md), an original
three-stage SNES racing demo, with its cartridge and source code.

## Play

Enable the HDMI display and I2S audio in setup. Choose **USB port mode →
Keyboards & Mice** for a USB keyboard and HID gamepad. Connect them through
a powered hub and make sure the board itself has power. This replaces the
USB serial console during Linux operation. Use `glassmode -y 1` for
640×480 at 60 Hz. Glass doubles the pixels of a 320×240 framebuffer.
The game runs on the board. The HDMI signal carries video and the I2S
output carries sound. See [display setup](../../docs/display.md).

Log in on the display and run `/mnt/sd/extras/consoles/play`. Choose
`CoralRush.sfc`, press Start (Enter), hold the bottom face button (Z)
and steer left or right. The selector also lists your uncompressed
cartridges at the top level of the SD card.

To browse only one directory or launch a cartridge directly, run

```sh
/mnt/sd/extras/consoles/play /mnt/sd/games
/mnt/sd/extras/consoles/snes /mnt/sd/extras/consoles/CoralRush.sfc
/mnt/sd/extras/consoles/nes "/mnt/sd/Example.nes"
/mnt/sd/extras/consoles/snes "/mnt/sd/Example.sfc"
```

From SSH, set `GLASS_VT=1` before the command to use the first display
console. The keyboard and pad are read on the board. Connect the keyboard
before launch.

| Action | Keyboard | Gamepad |
|---|---|---|
| Move | Arrows | D-pad or left stick |
| B, A | Z, X | Bottom, right |
| Y, X (SNES) | A, S | Left, top |
| L, R (SNES) | Q, W | L1, R1 |
| Select, Start | Left Shift, Enter | Select, Start |
| Pause emulation | P | |
| Fast-forward with sound suppressed | Hold Tab | |
| Quit | Escape | Hold L1, R1, Select and Start together |

One player is supported. For other button orders see `PAD_LAYOUT` and
`PAD_DEBUG` in [pad.h](../lib/pad.h). Battery-backed RAM loads from
`Example.nes.srm` or `Example.sfc.srm` beside the cartridge and is saved
on clean exit. Saves use a fresh temporary file and replace the previous
save after the write is synced. Quit before removing power. Use `--mute`
to play silently.

## Stream a SNES cartridge from a host

Run `play-snes` from the host with Python 3 and SSH. For .7z archives
also install `7zz` or `7z`. The launcher uses the SD installation or,
if unavailable, the optional [backup wrapper](play-backup) installed
as `/root/bin/play`.

```sh
extras/consoles/play-snes example.sfc
extras/consoles/play-snes --host root@BOARD --frames 300 example.7z
```

The default destination is `root@rp2350.local`. Override it with
`GLASS_HOST` or `--host`. Set `GLASS_KNOWN_HOSTS` to use a separate
verified SSH known-hosts file.
Use `--member` with the exact name to pick a version inside an archive.
The launcher strips a copier header before sending the game. Leave SSH
open during play and quit with Escape to save. The save goes in `/root`
under a name derived from the cartridge's SHA-256. Switching between two
revisions creates separate saves.

Cartridges up to 3 MiB must be multiples of 64 KiB for streaming. The board
reads the bytes directly into emulator memory.

The host can also load a 4 MiB standard HiROM cartridge with no extra chip.
Keep the matching empty `snes-4m` template on the host beside `play-snes`
or in `out/consoles/`. For the optional SRAM build, set
`GLASS_SNES_4M=$PWD/out/consoles/glass/snes-4m`.
The launcher puts the last MiB in a read-only section of a temporary
executable, verifies its SHA-256 on the board, and feeds the first 3 MiB
to the emulator on stdin. The temporary executable lives in a private
RAM filesystem that is unmounted on exit. Only use trusted cartridges.

## Limits and timing

* NES reads iNES and NES 2.0 files. The build includes FCEUmm's mapper
  sources and allocates several large tables only for the boards that use
  them. Available memory still limits large cartridges. Glass shows 256×240
  pixels with up to four colour emphasis banks per frame.
* The on-board SNES executable accepts standard LoROM and HiROM images from
  32 KiB to 3 MiB, optionally with a 512-byte copier header. The ATRANS
  data window is 4 MiB including ROM, emulator RAM, graphics buffers, stack and heap.
  Cartridges over 2 MiB can have up to 32 KiB of save RAM.
  Use linear dumps. The loader skips interleaving conversions and rejects
  unsupported maps and chips such as SA-1 and Super FX. Glass uses RGB332,
  samples alternate columns in 512-pixel modes and shows one field for
  interlaced output. The renderer composites up to 24 lines at a time
  in unused framebuffer SRAM (12 at 512 pixels).
  Glass and I2S use their existing DMA output paths.
* Audio goes to the board's I2S output through `/dev/sound`. The queue
  controls rendering. When it falls behind, the emulator first omits
  pictures while still running the CPU and audio. If it still falls behind,
  the player crossfades a short repeated segment to help avoid dropouts.
  Demanding scenes can still slow down. The exit counters distinguish
  simulated frames, pictures drawn, extra PCM frames and empty queue reads.

## Build and check

From the repository root, use the same Docker environment as the firmware.
The build downloads pinned source archives, verifies SHA-256, applies
the local patches, runs the host tests, and checks all three
executables with the ATRANS checker.

```sh
./atrans/run-build.sh toolchain
./extras/consoles/build.sh
COPYFILE_DISABLE=1 tar -C out/consoles -cf - nes snes play CoralRush.sfc nes-license.txt snes-license.txt |
    ssh root@ADDRESS 'mkdir -p /mnt/sd/extras/consoles && tar -C /mnt/sd/extras/consoles -xf - && sync'
```

### Optional kernel with SRAM for the emulators

The default binaries run on the standard kernel. To put interpreter code
in on-chip SRAM while HDMI is enabled, build a matching kernel and pair
of executables.

```sh
GLASS_UTEXT=1 ./run-build.sh kernel
GLASS_UTEXT=1 ./extras/consoles/build.sh
```

This kernel keeps fewer kernel functions in SRAM and reserves 80 KiB at
`0x20029000` for one ATRANS executable at a time. The ordinary SRAM
BusyBox variant is unavailable with this layout. Install the kernel and
its matching device tree together. Verify that `cat /proc/sram` reports
`text glass 20029000-2003d000` before installing the executables from
`out/consoles/glass`. They require this layout. Rebuild both without
`GLASS_UTEXT` to return to the standard configuration.

### Tests without cartridges

On Linux with GCC, curl, patch and sha256sum, run the same tests as CI.
They cover NES background fetches during frame skipping, SNES header
checks, interrupted saves, input, audio stretching and pixel conversion.

```sh
extras/consoles/build-gcc.sh out/consoles --test
python3 tools/test-extras-zip.py
```

### Smoke tests

From the installed directory, use the demo or your own uncompressed cartridges.

```sh
./nes --headless --frames 120 /mnt/sd/Example.nes
./snes --headless --frames 120 CoralRush.sfc
```

Check for 120 pictures and a video checksum. Nonzero audio values depend
on when the game starts playing sound. Remove `--headless` to check Glass
and sound on the hardware. All `--frames N` runs bypass save files.

## Optional backup for a small library

When the SD card is unavailable, [play-backup](play-backup) can load a
compressed copy from persistent `/root`. It prefers the SD installation.
Create the archive locally with the two executables, both licenses, the
selector and your own cartridges in the archive root. For example, after
the build above, from a directory with your cartridges,
set `bin` to the absolute path of the host's `out/consoles` directory and run

```sh
COPYFILE_DISABLE=1 tar -cf - ./*.nes -C "$bin" nes snes play nes-license.txt snes-license.txt |
    xz -T1 --check=crc32 --lzma2=dict=256KiB >glass-games.tar.xz
```

Check `df -k /root` on the board first. The archive shares 1 MiB of flash
with other home files. Leave space for JFFS2 and keep the unpacked files
under 3 MiB. Install the archive as `/root/glass-games.tar.xz` and the
executable wrapper as `/root/bin/play`. Add `export PATH="$PATH:/root/bin"`
to `/root/.profile` for the next login. On the first launch without the
SD installation the wrapper unpacks into tmpfs. Saves next to these
temporary copies disappear at shutdown.
