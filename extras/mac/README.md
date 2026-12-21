# Macintosh on Glass

`mac` runs a 68000 Macintosh with 1 MiB of guest RAM on the RP2350's
Linux core. The Mac gets a 640×480 monochrome desktop. The emulator
patches the Plus ROM in memory so QuickDraw uses all 640×480 pixels and
copies the bitmap directly to `/dev/glass`. Some older applications assume
a fixed screen size. System 6 has booted on hardware with native one-bit
output. The emulator and renderer also have software tests.

## Run

Enable the HDMI display and USB keyboards and mice in
[setup](../../docs/display.md). Connect the keyboard and mouse before
launch. Use `glassmode 1` for a full-screen picture. Larger modes center
the 640×480 image. The emulator uses native one-bit
pixels when the boot stub advertises `FEATURE_DEPTH1`. Older Glass v4
stubs with page flipping use two bits per pixel automatically. The Mac
picture has the same resolution and colours in either mode.

From the display console, try the built-in 68000 program first. It
draws diagonal black and white stripes across the desktop. Press
**F12** to quit.

```sh
cd /mnt/sd/extras/mac
./mac --test-pattern
```

For a desktop, supply your own trusted files on the SD card.

* A 128 KiB Macintosh Plus v3 ROM, checksum `4d1f8172`. The program checks
  the checksum and applies the display and disk driver patches in RAM.
* A bootable raw disk image, for example a 400 or 800 KiB System 3.2
  floppy. The first bytes must be `LK`. Disk Copy headers aren't supported.

```sh
./mac /mnt/sd/Plus.rom /mnt/sd/Boot.dsk
```

From SSH, prefix either command with `GLASS_VT=1` and switch the display
to VT 1. The program pauses while its console is in the background.
Ctrl or Meta sends Command, Alt sends Option and the left mouse button
clicks. The original keyboard protocol supports the main typing keys.
There is no extended keypad or arrow key support.

Sound plays automatically through the board's [I²S output](../../docs/boot-and-io.md#i2s-audio).
Connect an I²S DAC or amplifier and enable I²S in setup. HDMI carries
video only. The Mac's volume control affects both channels. If
`/dev/sound` is missing, busy or lacks PCM streaming, the emulator
continues silently. Switching consoles releases the device and lets
the emulator retry when you return.

In System 6, open Control Panel, scroll down to Sound, and click an
alert name to preview it. Drag the speaker volume slider to adjust it.
The emulated parameter RAM keeps these settings until the emulator exits.

The System 6 version of Risk tested here leaves its last sampled sound
channel open on quit. For the application named `risk`, the emulator
tracks the channel passed to `SndPlay` and asks the Mac's sound manager
to dispose of it on exit if still held. This lets Finder play alerts
after the game closes. The workaround runs entirely in memory.

The disk is write-protected by default. For a system that needs writes,
make a working copy and use `./mac -w /mnt/sd/Plus.rom /mnt/sd/Work.dsk`.
This writes directly to the image. Shut down inside the Mac before
quitting or removing power. Ejecting the disk exits the emulator.
F12 stops the CPU immediately and cannot flush the Mac's own disk cache.

## Measure interpreter performance

Run the same command on each build with the same ROM and boot image.
Use a System 6 disk that starts Finder, with the Sound control panel
installed. The benchmark always opens the disk read-only and runs without
opening the console, input devices or audio mixer.

```sh
./mac --benchmark /mnt/sd/Plus.rom /mnt/sd/Boot.dsk
```

The benchmark runs 28,850 one-millisecond guest intervals. A fixed input
sequence opens Control Panel and selects an alert on the tested desktop.
Menu positions can differ on other disks. Compare the program counter,
screen checksum and PCM checksum at each checkpoint before comparing
elapsed microseconds. The total excludes ROM loading, screen checksums
and printing. It measures CPU and device emulation with fixed guest clocks.
Interactive play also pays for console input, page flips and audio output.

For a replay that includes one-bit bitmap updates and the ROM cache,
leave Glass in text mode and run the following on the board. Keep other
Glass programs closed until the replay finishes.

```sh
./mac --benchmark-video /mnt/sd/Plus.rom /mnt/sd/Boot.dsk
```

The replay saves the unused display memory, draws into two offscreen
pages and restores the memory on return. It leaves the text console
visible. At each checkpoint it compares the last rendered page with the
Mac bitmap outside the timed interval and fails on a mismatch. The
`screen` checksum still covers guest RAM in both benchmark modes.
Add `reset` and `boot` to measure time to the Finder checkpoint
at 15 seconds of guest time. This is a fixed workload. It does not detect
when Finder first accepts input. The `video` time is included in the total.

Build with `./extras/mac/build.sh --sample` and run `mac-sample` with
either benchmark to print `sample,phase,PC` records after the replay.
The profiling timer samples the last dispatched guest instruction.
Use a build without sampling for timings.

The 68000 core maps the 24-bit bus in 128 KiB banks and rebuilds the
maps when the VIA changes the ROM overlay. A self-branching `DBRA` can
consume multiple iterations within one CPU slice. The last iteration
still falls through normally. This keeps the interrupt checks and guest
cycle accounting intact. The ARM build uses link-time optimization across
the memory callbacks and interpreter.

On Sparky, 724 of 1,022 reset samples landed in the ROM memory check.
After boot, trap dispatch and resource lookup accounted for 850 of
4,283 samples. The interpreter accelerates selected instruction sequences
in those paths. It checks RAM contents, follows patched trap targets and
reads the current resource map on every lookup. If the code or machine
state does not match, execution continues in the ordinary interpreter.

Two one-bit pages occupy 75 KiB together. The emulator uses 40 KiB of
the remaining display memory for five frequently fetched 8 KiB ROM
pages. It clears them before releasing the console and copies them back
on return. Two-bit output leaves the cache disabled.

### JIT feasibility

On Sparky a standalone probe translated 68000 `ADDQ.L` and `SUBQ.L` on
D0 into Thumb code, executed it from process memory and replaced it in
place. This only works as a translation when the condition codes are
unused. Those two forms accounted for less than 0.05% of the original
post-boot instruction trace, even before checking flag use.

After loop batching, about 78% of the remaining post-boot dispatches
in a local replay came from the Plus ROM. Splitting ROM runs at control
transfers, discontinuities and a 16-instruction limit gave an average
of 3.3 instructions per run. A useful next experiment would cache hot
ROM blocks, chain common branches and fall back to the interpreter at
unsupported instructions and interrupt deadlines. Translation must
preserve flags and memory-mapped I/O timing. Extending it to RAM also
requires invalidating code through every writable alias, including disk
transfers. The SD build uses the interpreter.

## Build and check

From the repository root, after building the ATRANS toolchain with
`./atrans/run-build.sh toolchain`, run `./extras/mac/build.sh`.
Copy `out/mac/mac` to the SD card under `extras/mac/`.
To enable native one-bit output on a board already running the matching
Linux image, `./load.sh --stub-only` builds and installs just the boot
stub. A fresh install needs the full
[firmware](../../README.md#building-from-scratch).

### Faster build for boards with executable SRAM

Build the kernel and its device tree together with
`GLASS_UTEXT=1 ./run-build.sh kernel`. Install the pair and verify
that `cat /proc/sram` reports `text glass 20029000-2003d000` before
using the SRAM executable. This reserves 80 KiB for program code
separately from the two display pages and the ROM cache.

```sh
GLASS_UTEXT=1 ./extras/mac/build.sh --profile path/to/Plus.rom path/to/Boot.dsk
```

This builds an instrumented ARM executable, runs the fixed replay under
QEMU with the two files mounted read-only, then compiles again with the
collected profile. Copy `out/mac/glass/mac` to the card as `extras/mac/mac`.
For a standard kernel, omit `GLASS_UTEXT=1` and use `out/mac/mac`. Omit
`--profile` and both paths to build without Mac media.

### Tests and dependencies

The build verifies both pinned source archives by SHA-256, generates
Musashi's opcode tables, runs the host tests and checks the ARM executable
against the ATRANS ABI. The release bundle includes the archives under
`source/`. On Linux with GCC, make, curl, patch and sha256sum, run just
the tests with `extras/mac/build-gcc.sh out/mac --test`. They execute the
stripe program, check every pixel, simulate flips and console handoff,
poll the keyboard and read and write a temporary disk through the guest
driver. They also exercise the sound buffers, parameter RAM, VIA timer
interrupts, short effects and stream requests with a simulated audio
device. They require no Apple files.

In one-bit mode the Mac and Glass both use 80 bytes per row, bit 7 first.
Stores into the bitmap mark bands of 16 scan lines. Each update copies
adjacent changed bands together into the free SRAM page, including the
changes from the previous flip so both pages stay current. Once both
pages match, an idle desktop needs no copies. A disk transfer into the
bitmap or a console switch requests a full refresh. In two-bit mode a
lookup table expands each Mac byte into two bytes, mapping white to 00
and black to 11. If the last flip is pending the CPU keeps running.
The disk driver reads sectors from the file on demand.

Once per guest vertical blank, the emulator reads 370 unsigned samples
from the selected Mac sound page and sends 16-bit stereo PCM at 22,255 Hz
to the board's mixer. The emulator also checks for short sounds that the
guest can erase between frames. Timer 1 can gate the speaker for square-wave
tones. Timer 2 schedules System 6 Sound Manager playback through the Time
Manager. The emulator advances both counters on VIA accesses and checks
for interrupts every 128 CPU cycles (about 16 µs of guest time), so short
timers can fire within a 1 ms input polling interval. The original alternate
sound page overlaps the enlarged desktop, so software that writes there
can affect the picture.

## Sources

* [umac](https://github.com/evansm7/umac) by Matt Evans includes a
  Basilisk II disk driver by Christian Bauer and Mini vMac key codes.
  See its README and source headers for the MIT and GPLv2 notices.
* [Musashi](https://github.com/evansm7/Musashi) by Karl Stenerud, in
  the version used by umac, provides the 68000 interpreter. The patch
  hooks four A-line traps for the sound channel cleanup described above.
* `umac.patch` queues keyboard events, shortens device polling intervals,
  implements VIA timers and parameter RAM, handles exit and eject, and
  checks disk transfers. The in-memory ROM patch registers an inactive
  disk timer task for System 6 to remove during Time Manager setup.
  The combined program is distributed under
  [GPLv2](../doom/LICENSE-GPL-2.0). No Apple ROM or disk is included.
* Apple's [Guide to the Macintosh Family Hardware, chapter 13](https://vintageapple.org/inside_o/pdf/Guide_to_Macintosh_Family_Hardware_2nd_Edition_1990.pdf#page=468)
  describes the Mac Plus sound buffers and speaker controls.
