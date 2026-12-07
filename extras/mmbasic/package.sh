#!/bin/sh
# SPDX-License-Identifier: MIT
#
# Build MMBasic for the board from an MMBasic Anywhere checkout (its
# ports/linux_rp2350) and put it here with sample programs from its demos:
# mmbasic and samples/. tools/extras-gcc.sh runs it for the release's extras
# zip; on the host it builds with the ATRANS toolchain on PATH, or in this
# project's Docker image and work volume (atrans/run-build.sh toolchain).
#
#     ./package.sh [SRC] [--unstripped]
#
# SRC defaults to the mmbasic-anywhere submodule
# (git submodule update --init mmbasic-anywhere). --unstripped keeps the
# symbols, for the ATRANS contract check, which needs them.
set -e
here=$(cd "$(dirname "$0")" && pwd)
src=$here/../../mmbasic-anywhere
strip=yes
for a in "$@"; do
    case $a in
        --unstripped) strip= ;;
        *) src=$a ;;
    esac
done
src=$(cd "$src" && pwd)
port=$src/ports/linux_rp2350
if [ ! -f "$port/build.sh" ]; then
    echo "package.sh: $src has no ports/linux_rp2350" >&2
    exit 1
fi

"$port/build.sh"
cd "$here"
if [ -n "$strip" ]; then
    cp "$port/mmbasic" mmbasic.new
else
    cp "$port/build/mmbasic" mmbasic.new
fi
mv mmbasic.new mmbasic

# samples DIR FILES...: copy the programs (paths in the source) to samples/DIR
samples() {
    dir=samples/$1
    shift
    mkdir -p "$dir"
    for f in "$@"; do
        cp "$src/$f" "$dir/"
    done
}

d=demos
w=ports/host_wasm/demos
rm -rf samples
samples console $w/demo_hello.bas $w/demo_fib.bas $w/demo_sieve.bas \
    $w/demo_strings.bas $w/demo_mandel.bas
samples graphics $d/graphics/demo_draw_bounce.bas $d/graphics/demo_draw_clock.bas \
    $d/graphics/demo_draw_paint.bas $d/graphics/demo_gfx_bounce.bas \
    $d/graphics/demo_gfx_plasma.bas $d/graphics/demo_gfx_plasma_asm.bas \
    $d/graphics/demo_gfx_shapes.bas $d/graphics/demo_gfx_stars.bas \
    $w/demo_gfx_mandel.bas $w/struct_balls.bas
samples games $w/Picovaders.bas $w/Picovaders_fastgfx.bas $w/pico_blocks.bas \
    $w/pico_blocks_tilemap.bas
samples sound $d/sound/demo_sound_tones.bas $d/sound/demo_sound_waves.bas \
    $d/sound/demo_sound_chord.bas $d/sound/demo_sound_sfx.bas \
    $d/sound/demo_melody.bas $d/sound/test_audio.bas \
    $d/sound/mono.wav $d/sound/stereo.wav $d/sound/long.wav \
    $d/sound/short.mp3 $d/sound/short.flac $d/sound/short.mod
samples bench $w/mand.bas $w/mand_asm.bas $w/mand_asm_v2.bas \
    $d/bench/sieve.bas $d/bench/sieveasm.bas

echo "built mmbasic/mmbasic and mmbasic/samples"
