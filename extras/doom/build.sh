#!/bin/sh
# SPDX-License-Identifier: MIT
#
# Build doom on the board with tcc. Each file is compiled on its own to keep
# tcc's memory low. Everything is rebuilt every time: without a real-time
# clock, the board's file times can't say what changed.
# CC=gcc ./build.sh builds with another compiler.
cd "$(dirname "$0")" || exit 1
CC=${CC:-cc}
mkdir -p obj
objs=""
for src in *.c; do
    obj="obj/${src%.c}.o"
    echo "cc $src"
    $CC -DNORMALUNIX -DLINUX -D_DEFAULT_SOURCE -DFEATURE_SOUND -I. -c "$src" -o "$obj" || exit 1
    objs="$objs $obj"
done
$CC -o doom.new $objs -lm && mv doom.new doom || exit 1
rm -rf obj
echo "built doom"
