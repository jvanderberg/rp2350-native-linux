#!/bin/sh
# rustc-remap.sh RUSTC ARG...: cargo's rustc wrapper for tinyrust (.cargo/config.toml).
# With the toolchain's rust-src component installed, rustc writes std's
# source paths (panic locations in std code inlined into tinyrust) as their local
# path, $SYSROOT/lib/rustlib/src/rust/library/..., not /rustc/COMMIT/library/...:
# the home directory lands in the binaries, and the board binary's .rodata
# grows (~390 B). This maps them back, so a build is the same with rust-src
# or without it.
rustc=$1
shift
sysroot=$("$rustc" --print sysroot 2>/dev/null) || sysroot=
commit=$("$rustc" -vV 2>/dev/null | sed -n 's/^commit-hash: //p')
if [ -n "$sysroot" ] && [ -n "$commit" ]; then
	exec "$rustc" "$@" "--remap-path-prefix=$sysroot/lib/rustlib/src/rust=/rustc/$commit"
fi
exec "$rustc" "$@"
