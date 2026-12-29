#!/bin/sh
# build.sh: compile glassbrot on the board with tinyrust, and screen.c with
# the board's tcc. TINYRUST=path picks another compiler; scratch goes to
# TINYRUST_TMP (default /mnt/sd/.tinyrust-tmp).
cd "$(dirname "$0")" || exit 1
if [ -z "$TINYRUST" ]; then
	TINYRUST=/mnt/sd/extras/tinyrust/tinyrust
	[ -x ./tinyrust/tinyrust ] && TINYRUST=./tinyrust/tinyrust
fi
export TINYRUST_TMP=${TINYRUST_TMP:-/mnt/sd/.tinyrust-tmp}
mkdir -p "$TINYRUST_TMP" || exit 1
# Link to a temporary name, then rename: safe while the old one runs.
"$TINYRUST" -Z time-passes main.rs screen.c -o glassbrot.new && mv glassbrot.new glassbrot
