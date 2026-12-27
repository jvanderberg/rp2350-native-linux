#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Build in the Linux container, or run just the host tests with --test.
set -euo pipefail
export GLASS_UTEXT=${GLASS_UTEXT:-1}
case $GLASS_UTEXT in
    0|1) ;;
    *) echo 'Set GLASS_UTEXT to 0 or 1' >&2; exit 2;;
esac
src=$(cd "$(dirname "$0")" && pwd)
case ${2:-} in
    ""|--unstripped|--test|--profile|--sample) ;;
    *) echo 'usage: build-gcc.sh OUT [--test|--unstripped|--profile|--sample]' >&2; exit 2;;
esac
mkdir -p "$1/source"
dest=$(cd "$1" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
fetch() {
    local path="$dest/source/$1.tar.gz"
    if [ ! -s "$path" ]; then
        curl -fsSL --retry 3 "https://codeload.github.com/evansm7/$2/tar.gz/$3" -o download
        echo "$4  download" | sha256sum -c -
        mv download "$path"
    else
        echo "$4  $path" | sha256sum -c -
    fi
    mkdir -p "$5"
    tar -xzf "$path" --strip-components=1 -C "$5"
}
fetch umac umac b62d3c6e725ca2ac2224e710b3cee765dbc35e45 \
    abd7b0ddbcedca0621961ce5bc2ea8338ce67ffe1de88c56aa4cea000dc09a59 .
# The Musashi submodule at that revision.
fetch musashi Musashi b3144f12c1296d8fbb600eea13f5db71ffb1b8d8 \
    232276ad80404f01429f0abc0b9e9a74ae1fe37be914a5a211bfdeddbac58188 external/Musashi
patch -s -p1 < "$src/umac.patch"
cp "$src/mac_ops.h" external/Musashi/
make -s -C external/Musashi m68kops.c
# Install continuations only in the profiled addressing modes.
# Musashi generates several different modes from each template.
cp "$src/mac_follow.h" external/Musashi/
awk '
    /^#include "m68kcpu.h"/ { print; print "#include \"mac_follow.h\""; next }
    /^static void m68k_op_and_16_er_d\(/    { hook = "poll" }
    /^static void m68k_op_btst_8_s_di\(/    { hook = "btst" }
    /^static void m68k_op_cmp_32_ai\(/      { hook = "cmp" }
    /^static void m68k_op_movem_32_er_pi\(/ { hook = "movem" }
    /^static void m68k_op_subq_32_d\(/      { hook = "subq" }
    /^static void m68k_op_cmp_(16|32)_ai\(/ { scan = ($0 ~ /_32_/ ? "types" : "ids") }
    /^{/ && scan {
        print
        print "\tif (mac_resource_scan(" (scan == "types" ? 1 : 0) ")) return;"
        scan = ""; scans++; next
    }
    /^static void m68k_op_movem_32_re_pd\(/ { fast = "mac_trap_save" }
    /^static void m68k_op_lea_32_aw\(/      { fast = "mac_toolbox_target" }
    /^static void m68k_op_movem_32_er_pi\(/ { fast = "mac_check_ram" }
    /^static void m68k_op_movem_32_re_ai\(/ { fast = "mac_fill_ram" }
    /^{/ && fast {
        print
        print "\tif (" fast "()) return;"
        fast = ""; spans++; next
    }
    /^}/ && hook { print "\tmac_after_" hook "();"; hook = ""; n++ }
    { print }
    END { if (n != 5 || scans != 2 || spans != 4) exit 1 }
' external/Musashi/m68kops.c > ops.c
mv ops.c external/Musashi/m68kops.c
flags=(-std=gnu11 -Os -fno-strict-aliasing -fwrapv -ffunction-sections -fdata-sections
       -Iinclude -Iexternal/Musashi '-DMUSASHI_CNF="../include/m68kconf.h"'
       -DUMAC_MEMSIZE=1024 -DDISP_WIDTH=640 -DDISP_HEIGHT=480 -Wl,--gc-sections)
core=(src/{main,rom,via,scc,disc}.c external/Musashi/{m68kcpu,m68kdasm,m68kops}.c)
gcc "${flags[@]}" "$src/test.c" "${core[@]}" -lm -o test-mac
./test-mac
if [ "${2:-}" = --test ]; then exit 0; fi
export PATH=/work/atrans-br/host/bin:$PATH
command -v atrans-gcc >/dev/null || { echo 'Run atrans/run-build.sh toolchain first' >&2; exit 1; }
# Keep the opcode handlers compact and optimize across the CPU/bus boundary.
flags+=(-flto=4 -Wl,--defsym=__atrans_stack=0x10000)
target=mac
if [[ ${2:-} == --sample ]]; then
    flags+=(-DMAC_SAMPLE)
    target=mac-sample
fi
if [[ ${2:-} == --profile ]]; then
    mkdir profile
    atrans-gcc "${flags[@]}" -fprofile-generate="$work/profile" -fprofile-update=single \
        "$src/mac.c" "${core[@]}" -lm -o mac
    /q/qemu-arm-static ./mac --benchmark /train/Plus.rom /train/Boot.dsk
    flags+=(-fprofile-use="$work/profile" -fprofile-correction -Werror=missing-profile)
fi
if [[ $GLASS_UTEXT == 1 ]]; then
    sed '/^  \.note\.gnu\.build-id/i\
  INCLUDE glass-ram.ld' /native/atrans/atrans-v3.ld > glass.ld
    cp "$src/glass-ram.ld" .
    # Without PGO, cold opcodes share the ordinary .text.m68k_op_*
    # prefix with hot ones. Only move the CPU core in that case.
    if [[ ${2:-} != --profile ]]; then
        sed -i 's/\.text\.m68k\*/.text.m68k_execute* .text.m68ki_*/' glass-ram.ld
    fi
    grep -q 'INCLUDE glass-ram.ld' glass.ld
    flags+=(-T glass.ld -Wl,-Map=mac.map)
fi
atrans-gcc "${flags[@]}" "$src/mac.c" "${core[@]}" -lm -o mac
if [[ -f mac.map && ${2:-} != --unstripped ]]; then cp mac.map "$dest/$target.map"; fi
if [ "${2:-}" != --unstripped ]; then
    prefix=arm-atrans-linux-musleabi
    OBJDUMP=$prefix-objdump READELF=$prefix-readelf python3 /native/atrans/check-atrans.py mac
    $prefix-size mac
    $prefix-strip mac
fi
install -m755 mac "$dest/$target"
