#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# release.sh [VERSION]: after build-all.sh, the release files, in
# out/release/:
#   rp2350-native-linux-VERSION.uf2   everything load.sh writes, for
#       drag-and-drop onto the board's BOOTSEL drive (tools/mkuf2.py); it
#       leaves /home and the board config as they are
#   rp2350-extras-VERSION.zip         extras/ with its programs built by
#       the ATRANS gcc (tools/extras-gcc.sh), and tinyrust's board tree in
#       extras/tinyrust/ (tinyrust-board/pack-board.sh), the compiler
#       extras/rust's build.sh scripts use, and those Rust ports prebuilt;
#       MMBasic (the mmbasic-anywhere submodule) in extras/mmbasic; and
#       xweb and unarc (extras/xweb/build.sh, extras/unarc/build.sh)
#   SHA256SUMS
# VERSION defaults to `git describe --tags --always --dirty`.
# The GitHub workflow (.github/workflows/release.yml) runs this.
set -euo pipefail
cd "$(dirname "$0")/.."
. tools/preflight.sh
V=${1:-$(git describe --tags --always --dirty)}
STUB=boot/target/thumbv8m.main-none-eabihf/release/nativeboot
for f in $STUB out/xip.romfs out/rp2350.dtb out/rootfs.squashfs out/xipImage out/atrans-sysroot.tar.gz; do
  need_file $f 'Run ./build-all.sh first.'
done
grep -qx CONFIG_RP2350_GLASS_UTEXT=y out/linux.config || {
  echo 'Release emulators need the Glass SRAM kernel. Run ./run-build.sh kernel with default settings.' >&2
  exit 1
}
need_tool python3 'Install Python 3.'
need_file tinyrust/build.sh 'Run: git submodule update --init tinyrust'
need_file mmbasic-anywhere/ports/linux_rp2350/Makefile 'Run: git submodule update --init mmbasic-anywhere'
R=out/release
rm -rf $R
mkdir -p $R
# the addresses load.sh writes them at
python3 tools/mkuf2.py $R/rp2350-native-linux-$V.uf2 $STUB \
  out/xip.romfs@0x10200000 out/rp2350.dtb@0x103F8000 \
  out/rootfs.squashfs@0x10400000 out/xipImage@0x10D80000
docker build -q -t $BUILD_IMAGE docker >/dev/null
# tinyrust for the extras: its runtime, librsrt.a, with the ATRANS gcc in the
# container (from a copy: runtime/build.sh also writes beside its sources,
# and /native is read-only there), then the compiler and its std on the host
mkdir -p out/tinyrust
docker run --rm -v "$PWD/out:/out" -v "$PWD:/native:ro" -v $WORK_VOLUME:/work --user 0 $BUILD_IMAGE bash -c '
    set -e
    trap "chown -R $1 /out" EXIT
    chown builder /work; chown -R builder /out
    su builder -c "set -e; rm -rf /work/tinyrust-runtime-src; cp -r /native/tinyrust/runtime /work/tinyrust-runtime-src
      sh /work/tinyrust-runtime-src/build.sh gcc /work/tinyrust-runtime-build/gcc
      cp /work/tinyrust-runtime-build/gcc/librsrt.a /out/tinyrust/"
  ' _ "$(id -u):$(id -g)" 2>&1 | tee out/tinyrust-runtime.log
RSRT=out/tinyrust/librsrt.a tinyrust-board/pack-board.sh 2>&1 | tee out/tinyrust-pack.log
# the Rust extras (extras/rust/*/main.rs) as objects, by the host tinyrust
# (pack-board.sh built it) against the packed std; extras-gcc.sh links them
TT=thumbv7em-atrans-linux-musleabi
rm -rf out/tinyrust/obj
mkdir -p out/tinyrust/obj
for d in extras/rust/*/; do
  p=$(basename "$d")
  [ -f "$d/main.rs" ] || continue
  (cd "$d" && TINYRUST_LIB="$OLDPWD/tinyrust-board/target/board-tree/tinyrust/lib/$TT" \
    "$OLDPWD/tinyrust/target/release/tinyrust" --target "$OLDPWD/atrans/$TT.json" \
    -c main.rs -o "$OLDPWD/out/tinyrust/obj/$p.o")
done
# xweb: Rust std X11 browser, cross-built unstripped on the host so
# extras-gcc.sh can run check-atrans.py and strip it into the bundle
CARGO_PROFILE_RELEASE_STRIP=false ATRANS_SYSROOT="$PWD/out/atrans-sysroot.tar.gz" \
  extras/xweb/build.sh 2>&1 | tee out/xweb.log
mkdir -p out/xweb
cp extras/xweb/target/$TT/release/xweb out/xweb/xweb
# unarc, the same way
CARGO_PROFILE_RELEASE_STRIP=false ATRANS_SYSROOT="$PWD/out/atrans-sysroot.tar.gz" \
  extras/unarc/build.sh 2>&1 | tee out/unarc.log
mkdir -p out/unarc
cp extras/unarc/target/$TT/release/unarc out/unarc/unarc
# Resolve the index on the host. The read-only Docker mount need not
# contain Git metadata (in particular, in a linked worktree).
git ls-files -z -- extras | docker run -i --rm -v "$PWD/out:/out" -v "$PWD:/native:ro" -v $WORK_VOLUME:/work --user 0 $BUILD_IMAGE bash -c '
    set -e
    trap "chown -R $1 /out" EXIT
    chown builder /work; chown -R builder /out
    su builder -c "/native/tools/extras-gcc.sh /out/release/rp2350-extras-$2.zip /native/tinyrust-board/target/tinyrust-board.tar /out/tinyrust/obj /out/xweb/xweb /out/unarc/unarc"
  ' _ "$(id -u):$(id -g)" "$V" 2>&1 | tee out/extras-gcc.log
cat > "$R/NOTICE.txt" <<EOF
rp2350-native-linux $V — Third-Party Licenses and Source Notices

Project source and build scripts (MIT, with Linux kernel drivers under GPL-2.0-only):
  https://github.com/jvanderberg/rp2350-native-linux (tag/commit $V)

1. Infineon CYW43439 Wi-Fi Firmware (embedded in nativeboot inside the UF2):
   Copyright (c) Infineon Technologies AG / Cypress Semiconductor Corporation
   NVRAM (nvram_rp2040.bin): Copyright Broadcom Corporation
   Redistributed under the Infineon Permissive Binary License v1.0.
EOF
cat boot/firmware/LICENSE-permissive-binary-license-1.0.txt >> "$R/NOTICE.txt"
printf '\n\n' >> "$R/NOTICE.txt"
cat >> "$R/NOTICE.txt" <<EOF
2. Boot Stub Third-Party Notices (nativeboot inside the UF2):
   nativeboot is licensed under MIT, with vreg_set_voltage (pico-sdk) and
   rp235x-pac under BSD-3-Clause, cyw43 / cyw43-pio (Embassy) under MIT,
   memory.x and sd.rs pl022_divs (rp-hal) under MIT, and statically linked
   Rust crates (see boot/Cargo.lock at tag/commit $V) under MIT / Apache-2.0 /
   BSD-3-Clause / Unlicense / Unicode-3.0.

   --- MIT License (rp2350-native-linux) ---
EOF
cat LICENSE >> "$R/NOTICE.txt"
printf '\n   --- MIT License (Embassy cyw43 / cyw43-pio) ---\n' >> "$R/NOTICE.txt"
cat boot/LICENSE-cyw43-pio >> "$R/NOTICE.txt"
printf '\n   --- MIT License (rp-hal) ---\n' >> "$R/NOTICE.txt"
cat boot/LICENSE-rp-hal >> "$R/NOTICE.txt"
printf '\n   --- BSD-3-Clause License (pico-sdk / rp235x-pac) ---\n' >> "$R/NOTICE.txt"
cat boot/LICENSE-BSD-3-Clause >> "$R/NOTICE.txt"
cat >> "$R/NOTICE.txt" <<EOF

3. Open-Source Components (GPL-2.0 / GPL-3.0 / LGPL-2.1 / MIT / BSD):
   The UF2 image contains compiled binaries including Linux 6.12 (GPL-2.0-only),
   BusyBox (GPL-2.0), uClibc-ng (LGPL-2.1), musl (MIT), TinyCC (LGPL-2.1-or-later),
   Dropbear (MIT), htop (GPL-2.0), nano (GPL-3.0), bc (GPL-2.0+/LGPL-2.1+), lrzsz (GPL-2.0),
   libgpiod (LGPL-2.1), and i2c-tools (GPL-2.0). Complete corresponding source
   build definitions, pinned upstream revisions, and patches are provided in
   the repository at tag/commit $V.

   crystalx (in the rootfs inside the UF2) embeds subsetted DejaVu fonts
   (see fonts/LICENSE at tag/commit $V) and packed 1-bit X.Org bitmap font
   strikes (misc-fixed and Adobe 75dpi/100dpi):

   --- X.Org Bitmap Font Notices (fonts/LICENSE-glass-bitmaps) ---
EOF
cat fonts/LICENSE-glass-bitmaps >> "$R/NOTICE.txt"
cat >> "$R/NOTICE.txt" <<EOF

4. Extras bundle (rp2350-extras-$V.zip):
   Includes sources and license texts for extras (Wolf4SDL, doomgeneric,
   Vim, zip/unzip), tinyrust, xweb, unarc, and MMBasic Anywhere. xweb and
   unarc statically link Rust crates (see their Cargo.lock files at
   tag/commit $V) under MIT / Apache-2.0 / ISC / BSD-3-Clause /
   Unicode-3.0; unarc's archive decoders are unarj-rs (MIT) and delharc
   (MIT or Apache-2.0).
   extras/consoles includes FCEUmm and Snes9x 2005 with their source
   archives, patches and licenses. See nes-license.txt and snes-license.txt
   for terms, including the Snes9x noncommercial restriction. The only
   cartridge supplied is Coral Rush, an original MIT-licensed racing demo
   with source in extras/consoles/coral-rush/.
   extras/mac includes the Glass frontend, umac and Musashi sources and
   patch. See extras/mac/README.md for credits and the GPLv2 license.
   Supply your own Macintosh ROM and system disk.
EOF
if command -v sha256sum >/dev/null; then sum="sha256sum"; else sum="shasum -a 256"; fi
(cd $R && $sum -- *.uf2 *.zip NOTICE.txt > SHA256SUMS)
ls -l $R
