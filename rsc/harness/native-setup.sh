#!/usr/bin/env bash
# native-setup.sh: build, on the host (macOS or Linux), what native.sh
# needs in NATIVE_WORK (default ~/.cache/rp2350-native-work), the host's
# counterpart of the rp2350-native-work volume. Run it again after tcc's
# patches, the sysroot or armrun change; each step is redone only when its
# inputs are newer.
#
#   NW/tinycc/              tcc/tinycc (tcc/apply-patches.sh makes it), copied
#   NW/tcc-sysroot-board/   the board's sysroot, from atrans-sysroot.tar.gz
#                           (ATRANS_SYSROOT=PATH; default out/ of this
#                           checkout, else of the main checkout)
#   NW/tcc-cross-board/     armv7m-tcc for the host, and B/ (headers, libtcc1.a,
#                           built with arm-none-eabi-gcc); tcc-cross-build/
#                           is where they are made
#   NW/bin/armrun           harness/armrun/armrun.c, with Unicorn
#
# Needs: a C compiler, make, arm-none-eabi-gcc and Unicorn (macOS:
# brew install arm-none-eabi-gcc unicorn; Debian: gcc-arm-none-eabi
# libunicorn-dev), pkg-config.
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$H/../.." && pwd)
NW=${NATIVE_WORK:-$HOME/.cache/rp2350-native-work}
mkdir -p "$NW/bin"

for t in cc make pkg-config arm-none-eabi-gcc; do
	command -v $t > /dev/null || { echo "native-setup: missing $t" >&2; exit 1; }
done
pkg-config --exists unicorn || { echo "native-setup: missing Unicorn (brew install unicorn)" >&2; exit 1; }

# one setup at a time: every checkout shares NW. Each result is built
# beside its place and renamed into it, so a program that other
# checkouts' harness runs are using is never rewritten under them.
L=$NW/.setup.lock
until mkdir "$L" 2> /dev/null; do
	pid=$(cat "$L/pid" 2> /dev/null || true)
	if [ -n "$pid" ] && ! kill -0 "$pid" 2> /dev/null; then rm -rf "$L"; continue; fi
	sleep 1
done
echo $$ > "$L/pid"
trap 'rm -rf "$L"' EXIT

# tinycc, patched (rsync keeps the times: make rebuilds only what changed)
# (a worktree's tcc/tinycc can be an empty directory: mirrored with
# --delete, it would empty the shared tree every checkout's tcc uses)
[ -f "$REPO/tcc/tinycc/configure" ] || { rmdir "$REPO/tcc/tinycc" 2> /dev/null || true; "$REPO/tcc/apply-patches.sh"; }
[ -f "$REPO/tcc/tinycc/configure" ] || { echo "native-setup: no tcc/tinycc/configure" >&2; exit 1; }
mkdir -p "$NW/tinycc"
rsync -a --delete "$REPO/tcc/tinycc/" "$NW/tinycc/"

# the board's sysroot
tarball=${ATRANS_SYSROOT:-}
if [ -z "$tarball" ]; then
	main=$(cd "$(git -C "$REPO" rev-parse --git-common-dir)/.." && pwd)
	for t in "$REPO/out/atrans-sysroot.tar.gz" "$main/out/atrans-sysroot.tar.gz"; do
		[ -s "$t" ] && { tarball=$t; break; }
	done
fi
[ -s "$tarball" ] || { echo "native-setup: no atrans-sysroot.tar.gz: set ATRANS_SYSROOT (atrans/run-build.sh makes it)" >&2; exit 1; }
S=$NW/tcc-sysroot-board
if [ ! -f "$S/lib/libc.a" ] || [ "$tarball" -nt "$S/.stamp" ]; then
	rm -rf "$S.new" "$S.old"; mkdir -p "$S.new"
	tar xzf "$tarball" -C "$S.new"
	touch "$S.new/.stamp"
	[ -d "$S" ] && mv "$S" "$S.old"
	mv "$S.new" "$S"
	rm -rf "$S.old"
	echo "native-setup: sysroot from $tarball"
fi

# the cross tcc, host -> armv7m (as tcc/host-build.sh), made in
# tcc-cross-build/ and copied to tcc-cross-board/
X=$NW/tcc-cross-build B=$NW/tcc-cross-board
mkdir -p "$X" "$B/B"
(cd "$X" && { [ -f config.mak ] || "$NW/tinycc/configure" --config-predefs=no > /dev/null; } &&
	make -s armv7m-tcc ROOT-armv7m="$S" 2>&1 | grep -v 'does not have any commits' || true)
[ -x "$X/armv7m-tcc" ] || { echo "native-setup: armv7m-tcc did not build" >&2; exit 1; }
if ! cmp -s "$X/armv7m-tcc" "$B/armv7m-tcc"; then
	cp "$X/armv7m-tcc" "$B/armv7m-tcc.new" && mv -f "$B/armv7m-tcc.new" "$B/armv7m-tcc"
fi
ln -sfn "$NW/tinycc/include" "$B/B/include"
if [ ! -f "$B/B/libtcc1.a" ] || [ -n "$(find "$NW/tinycc/lib" -newer "$B/B/libtcc1.a" | head -1)" ]; then
	rm -rf "$X/B"; mkdir -p "$X/B"
	sh "$REPO/tcc/libtcc1.sh" "$NW/tinycc" "$S" "$X/B"
	for f in libtcc1.a runmain.o; do
		cp "$X/B/$f" "$B/B/$f.new" && mv -f "$B/B/$f.new" "$B/B/$f"
	done
	ln -sf libtcc1.a "$B/B/armv7m-libtcc1.a"
fi

# armrun
A=$H/armrun/armrun.c
if [ ! -x "$NW/bin/armrun" ] || [ "$A" -nt "$NW/bin/armrun" ]; then
	cc -O2 -Wall -o "$NW/bin/armrun.new" "$A" $(pkg-config --cflags --libs unicorn)
	mv -f "$NW/bin/armrun.new" "$NW/bin/armrun"
fi
echo "native-setup: $B/armv7m-tcc, $NW/bin/armrun ready"
