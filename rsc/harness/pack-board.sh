#!/usr/bin/env bash
# pack-board.sh: the board's test tree, target/rsc-board.tar, to unpack in
# /mnt/sd/extras/ on the SD card (it makes rsc/ there):
#   rsc/rsc  rsc/tests/board-run.sh  rsc/tests/run-pass/*
# Then, on the board: /mnt/sd/extras/rsc/tests/board-run.sh
# Builds the board binary first (build.sh --board).
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
"$R/build.sh" --board
S=$R/target/board-tree
rm -rf "$S"
mkdir -p "$S/rsc/tests/run-pass"
cp "$R/target/thumbv7m-none-eabi/release/rsc" "$S/rsc/rsc"
cp "$H/board-run.sh" "$S/rsc/tests/"
cp "$R"/tests/run-pass/*.rs "$R"/tests/run-pass/*.stdout "$R"/tests/run-pass/*.outcome "$S/rsc/tests/run-pass/"
tar -C "$S" -cf "$R/target/rsc-board.tar" rsc
echo "pack-board: $R/target/rsc-board.tar"
