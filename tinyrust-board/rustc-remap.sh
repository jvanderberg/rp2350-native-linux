#!/bin/sh
# rustc-remap.sh RUSTC ARG...: cargo's rustc wrapper (.cargo/config.toml).
# Panic locations name source files, and two kinds of path would land in the
# board binary's .rodata as local paths:
# - std's, with the toolchain's rust-src component installed:
#   $SYSROOT/lib/rustlib/src/rust/library/..., not /rustc/COMMIT/library/...
#   (~390 B more .rodata);
# - the tinyrust crate's, a path dependency outside this workspace, which
#   cargo gives rustc as an absolute path.
# Both are mapped back: std's to /rustc/COMMIT, each crate's own directory
# (CARGO_MANIFEST_DIR) to nothing, so tinyrust's files are src/... as in its
# own build, and a build is the same in any checkout, with rust-src or
# without it.
rustc=$1
shift
if [ -n "$CARGO_MANIFEST_DIR" ]; then
	set -- "$@" "--remap-path-prefix=$CARGO_MANIFEST_DIR/="
fi
sysroot=$("$rustc" --print sysroot 2>/dev/null) || sysroot=
commit=$("$rustc" -vV 2>/dev/null | sed -n 's/^commit-hash: //p')
if [ -n "$sysroot" ] && [ -n "$commit" ]; then
	set -- "$@" "--remap-path-prefix=$sysroot/lib/rustlib/src/rust=/rustc/$commit"
fi
exec "$rustc" "$@"
