#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# extras-gcc.sh ZIP [TINYRUST_TAR [RUST_OBJ [XWEB_BIN [UNARC_BIN]]]]: in the build container
# (tools/release.sh), after build-all.sh: build the extras/ programs with
# ATRANS gcc and bundle their sources, data files and binaries.
# stdin: git ls-files -z -- extras, from the host.
# TINYRUST_TAR, tinyrust's board tree (tinyrust-board/pack-board.sh), goes in
# as extras/tinyrust/, where extras/rust's build.sh scripts look for the
# compiler. RUST_OBJ: a directory of PORT.o, extras/rust/PORT compiled by the
# host tinyrust (-c), each linked here into extras/rust/PORT/PORT with that
# tree's std and runtime, as the board's tinyrust links them with its cc.
# XWEB_BIN, UNARC_BIN: unstripped extras/xweb and extras/unarc board
# binaries, checked and stripped here.
# Needs the ATRANS toolchain (atrans/run-build.sh), for ws2812 the pins
# build's pioasm and ATRANS libpio (pins/run-build.sh), and for MMBasic the
# mmbasic-anywhere submodule.
# bbs isn't built: bbsctl builds it on the board, for the directory it is
# in (BBSDIR).
set -euo pipefail
ZIP=$1
TINYRUST_TAR=${2:-}
RUST_OBJ=${3:-}
XWEB_BIN=${4:-}
UNARC_BIN=${5:-}
BR=/work/atrans-br
A=$BR/host/bin
PIO=/out/pins-root/usr/lib/atrans
[ -x $A/atrans-gcc ] || { echo "extras-gcc: no ATRANS gcc ($A); run atrans/run-build.sh" >&2; exit 1; }
[ -x /work/pins-host/pioasm ] && [ -f $PIO/lib/libpio.a ] ||
	{ echo "extras-gcc: no pioasm or ATRANS libpio; run pins/run-build.sh" >&2; exit 1; }
W=/work/extras-gcc
rm -rf $W
mkdir -p $W/tmp
# Only tracked paths, never whole directories. Private libraries and
# generated data must stay out even when their names look like sources.
tar -C /native --no-recursion --null -cf - -T - | tar -C $W -xf -
test -f $W/extras/consoles/build-gcc.sh || {
    echo "extras-gcc: expected git ls-files -z -- extras on stdin" >&2
    exit 1
}
chmod -R u+w $W/extras
export PATH=$A:/work/pins-host:$PATH TMPDIR=$W/tmp
cd $W/extras
# Match the release kernel and check all four executable names before stripping.
export GLASS_UTEXT=1
consoles/build-gcc.sh consoles --unstripped
mac/build-gcc.sh mac --unstripped
for player in consoles/nes consoles/snes consoles/snes-4m mac/mac; do
    "$A/arm-atrans-linux-musleabi-readelf" -lW "$player" |
        awk '$1 == "LOAD" && $3 == "0x20029000" { found = 1 } END { exit !found }' ||
        { echo "extras-gcc: missing Glass SRAM segment in $player" >&2; exit 1; }
done
for d in games maze pulse samples httpd tm xterm mc xedit; do
	CC=atrans-gcc CFLAGS="-O2 -Wall" sh $d/build.sh
done
CC=atrans-gcc CFLAGS="-Os" sh vim/build.sh
# Discard the generated binary left by the previous Vim build layout.
rm -f vim/vim.bin
# wolf3d defines its own bool and false, which C23 (gcc 15's default) has
CC="atrans-gcc -O2 -std=gnu17" sh wolf3d/build.sh
CC="atrans-gcc -O2 -std=gnu17" sh doom/build.sh
CC="atrans-gcc -O2 -Wall -I$PIO/include -L$PIO/lib" sh ws2812/build.sh
# MMBasic, from a copy of the submodule (its build writes beside its
# sources, and /native is read-only), with its sample programs
[ -f /native/mmbasic-anywhere/ports/linux_rp2350/Makefile ] ||
	{ echo "extras-gcc: no mmbasic-anywhere; git submodule update --init mmbasic-anywhere" >&2; exit 1; }
rm -rf /work/mmbasic-src
mkdir -p /work/mmbasic-src
tar -C /native/mmbasic-anywhere --exclude=.git --exclude=./ports/linux_rp2350/build -cf - . |
	tar -C /work/mmbasic-src -xf -
sh mmbasic/package.sh /work/mmbasic-src --unstripped

# Reuse the pinned Buildroot recipes and patches for Info-ZIP. The build
# targets stop before installing the tools into Buildroot's rootfs tree.
BR2_DL_DIR=/work/dl make -C "$BR" -j"$(nproc)" zip-build unzip-build
install -D "$BR/build/zip-3.0/zip" zip/zip
install -D "$BR/build/unzip-6.0/unzip" zip/unzip
mkdir -p zip/source/{zip,unzip}
cp /work/dl/zip/zip30.tar.gz zip/source/zip/
cp /work/dl/unzip/unzip_6.0.orig.tar.gz zip/source/unzip/
for package in zip unzip; do
	cp /work/atrans-buildroot/package/"$package"/*.patch "zip/source/$package/"
done

if [ -n "$TINYRUST_TAR" ]; then
	tar -xf "$TINYRUST_TAR"
	[ -x tinyrust/tinyrust ] || { echo "extras-gcc: no tinyrust/tinyrust in $TINYRUST_TAR" >&2; exit 1; }
fi
if [ -n "$RUST_OBJ" ]; then
	TL=tinyrust/lib/thumbv7em-atrans-linux-musleabi
	[ -f $TL/libstd.a ] || { echo "extras-gcc: RUST_OBJ needs tinyrust's tree (TINYRUST_TAR)" >&2; exit 1; }
	n=0
	for o in "$RUST_OBJ"/*.o; do
		[ -e "$o" ] || continue
		p=$(basename "$o" .o)
		# the port's C helpers too (stackfall's term.c), as its build.sh
		# gives them to tinyrust
		c=()
		for f in rust/$p/*.c; do [ -e "$f" ] && c+=("$f"); done
		atrans-gcc -O2 -o rust/$p/$p "$o" ${c[@]+"${c[@]}"} $TL/libstd.a $TL/librsrt.a
		echo "built rust/$p/$p"
		n=$((n + 1))
	done
	[ $n -gt 0 ] || { echo "extras-gcc: no objects in $RUST_OBJ" >&2; exit 1; }
fi
if [ -n "$XWEB_BIN" ]; then
	[ -f "$XWEB_BIN" ] || { echo "extras-gcc: no xweb binary at $XWEB_BIN" >&2; exit 1; }
	install -m 755 "$XWEB_BIN" xweb/xweb
fi
if [ -n "$UNARC_BIN" ]; then
	[ -f "$UNARC_BIN" ] || { echo "extras-gcc: no unarc binary at $UNARC_BIN" >&2; exit 1; }
	install -m 755 "$UNARC_BIN" unarc/unarc
fi

# the binaries: every ELF file in the tree (tinyrust's too)
mapfile -t bins < <(find . -type f -print0 | xargs -0 python3 -c '
import sys
for f in sys.argv[1:]:
    with open(f, "rb") as h:
        if h.read(4) == b"\x7fELF":
            print(f)
' | sort)
[ ${#bins[@]} -gt 0 ] || { echo "extras-gcc: nothing built" >&2; exit 1; }
# the userland's contract check, on the unstripped files (it needs their
# mapping symbols); then strip them
OBJDUMP=$A/arm-atrans-linux-musleabi-objdump READELF=$A/arm-atrans-linux-musleabi-readelf \
	python3 /native/atrans/check-atrans.py "${bins[@]}" > $W/check.txt ||
	{ cat $W/check.txt; echo "extras-gcc: the ATRANS contract check failed" >&2; exit 1; }
$A/arm-atrans-linux-musleabi-strip "${bins[@]}"
printf '%s\n' "${bins[@]}"

python3 /native/tools/extras-zip.py "$ZIP"
