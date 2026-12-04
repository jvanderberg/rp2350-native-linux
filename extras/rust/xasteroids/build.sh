#!/bin/sh
# build.sh: compile the xasteroids port on the board with tinyrust, the board's
# Rust-subset compiler: ./tinyrust/tinyrust when there is one, else
# /mnt/sd/extras/tinyrust/tinyrust, where tinyrust-board/pack-board.sh's tree
# goes (with its lib/); TINYRUST=path picks another. Scratch goes to
# TINYRUST_TMP (default /mnt/sd/.tinyrust-tmp; never /tmp, a small RAM disk).
# -Z time-passes prints the pass times and the compile's peak memory.
#
# The compile needs about 1.5 MiB of contiguous ATRANS pool (armrun: peak
# 2180 KiB, data block 1524 KiB): check "largest free" in /proc/atrans.
#   ./build.sh          build ./xasteroids
#   ./xasteroids        run it (./xasteroids -demo: the computer plays)
cd "$(dirname "$0")" || exit 1
if [ -z "$TINYRUST" ]; then
	TINYRUST=/mnt/sd/extras/tinyrust/tinyrust
	[ -x ./tinyrust/tinyrust ] && TINYRUST=./tinyrust/tinyrust
fi
export TINYRUST_TMP=${TINYRUST_TMP:-/mnt/sd/.tinyrust-tmp}
mkdir -p "$TINYRUST_TMP" || exit 1
# Link to a temporary name, then rename: safe while the old one runs.
"$TINYRUST" -Z time-passes main.rs -o xasteroids.new && mv xasteroids.new xasteroids
