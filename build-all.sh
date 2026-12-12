#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Build everything load.sh needs, from an empty work volume, in order:
#   1. the native Buildroot (toolchain, uClibc-ng FDPIC, busybox): its
#      toolchain builds the kernel, its tree seeds the pins build, and it
#      downloads the busybox source busybox-atrans is built from
#   2. the ATRANS toolchain and packages, claude-guest-mcp
#      -> out/atrans-root, out/atrans-sysroot.tar.gz
#   3. tcc for the board against that sysroot, plus v4 programs -> out/tcc-root
#   4. the pins userland (libpio, MicroPython, ...; PIO tests built by the
#      ATRANS gcc and by tcc) -> out/pins-root
#   5. the root filesystem again, with the three trees, and the kernel
#      -> out/rootfs.squashfs, out/xip.romfs, out/xipImage, out/rp2350.dtb
#   6. the boot stub -> boot/target/thumbv8m.main-none-eabihf/release/nativeboot
# Each step is incremental: running it again rebuilds what changed.
# Then: ./load.sh (it never formats /home or touches the board config).
set -euo pipefail
cd "$(dirname "$0")"
step() { printf '\n==== build-all: %s\n' "$*"; }

step "1/6 native rootfs (Buildroot)"
./run-build.sh rootfs
step "2/6 ATRANS toolchain, programs, tree"
atrans/run-build.sh all
step "3/6 tcc"
if command -v sha256sum >/dev/null 2>&1; then
  tcc_sum=$(sha256sum tcc/patches/*.patch | sha256sum | awk '{print $1}')
else
  tcc_sum=$(shasum -a 256 tcc/patches/*.patch | shasum -a 256 | awk '{print $1}')
fi
if [ ! -d tcc/tinycc ]; then
  tcc/apply-patches.sh
  printf '%s\n' "$tcc_sum" > tcc/tinycc/.patches.sum
elif [ "$(cat tcc/tinycc/.patches.sum 2>/dev/null || true)" != "$tcc_sum" ]; then
  echo "TinyCC patches changed; re-applying cleanly into tcc/tinycc..." >&2
  rm -rf tcc/tinycc
  tcc/apply-patches.sh
  printf '%s\n' "$tcc_sum" > tcc/tinycc/.patches.sum
fi
tcc/run-host.sh sh /native/tcc/import-sysroot.sh /native/out/atrans-sysroot.tar.gz
tcc/run-host.sh sh /native/tcc/host-build.sh
BOARD_LIBC=/usr/lib/atrans tcc/run-host.sh sh /native/tcc/native-build.sh /native/out/tcc-root
atrans/run-build.sh pic
step "4/6 pins"
pins/run-build.sh root
step "5/6 rootfs with the trees, kernel"
./run-build.sh all
step "6/6 boot stub"
(cd boot && cargo build --release --locked)
ls -l out/xipImage out/rp2350.dtb out/rootfs.squashfs out/xip.romfs \
  boot/target/thumbv8m.main-none-eabihf/release/nativeboot
