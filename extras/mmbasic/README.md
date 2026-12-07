# mmbasic

MMBasic on the board: the BASIC of the PicoMite, from
[MMBasic Anywhere](https://github.com/jvanderberg/PicoMiteAllVersions)'s
`ports/linux_rp2350`. It runs in the terminal, like the PicoMite's serial
console. Its pins go through Linux's GPIO, PWM and ADC drivers, its
graphics are drawn in an X window, and its `PLAY` commands drive the
board's I2S audio over `/dev/sound` (`PLAY WAV`/`MP3`/`FLAC`/`MODFILE`
require matching boot firmware and kernel with `/dev/sound` PCM streaming
support).

Unlike most extras, it isn't built on the board. It is a static ATRANS
program, built on the host with the board's gcc toolchain. The release's
extras bundle has it built, with sample programs in `samples/`.

## Building

The source is the `mmbasic-anywhere` submodule
(`git submodule update --init mmbasic-anywhere`). On the host, with this
project's build image and toolchain in place (`atrans/run-build.sh
toolchain`), or `arm-atrans-linux-musleabi-gcc` on `PATH`:

```
$ ./package.sh
```

This builds it and leaves `mmbasic` and `samples/` here, ready to copy to
the board with the rest of `extras/`. `./package.sh DIR` builds another
MMBasic Anywhere checkout instead. `tools/extras-gcc.sh` runs it for the
release.

The program alone can be copied to the board with:

```
$ ssh root@BOARD 'mkdir -p /mnt/sd/extras/mmbasic && cat > /mnt/sd/extras/mmbasic/mmbasic && chmod +x /mnt/sd/extras/mmbasic/mmbasic' < mmbasic
```

## Running

```
# ./mmbasic                    the MMBasic prompt (QUIT or Ctrl-D leaves)
# ./mmbasic prog.bas           run a program with the bytecode VM
# ./mmbasic --interp prog.bas  run it with the interpreter
```

At the prompt, `RUN` uses the interpreter and `FRUN` the VM.

The first drawing command opens a window. Where it opens:

- From the board's HDMI console, it opens on the HDMI display, where
  `crystalx` is started for it.
- Over `ssh -Y`, or with `DISPLAY` set, it opens on that X server, for
  example XQuartz on a Mac.

The screen is 640x480, or the size in `GLASS`, as in
`GLASS=320x240 ./mmbasic`.

## Samples

From MMBasic Anywhere's demos:

| Directory | Programs |
|---|---|
| `console/` | `demo_hello`, `demo_fib`, `demo_sieve`, `demo_strings`, `demo_mandel` |
| `graphics/` | shapes, plasma, stars, bouncing balls, a clock, a paint demo, Mandelbrot |
| `games/` | `Picovaders`, `pico_blocks` (both with FASTGFX versions) |
| `sound/` | tones, waveforms, chords, SFX, melody, and `test_audio` (with WAV/MP3/FLAC/MOD clips) |
| `bench/` | `mand` and `sieve`, plain and with `'!ASM` loops |

Run them from their directory, since some write files next to themselves:

```
# cd samples/games && ../../mmbasic pico_blocks.bas
```

`pico_blocks` is laid out for the PicoCalc's 320-pixel-wide screen: give it
`GLASS=320x240`.

See MMBasic Anywhere's
[ports/linux_rp2350/README.md](https://github.com/jvanderberg/PicoMiteAllVersions/blob/main/ports/linux_rp2350/README.md)
for the pins it supports, how it draws, and what doesn't work yet.
