#!/usr/bin/env bash
# smoke.sh: the board binary under qemu-arm in rp2350-native-tcc (or under
# armrun on the host: harness/runner.sh): the
# contract check (atrans/check-atrans.py, with the image's
# arm-none-eabi-objdump/readelf), then the driver: --version, a report on a
# file, the errors, spawn (CLONE_VM|CLONE_VFORK + execve; qemu-user makes
# it a fork) and the allocator's stress test. Builds it first (build.sh
# --board). Prints PASS/FAIL per check.
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
REPO=$(dirname "$R")
"$R/build.sh" --board >/dev/null
. "$H/runner.sh"
if [[ $RSC_RUNNER == native ]]; then	# on the host: armrun for qemu-arm (runner.sh)
	run() { N=$REPO Q=$NATIVE_WORK/bin/armrun bash -s; }
else
	run() { docker run --rm -i -e N=/native -e Q=qemu-arm -v "$REPO:/native:ro" rp2350-native-tcc bash -s; }
fi
run <<'IN'
cd "$N/rsc"
B=target/thumbv7m-none-eabi/release/rsc
fail=0
check() {	# check NAME WANT-STATUS WANT-SUBSTRING CMD...
	n=$1 st=$2 want=$3; shift 3
	out=$("$@" 2>&1); got=$?
	if [ "$got" = "$st" ] && case $out in *"$want"*) true ;; *) false ;; esac; then echo "PASS $n"
	else echo "FAIL $n: status $got: $out"; fail=1; fi
}
OBJDUMP=arm-none-eabi-objdump READELF=arm-none-eabi-readelf check check-atrans 0 "ok   $B" python3 "$N/atrans/check-atrans.py" $B
check version 0 "rsc 0.6.0 (" $Q $B --version
check report 0 "src/sys.rs: " $Q $B src/sys.rs
# without std.rmeta beside the binary, a compile stops at the import (M5 on)
check no-std 1 "std.rmeta" $Q $B -c src/sys.rs
check missing-file 1 "no such file or directory" $Q $B nope.rs
check usage 2 "unknown option" $Q $B --bogus
check spawn 0 "spawn: /bin/sh: status 7" $Q $B -Z spawn -- /bin/sh -c 'test "$RSC_SPAWN_TEST" = 1 && exit 7'
check spawn-signal 0 "status 137" $Q $B -Z spawn -- /bin/sh -c 'kill -9 $$'
check alloc-stress 0 "alloc-stress: ok" $Q $B -Z alloc-stress
[ $fail = 0 ] && echo "smoke: PASS" || { echo "smoke: FAIL"; exit 1; }
IN
