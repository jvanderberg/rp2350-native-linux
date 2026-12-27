#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# build-gcc.sh OUT [--test|--unstripped]. Host tests need only GCC and the
# pinned archives. The extras packager checks and strips all ELFs together.
set -euo pipefail
export GLASS_UTEXT=${GLASS_UTEXT:-1}
case $GLASS_UTEXT in
    0|1) ;;
    *) echo 'Set GLASS_UTEXT to 0 or 1' >&2; exit 2;;
esac
src=$(cd "$(dirname "$0")" && pwd)
case ${2:-} in
    ""|--unstripped|--test) ;;
    *) echo 'expected --test or --unstripped' >&2; exit 2;;
esac
mkdir -p "$1/source"
dest=$(cd "$1" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fetch() {
    local path="$dest/source/$1.tar.gz"
    if [ ! -s "$path" ]; then
        curl -fLsS --retry 3 "https://codeload.github.com/libretro/$2/tar.gz/$3" -o "$work/download"
        echo "$4  $work/download" | sha256sum -c -
        mv "$work/download" "$path"
    else
        echo "$4  $path" | sha256sum -c -
    fi
}
fetch nes libretro-fceumm fb919fb6fa881aaa6279b765d480220579e5c606 \
    2e4c1dd61f20d5686d1dc6f7484ff7bad1e8140c5b17254b59c846e908f689a2
fetch snes snes9x2005 a79dfe9047e7fec58808aefe48ad2bf499c7af11 \
    ed988a94a83ac67c2f8afa89dd7d444e61dc2f47ab9e4c75d8c90a46ce779975

export PATH=/work/atrans-br/host/bin:$PATH
if [ "${2:-}" != --test ] && ! command -v atrans-gcc >/dev/null; then
    echo "Run atrans/run-build.sh toolchain first" >&2
    exit 1
fi
prefix=arm-atrans-linux-musleabi
for core in nes snes; do
    echo "Checking $core"
    mkdir "$work/$core"
    cd "$work/$core"
    tar xzf "$dest/source/$core.tar.gz" --strip-components=1
    patch -s -p1 < "$src/$core.patch"
    hostflags=(-O2 -ffunction-sections -fdata-sections "-Wl,--gc-sections")
    if [ "$core" = snes ]; then
        gcc -std=gnu11 -fsyntax-only -DLOAD_FROM_MEMORY -Isource -I. \
            -Ilibretro-common/include source/memmap.c
        gcc "${hostflags[@]}" -Wall -Wextra -Ilibretro-common/include "$src/test-input.c" -o test-input
        ./test-input
    else
        gcc "${hostflags[@]}" -D__LIBRETRO__ -Isrc -Isrc/drivers/libretro \
            -Isrc/drivers/libretro/libretro-common/include "$src/test-ppu.c" -o test-ppu
        ./test-ppu
    fi
    if [ "${2:-}" = --test ]; then continue; fi
    ldflags="-Wl,--gc-sections,--defsym=__atrans_stack=0x10000"
    if [ "$GLASS_UTEXT" = 1 ]; then
        "$src/glass-ld.sh"
        ldflags="$ldflags -T glass.ld"
    fi
    targets=("$core")
    if [ "$core" = snes ]; then targets+=(snes-4m); fi
    make -s -j"$(nproc)" -f "$src/Makefile" core="$core" CC=atrans-gcc \
        LDFLAGS="$ldflags" "${targets[@]}"
    for target in "${targets[@]}"; do
        if [ "${2:-}" != --unstripped ]; then
            OBJDUMP=$prefix-objdump READELF=$prefix-readelf python3 /native/atrans/check-atrans.py "$target"
            $prefix-size "$target"
            $prefix-strip "$target"
        fi
        install -m755 "$target" "$dest/$target"
    done
    if [ "$core" = nes ]; then cp Copying "$dest/nes-license.txt"
    else cp copyright "$dest/snes-license.txt"; fi
done
