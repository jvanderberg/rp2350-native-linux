#!/bin/sh
set -eu
cd "$(dirname "$0")"
atrans-gcc -Os -Wall -ffreestanding -fno-stack-protector -fno-builtin -nostdlib -static \
    -Wl,--build-id=none -T slot.ld -o "$1/hybrid-test" slot.c -lgcc
python3 check-slot.py "$1/hybrid-test"
ln -sf hybrid-test "$1/hybrid-mandel"
ln -sf hybrid-test "$1/hybrid-bogomips"
