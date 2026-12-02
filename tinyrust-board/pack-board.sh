#!/usr/bin/env bash
# pack-board.sh: the board's test tree, target/tinyrust-board.tar, to unpack in
# /mnt/sd/extras/ on the SD card (it makes tinyrust/ there):
#   tinyrust/tinyrust  tinyrust/lib/{librsrt.a,libstd.a,std.rmeta}  tinyrust/tests/board-run.sh
#   tinyrust/tests/run-pass/*
# Then, on the board: /mnt/sd/extras/tinyrust/tests/board-run.sh
# Builds the board binary and tinyrust-host first (build.sh); tinyrust-host, of the
# same tree (one BUILD_ID), makes std.rmeta and libstd.a.
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
"$R/build.sh"
S=$R/target/board-tree
rm -rf "$S"
mkdir -p "$S/tinyrust/tests/run-pass" "$S/tinyrust/lib"
cp "$R/target/thumbv7m-none-eabi/release/tinyrust" "$S/tinyrust/tinyrust"
# the runtime beside tinyrust, where it looks for it (tinyrust/README.md, "Install layout")
if [ ! -f "$R/runtime/librsrt.a" ]; then
	echo "pack-board: no runtime/librsrt.a; build it first:" >&2
	echo "  ROOT=/work/rsc-spike/root tcc/run-host.sh sh /native/tinyrust/runtime/build.sh gcc" >&2
	exit 1
fi
# and of these sources: a runtime source newer than the library means it
# was not rebuilt (a symbol tinyrust now calls may be missing from it)
stale=$(find "$R/runtime" -maxdepth 1 \( -name '*.c' -o -name '*.h' -o -name build.sh \) -newer "$R/runtime/librsrt.a" | sort)
if [ -n "$stale" ]; then
	echo "pack-board: runtime/librsrt.a is older than:" $stale >&2
	echo "  rebuild it: ROOT=/work/rsc-spike/root tcc/run-host.sh sh /native/tinyrust/runtime/build.sh gcc" >&2
	exit 1
fi
cp "$R/runtime/librsrt.a" "$S/tinyrust/lib/"
"$R/target/release/tinyrust-host" -Z build-std -o "$S/tinyrust/lib"
cp "$H/board-run.sh" "$S/tinyrust/tests/"
cp "$R"/tests/run-pass/*.rs "$R"/tests/run-pass/*.stdout "$R"/tests/run-pass/*.outcome "$R"/tests/run-pass/*.stdin "$S/tinyrust/tests/run-pass/"
tar -C "$S" -cf "$R/target/tinyrust-board.tar" tinyrust
echo "pack-board: $R/target/tinyrust-board.tar"
