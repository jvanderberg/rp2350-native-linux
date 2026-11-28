#!/usr/bin/env bash
# A stand-in for rsc-host, to test the harness's candidate path before rsc
# can compile: run.sh with CANDIDATE=rsc/harness/stub/candidate.sh. It takes
# rsc's arguments (--emit=obj -o OUT.o SRC.rs). For a SRC with a C twin
# here (NAME.c) it compiles the twin to an ARMv7-M object with
# arm-none-eabi-gcc, which the cross tcc then links against the board's
# musl as it will link rsc's objects; for any other SRC it says what rsc
# says: not implemented.
#   hello.c         the same output: PASS
#   panic_bounds.c  rsc's panic layout on stderr, status 101: PASS
#   float_arith.c   floats printed with other digits (%.17g): PASS, as values
#   int_arith.c     one wrong number: FAIL
set -euo pipefail
out= src=
while [[ $# -gt 0 ]]; do
	case $1 in
	-o) out=$2; shift ;;
	-o*) out=${1#-o} ;;
	-*) ;;
	*) src=$1 ;;
	esac
	shift
done
twin=$(dirname "$0")/$(basename "$src" .rs).c
if [[ ! -f $twin ]]; then
	echo "rsc: error: compilation is not implemented yet (stub candidate)" >&2
	exit 1
fi
CC=${ARM_CC:-arm-none-eabi-gcc}
command -v "$CC" >/dev/null || CC=/opt/homebrew/bin/arm-none-eabi-gcc
exec "$CC" -mthumb -march=armv7-m -mfloat-abi=soft -Os -ffreestanding -c -o "$out" "$twin"
