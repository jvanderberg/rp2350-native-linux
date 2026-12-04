#!/bin/sh
# build.sh: compile the stackfall port on the board with tinyrust, the board's
# Rust-subset compiler: ./tinyrust/tinyrust when there is one, else
# /mnt/sd/extras/tinyrust/tinyrust, where tinyrust-board/pack-board.sh's tree
# goes (with its lib/); TINYRUST=path picks another. Scratch goes to
# TINYRUST_TMP (default /mnt/sd/.tinyrust-tmp; never /tmp, a small RAM disk).
# -Z time-passes prints the pass times and the compile's peak memory.
#
# term.c, the terminal half, is compiled by the board's tcc and linked in.
# Check "largest free" in /proc/atrans first: the compile needs a block of
# contiguous ATRANS pool about as big as its peak.
#   ./build.sh          build ./stackfall
#   ./stackfall         play it (./stackfall --demo N: a headless test)
cd "$(dirname "$0")" || exit 1
if [ -z "$TINYRUST" ]; then
	TINYRUST=/mnt/sd/extras/tinyrust/tinyrust
	[ -x ./tinyrust/tinyrust ] && TINYRUST=./tinyrust/tinyrust
fi
export TINYRUST_TMP=${TINYRUST_TMP:-/mnt/sd/.tinyrust-tmp}
mkdir -p "$TINYRUST_TMP" || exit 1
# Link to a temporary name, then rename: safe while the old one runs.
"$TINYRUST" -Z time-passes main.rs term.c -o stackfall.new && mv stackfall.new stackfall
