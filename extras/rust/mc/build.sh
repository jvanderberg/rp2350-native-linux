#!/bin/sh
# build.sh: compile mc-rs on the board with rsc, the board's Rust-subset
# compiler. ./rsc/ holds rsc and its lib/ (std.rmeta, libstd.a, librsrt.a);
# RSC=path picks another. Scratch goes to RSC_TMP (default
# /mnt/sd/.rsc-tmp; never /tmp, a small RAM disk). -Z time-passes prints
# the pass times and the compile's peak memory.
#   ./build.sh          build ./mc
#   ./mc [left [right]] run it
cd "$(dirname "$0")" || exit 1
RSC=${RSC:-./rsc/rsc}
export RSC_TMP=${RSC_TMP:-/mnt/sd/.rsc-tmp}
mkdir -p "$RSC_TMP" || exit 1
# Link to a temporary name, then rename: safe while the old one runs.
"$RSC" -Z time-passes main.rs -o mc.new && mv mc.new mc
