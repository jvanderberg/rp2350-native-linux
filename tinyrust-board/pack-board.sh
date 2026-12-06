#!/usr/bin/env bash
# pack-board.sh: the board's tinyrust tree, target/tinyrust-board.tar, to
# unpack in /mnt/sd/extras/ on the SD card (it makes tinyrust/ there):
#   tinyrust/tinyrust                     the board binary (build.sh)
#   tinyrust/lib/TARGET/std.rmeta, libstd.a, librsrt.a
#                                         TARGET: thumbv7em-atrans-linux-musleabi
#   tinyrust/tests/board-run.sh, tinyrust/tests/run-pass/*
# Then, on the board: /mnt/sd/extras/tinyrust/tests/board-run.sh
# std.rmeta and libstd.a come from the host tinyrust of the same tinyrust tree
# (one BUILD_ID), for the board's target spec (atrans/TARGET.json: the
# board's cfg values); librsrt.a is tinyrust's runtime/librsrt.a, built in
# the container (tinyrust/runtime/README.md); RSRT=another librsrt.a, built
# from the same runtime sources (tools/release.sh builds one in the
# container, where the submodule is read-only). TINYRUST_SRC=the tinyrust tree
# (default: the tinyrust/ submodule beside this directory); another tree
# builds the board binary too (its build.sh --rp2350-linux, of this crate against
# it), and the pack stops unless the binary carries the host's build ID.
set -euo pipefail
P=$(cd "$(dirname "$0")" && pwd)
REPO=$(dirname "$P")
T=${TINYRUST_SRC:-$REPO/tinyrust}
RSRT=${RSRT:-$T/runtime/librsrt.a}
TARGET=$(sed -n 's/^ *name: "\(.*\)",$/\1/p' "$P/src/target.rs")
if [[ -n ${TINYRUST_SRC:-} ]]; then
	RP2350_LINUX=$REPO "$T/build.sh" --rp2350-linux
	B=$T/target/thumbv7m-none-eabi/release/tinyrust
else
	"$P/build.sh"
	B=$P/target/thumbv7m-none-eabi/release/tinyrust
fi
"$T/build.sh" --host
# one tinyrust: the board binary reads only std.rmeta of its own build
id=$("$T/target/release/tinyrust" --version | sed -n 's/.*build \([0-9a-f]*\)).*/\1/p')
if [[ -z $id ]] || ! LC_ALL=C grep -aqF "build $id)" "$B"; then
	echo "pack-board: $B is not tinyrust build ${id:-?} (the host tinyrust of $T)" >&2
	exit 1
fi
S=$P/target/board-tree
rm -rf "$S"
mkdir -p "$S/tinyrust/tests/run-pass" "$S/tinyrust/lib/$TARGET"
cp "$B" "$S/tinyrust/tinyrust"
# the runtime beside tinyrust, where it looks for it: lib/TARGET/
if [ ! -f "$RSRT" ]; then
	echo "pack-board: no $RSRT; build it first:" >&2
	echo "  ROOT=/work/rsc-spike/root tcc/run-host.sh sh /native/tinyrust/runtime/build.sh gcc" >&2
	exit 1
fi
# and of these sources: a runtime source newer than the library means it
# was not rebuilt (a symbol tinyrust now calls may be missing from it)
stale=$(find "$T/runtime" -maxdepth 1 \( -name '*.c' -o -name '*.h' -o -name build.sh \) -newer "$RSRT" | sort)
if [ -n "$stale" ]; then
	echo "pack-board: $RSRT is older than:" $stale >&2
	echo "  rebuild it: ROOT=/work/rsc-spike/root tcc/run-host.sh sh /native/tinyrust/runtime/build.sh gcc" >&2
	exit 1
fi
cp "$RSRT" "$S/tinyrust/lib/$TARGET/"
"$T/target/release/tinyrust" --target "$REPO/atrans/$TARGET.json" -Z build-std -o "$S/tinyrust/lib/$TARGET"
cp "$P/board-run.sh" "$S/tinyrust/tests/"
cp "$T"/tests/run-pass/*.rs "$T"/tests/run-pass/*.stdout "$T"/tests/run-pass/*.outcome "$T"/tests/run-pass/*.stdin "$S/tinyrust/tests/run-pass/"
# macOS's tar (bsdtar) would add ._ AppleDouble files and xattr headers
mac=()
tar --version 2>/dev/null | grep -q bsdtar && mac=(--no-mac-metadata --no-xattrs)
COPYFILE_DISABLE=1 tar ${mac[@]+"${mac[@]}"} -C "$S" -cf "$P/target/tinyrust-board.tar" tinyrust
echo "pack-board: $P/target/tinyrust-board.tar"
