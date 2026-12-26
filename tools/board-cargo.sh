#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# board-cargo.sh CRATE [board|host]: build a Rust std program of the
# extras (extras/xweb, extras/unarc; its build.sh runs this).
#   board (default)  an ATRANS v3 program for the board's Linux:
#                    CRATE/target/thumbv7em-atrans-linux-musleabi/release/NAME
#                    (NAME: the crate's directory name)
#   host             for this machine, to test it there
#
# The board build compiles Rust's std from source for the board
# (-Z build-std on the pinned toolchain, with RUSTC_BOOTSTRAP) and links it
# with rust-lld against the board's musl: ATRANS musl, whose thread
# pointer is the word the kernel keeps at 0x11000000. Rust's own musl
# targets are A32 code, which the M33 can't run.
#
# Needs the pinned toolchain's rust-src (rustup component add rust-src)
# and the board's sysroot: ATRANS_SYSROOT (or SYSROOT / SYSROOT_TGZ), a
# directory with lib/libc.a or atrans-sysroot.tar.gz (atrans/run-build.sh
# makes out/atrans-sysroot.tar.gz); by default out/atrans-sysroot.tar.gz,
# else ~/.cache/rp2350-native-work/tcc-sysroot-board.
set -euo pipefail
REPO=$(cd "$(dirname "$0")/.." && pwd)
H=$(cd "${1:?usage: board-cargo.sh CRATE [board|host]}" && pwd)
NAME=$(basename "$H")
shift
cd "$H"
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")
case ${1:-board} in
host)
	exec cargo +"$TC" build --locked --release
	;;
board) ;;
*)
	echo "usage: board-cargo.sh CRATE [board|host]" >&2
	exit 2
	;;
esac

W=$H/target/board
mkdir -p "$W"
S=${ATRANS_SYSROOT:-${SYSROOT:-${SYSROOT_TGZ:-}}}
if [ -z "$S" ]; then
	if [ -s "$REPO/out/atrans-sysroot.tar.gz" ]; then
		S=$REPO/out/atrans-sysroot.tar.gz
	else
		S=$HOME/.cache/rp2350-native-work/tcc-sysroot-board
	fi
fi
if [ -f "$S" ]; then
	# a tarball: unpack it once, again when it changes
	if [ ! -f "$W/sysroot/lib/libc.a" ] || [ "$S" -nt "$W/sysroot/.stamp" ]; then
		rm -rf "$W/sysroot"
		mkdir -p "$W/sysroot"
		tar xzf "$S" -C "$W/sysroot"
		touch "$W/sysroot/.stamp"
	fi
	S=$W/sysroot
fi
L=$S/lib
[ -f "$L/libc.a" ] && [ -f "$L/crt1.o" ] || {
	echo "board-cargo.sh: no board sysroot at $S (set ATRANS_SYSROOT; atrans/run-build.sh makes out/atrans-sysroot.tar.gz)" >&2
	exit 1
}
rustup component list --installed --toolchain "$TC" 2>/dev/null | grep -q '^rust-src' || {
	echo "board-cargo.sh: the $TC toolchain needs rust-src: rustup component add rust-src --toolchain $TC" >&2
	exit 1
}
# std links libunwind; with panic=abort nothing in it is needed
if [ ! -f "$W/libunwind.a" ]; then
	AR=$(rustc +"$TC" --print sysroot)/lib/rustlib/$(rustc +"$TC" -vV | sed -n 's/^host: //p')/bin/llvm-ar
	if [ -x "$AR" ]; then
		"$AR" rcs "$W/libunwind.a"
	else
		printf '!<arch>\n' > "$W/libunwind.a"
	fi
fi

# atrans-v3-lld.ld is atrans-v3.ld for lld, which lacks
# ALIGNOF(NEXT_SECTION) (it only aligns the bss)
sed 's/\. = ALIGN(ALIGNOF(NEXT_SECTION));/. = ALIGN(8);/' "$REPO/atrans/atrans-v3.ld" |
	cmp -s - "$REPO/atrans/atrans-v3-lld.ld" || {
	echo "board-cargo.sh: atrans/atrans-v3-lld.ld differs from atrans/atrans-v3.ld" >&2
	exit 1
}
# The target spec gives the rest of the link (crt objects, -lgcc); rustc
# finds the crt objects on the -L native paths.
export RUSTC_BOOTSTRAP=1
export RUSTFLAGS="-L native=$L -L native=$W -C link-arg=-T$REPO/atrans/atrans-v3-lld.ld"
cargo +"$TC" build --locked --release -Z build-std=std,panic_abort \
	-Z build-std-features=optimize_for_size -Z json-target-spec \
	--target "$REPO/atrans/thumbv7em-atrans-linux-musleabi.json"
B=$H/target/thumbv7em-atrans-linux-musleabi/release/$NAME
ls -l "$B"
if [ "${CARGO_PROFILE_RELEASE_STRIP:-true}" = "false" ] && command -v arm-none-eabi-objdump > /dev/null; then
	OBJDUMP=arm-none-eabi-objdump READELF=arm-none-eabi-readelf python3 "$REPO/atrans/check-atrans.py" "$B"
fi
