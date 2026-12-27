#!/usr/bin/env bash
# Runs inside the container (see run-build.sh). /src = src/ (Buildroot),
# /native = the repository (read-only), /out = out/, /work = the work volume.
set -euo pipefail
KVER=${KVER:-6.12.116}
JOBS=$(nproc)
export BR2_DL_DIR=/work/dl
# NATIVE_TAG=name gives a build its own Buildroot and kernel trees
# (/work/arm-br-name, /work/arm-linux-VER-name), seeded from the untagged
# ones, so parallel builds don't share a tree. The Buildroot tree is 6.7 GB,
# so a tagged kernel-only build doesn't copy it: it uses the untagged tree's
# toolchain (read only) unless the tag already has a tree of its own.
stage=${1:-all}
BR=/work/arm-br${NATIVE_TAG:+-$NATIVE_TAG}
K=/work/arm-linux-$KVER${NATIVE_TAG:+-$NATIVE_TAG}
if [[ -n ${NATIVE_TAG:-} ]]; then
  if [[ ! -d $BR && $stage == kernel ]]; then
    BR=/work/arm-br
  elif [[ ! -d $BR && -d /work/arm-br ]]; then
    cp -a /work/arm-br "$BR"
  fi
  [[ -d $K || ! -d /work/arm-linux-$KVER ]] || cp -a "/work/arm-linux-$KVER" "$K"
fi

rootfs() {
  mkdir -p $BR
  cp /native/buildroot.defconfig $BR/defconfig
  make -C /src/buildroot O=$BR BR2_DEFCONFIG=$BR/defconfig defconfig
  # Buildroot patches a package once, when it extracts it: a package whose
  # patches/<package>/ changed since this tree built it is extracted again
  local d pkg sum
  for d in /native/patches/*/; do
    pkg=$(basename "$d")
    sum=$(cat "$d"* | sha256sum | cut -d' ' -f1)
    if [[ "$(cat $BR/.patches-$pkg.sum 2>/dev/null)" != "$sum" ]]; then
      make -C $BR $pkg-dirclean
      echo "$sum" > $BR/.patches-$pkg.sum
    fi
  done
  make -C $BR -j"$JOBS"
  cp $BR/images/rootfs.cpio /out/
  cp $BR/images/rootfs.squashfs /out/
}

kernel() {
  local CROSS
  CROSS=$(ls $BR/host/bin/arm-*-gcc | head -1); CROSS=${CROSS%gcc}
  if [[ ! -d $K ]]; then
    mkdir -p "$K" && curl -fsSL "https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$KVER.tar.xz" | tar xJ -C "$K" --strip-components=1
  fi
  cd "$K"
  /native/linux/apply.sh "$K"
  make ARCH=arm CROSS_COMPILE=$CROSS tinyconfig
  scripts/kconfig/merge_config.sh -m .config /native/linux.fragment /native/linux-devices.fragment /native/linux-pins.fragment \
    ${SRAM_DATA:+/native/linux-sram-data.fragment}
  if [[ ${GLASS_UTEXT:-1} == 1 ]]; then
    # Keep the highest-ranked kernel functions and all section markers.
    # apply.sh refreshes the full list on every build.
    scripts/config --enable RP2350_GLASS_UTEXT
    sed -i '1101,$ { /^__sram__/!d; }' arch/arm/mach-rp2350/sram-text.lds.inc
  fi
  make ARCH=arm CROSS_COMPILE=$CROSS olddefconfig
  make ARCH=arm CROSS_COMPILE=$CROSS -j"$JOBS" xipImage
  # SRAM below 0x20068000 (the I/O area shared with core 1, then the boot
  # stub's RAM at 0x2006C000) that the kernel image leaves free becomes the
  # sram-text MTD device (tests/sramload.c)
  # (after the kernel's own SRAM: its data with SRAM_DATA, its hot code with
  # HOT_TEXT)
  local sram=0x20000000 end=
  if grep -q '^CONFIG_RP2350_SRAM_DATA=y' .config; then
    end=$(awk '$3 == "_end" {print $1}' System.map)
  elif grep -q '^CONFIG_RP2350_HOT_TEXT=y' .config; then
    end=$(awk '$3 == "__sram_bss_end" {b = $1} $3 == "__sram_text_end" {t = $1} END {print b ? b : t}' System.map)
  fi
  [[ -z $end ]] || sram=$(printf '0x%x' $(( (0x$end + 0xfff) & ~0xfff )))
  # the HDMI display's area (boot/glass/src/area.rs: 0x2003D000 up) needs
  # sram-text to keep 4 KiB below it (boot/src/fdt.rs), or the stub leaves
  # the display off. With SRAM_DATA that is expected (a warning); with the
  # hot code alone it is a hot list (linux/mach-rp2350/sram-text.lds.inc)
  # that, with the linker's veneers, outgrew its room: an error
  if [[ ${GLASS_UTEXT:-1} == 1 ]]; then
    # The MTD keeps 4 KiB, followed by alignment to an 8 KiB stack slot.
    if ! grep -qx CONFIG_RP2350_GLASS_UTEXT=y .config || (( sram > 0x20027000 )); then
      echo "build.sh: kernel configuration or SRAM footprint incompatible with GLASS_UTEXT" >&2
      exit 1
    fi
  fi
  if (( sram > 0x2003c000 )); then
    echo "build.sh: the kernel's SRAM ends at $sram, past 0x2003c000: no room for the HDMI display" >&2
    if ! grep -q '^CONFIG_RP2350_SRAM_DATA=y' .config; then
      echo "build.sh: drop the coldest entries (the last lines) of linux/mach-rp2350/sram-text.lds.inc" >&2
      exit 1
    fi
  fi
  ${CROSS}cpp -nostdinc -I include -undef -x assembler-with-cpp \
    -DSRAM_TEXT_BASE=$sram -DSRAM_TEXT_SIZE=$(printf '0x%x' $((0x20068000 - sram))) \
    ${PINS_TESTFS:+-DPINS_TESTFS} \
    /native/rp2350.dts | scripts/dtc/dtc -I dts -O dtb -o /out/rp2350.dtb -
  cp arch/arm/boot/xipImage vmlinux System.map /out/
  cp .config /out/linux.config
}

case "$stage" in
  rootfs) rootfs;;
  kernel) kernel;;
  all) rootfs; kernel;;
esac
