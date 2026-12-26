#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# build.sh [board|host]: build the RP2350 config setup Linux CLI.
#   board (default)  ATRANS v3 binary for RP2350 Linux:
#                    target/thumbv7em-atrans-linux-musleabi/release/config
#   host             native binary for this machine (fast UI prototyping)
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
REPO=$(dirname "$(dirname "$H")")
cd "$H"
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")

case ${1:-board} in
host)
	exec cargo +"$TC" build --locked --release
	;;
board) ;;
*)
	echo "usage: build.sh [board|host]" >&2
	exit 2
	;;
esac

W=$H/target/board
mkdir -p "$W"
S=${ATRANS_SYSROOT:-}
if [ -z "$S" ]; then
	if [ -s "$REPO/out/atrans-sysroot.tar.gz" ]; then
		S=$REPO/out/atrans-sysroot.tar.gz
	elif [ -f "$REPO/xserver/target/board/sysroot/lib/libc.a" ]; then
		S=$REPO/xserver/target/board/sysroot
	else
		S=$HOME/.cache/rp2350-native-work/tcc-sysroot-board
	fi
fi
if [ -f "$S" ]; then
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
	echo "build.sh: no board sysroot at $S" >&2
	exit 1
}
rustup component list --installed --toolchain "$TC" 2>/dev/null | grep -q '^rust-src' || {
	echo "build.sh: the $TC toolchain needs rust-src: rustup component add rust-src --toolchain $TC" >&2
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

sed 's/\. = ALIGN(ALIGNOF(NEXT_SECTION));/. = ALIGN(8);/' "$REPO/atrans/atrans-v3.ld" |
	cmp -s - "$REPO/atrans/atrans-v3-lld.ld" || {
	echo "build.sh: atrans/atrans-v3-lld.ld differs from atrans/atrans-v3.ld" >&2
	exit 1
}

export RUSTC_BOOTSTRAP=1
export RUSTFLAGS="-L native=$L -L native=$W -C link-arg=--defsym=__atrans_stack=0x8000 -C link-arg=-T$REPO/atrans/atrans-v3-lld.ld"
cargo +"$TC" build --locked --release -Z build-std=std,panic_abort \
	-Z build-std-features=optimize_for_size -Z json-target-spec \
	--target "$REPO/atrans/thumbv7em-atrans-linux-musleabi.json"

B=$H/target/thumbv7em-atrans-linux-musleabi/release/config
if command -v arm-none-eabi-objdump > /dev/null; then
	OBJDUMP=arm-none-eabi-objdump READELF=arm-none-eabi-readelf python3 "$REPO/atrans/check-atrans.py" "$B"
fi
ls -lh "$B"
