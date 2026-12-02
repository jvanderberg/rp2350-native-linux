#!/bin/sh
# build.sh: build librsrt.a.
#
#   build.sh gcc [OUT]    atrans-gcc -Os: the shipped library, in OUT
#                         (default /work/rsc-runtime-build/gcc) and copied
#                         to rsc/runtime/librsrt.a, where rsc's harness
#                         looks for it (RSRT=path overrides it there)
#   build.sh tcc [OUT]    the board's tcc under qemu-arm (ROOT = its root),
#                         default OUT /work/rsc-runtime-build/tcc
#   build.sh board [OUT]  on the board itself, with cc; default ./build-board
#   build.sh native [OUT] on the host, no container: arm-none-eabi-gcc -Os
#                         (NATIVE_GCC) for the atrans gcc's target (cortex-m4,
#                         Thumb-2, soft-float, int enums) with the board's
#                         headers (SYSROOT, default NATIVE_WORK's
#                         tcc-sysroot-board: harness/native-setup.sh);
#                         default OUT ./build-native, never copied to
#                         librsrt.a (what the board gets): the harness's
#                         native runner uses it when librsrt.a is stale
#   build.sh              gcc, then tcc
#
# gcc and tcc run in the rp2350-native-tcc image:
#   ROOT=/work/rsc-spike/root tcc/run-host.sh sh /native/rsc/runtime/build.sh
# Plain POSIX sh: the board's is busybox. OUT gets the objects, librsrt.a
# and rsrt.h.
set -eu
S=$(cd "$(dirname "$0")" && pwd)
SRC="io.c fmt.c fmt_float.c escape.c dbg.c panic.c panic_ext.c alloc.c cast.c mulo.c dyn.c sys.c env.c main.c exit.c thread.c"

build() {	# build MODE OUT
	mode=$1 out=$2
	case $mode in
	gcc)
		G=${ATRANS_GCC:-/work/atrans-br/host/bin/arm-atrans-linux-musleabi}
		CC="$G-gcc -Os -Wall -Wextra -fno-unwind-tables -fno-asynchronous-unwind-tables"
		AR="$G-ar rcs" ;;
	tcc)
		R=${ROOT:?ROOT=the board tcc root}
		CC="qemu-arm -L $R $R/usr/bin/tcc -Wall"
		AR="qemu-arm -L $R $R/usr/bin/tcc -ar rcs" ;;
	native)
		G=${NATIVE_GCC:-arm-none-eabi-gcc}
		SR=${SYSROOT:-${NATIVE_WORK:-$HOME/.cache/rp2350-native-work}/tcc-sysroot-board}
		[ -d "$SR/include" ] || { echo "build.sh: no $SR/include: run rsc/harness/native-setup.sh" >&2; exit 2; }
		CC="$G -mcpu=cortex-m4 -mthumb -mfloat-abi=soft -fno-short-enums -Os -Wall -Wextra
		 -fno-unwind-tables -fno-asynchronous-unwind-tables -nostdinc -isystem $SR/include
		 -isystem $($G -print-file-name=include) -D__linux__ -D__unix__ -D__gnu_linux__"
		AR="${G%gcc}ar rcs" ;;
	board)
		CC="cc -Wall"
		AR="cc -ar rcs" ;;
	*) echo "build.sh: unknown mode $mode" >&2; exit 2 ;;
	esac
	mkdir -p "$out"
	objs=
	for f in $SRC; do
		o=$out/${f%.c}.o
		$CC -I"$S" -c "$S/$f" -o "$o"
		objs="$objs $o"
	done
	rm -f "$out/librsrt.a"
	$AR "$out/librsrt.a" $objs
	cp "$S/rsrt.h" "$out/"
	echo "built $out/librsrt.a ($mode)"
	if [ "$mode" = gcc ]; then
		cp "$out/librsrt.a" "$S/librsrt.a"
		echo "copied to $S/librsrt.a"
	fi
}

default_out() {
	case $1 in
	board) echo ./build-board ;;
	native) echo "$S/build-native" ;;
	*) echo "/work/rsc-runtime-build/$1" ;;
	esac
}

if [ $# -eq 0 ]; then
	build gcc "$(default_out gcc)"
	build tcc "$(default_out tcc)"
else
	build "$1" "${2:-$(default_out "$1")}"
fi
