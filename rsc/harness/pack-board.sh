#!/usr/bin/env bash
# pack-board.sh: the board's test tree, target/rsc-board.tar, to unpack in
# /mnt/sd/extras/ on the SD card (it makes rsc/ there):
#   rsc/rsc  rsc/lib/{librsrt.a,libstd.a,std.rmeta}  rsc/tests/board-run.sh
#   rsc/tests/run-pass/*
# Then, on the board: /mnt/sd/extras/rsc/tests/board-run.sh
# Builds the board binary and rsc-host first (build.sh); rsc-host, of the
# same tree (one BUILD_ID), makes std.rmeta and libstd.a.
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
"$R/build.sh"
S=$R/target/board-tree
rm -rf "$S"
mkdir -p "$S/rsc/tests/run-pass" "$S/rsc/lib"
cp "$R/target/thumbv7m-none-eabi/release/rsc" "$S/rsc/rsc"
# the runtime beside rsc, where it looks for it (rsc/README.md, "Install layout")
if [ ! -f "$R/runtime/librsrt.a" ]; then
	echo "pack-board: no runtime/librsrt.a; build it first:" >&2
	echo "  ROOT=/work/rsc-spike/root tcc/run-host.sh sh /native/rsc/runtime/build.sh gcc" >&2
	exit 1
fi
# and of these sources: a runtime source newer than the library means it
# was not rebuilt (a symbol rsc now calls may be missing from it)
stale=$(find "$R/runtime" -maxdepth 1 \( -name '*.c' -o -name '*.h' -o -name build.sh \) -newer "$R/runtime/librsrt.a" | sort)
if [ -n "$stale" ]; then
	echo "pack-board: runtime/librsrt.a is older than:" $stale >&2
	echo "  rebuild it: ROOT=/work/rsc-spike/root tcc/run-host.sh sh /native/rsc/runtime/build.sh gcc" >&2
	exit 1
fi
cp "$R/runtime/librsrt.a" "$S/rsc/lib/"
"$R/target/release/rsc-host" -Z build-std -o "$S/rsc/lib"
cp "$H/board-run.sh" "$S/rsc/tests/"
cp "$R"/tests/run-pass/*.rs "$R"/tests/run-pass/*.stdout "$R"/tests/run-pass/*.outcome "$R"/tests/run-pass/*.stdin "$S/rsc/tests/run-pass/"
tar -C "$S" -cf "$R/target/rsc-board.tar" rsc
echo "pack-board: $R/target/rsc-board.tar"
