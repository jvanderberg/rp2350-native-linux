#!/bin/bash
# codegen-link-test.sh: the codegen link test (workstream B's, kept with the
# harness). Builds the test object through the
# codegen API (build_link_object in src/codegen/tests.rs), links it with the
# board's tcc under qemu-arm in the rp2350-native-tcc image (as
# spikes/rsc-backend/run.sh does), runs it, and checks the -g link with
# atrans/check-atrans.py.
#
#   rsc/harness/codegen-link-test.sh
#
# ROOT is the board's tcc root in the work volume (default
# /work/rsc-spike/root). Scratch: /work/rsc-infra-codegen-link. Runs through
# tcc/run-host.sh, or plain docker when tcc/tinycc isn't there (as run.sh:
# the board's tcc brings its own headers in ROOT). On the host instead
# (harness/runner.sh: the default once native-setup.sh has run): the cross
# tcc built for the host, from the same tinycc and the board's sysroot,
# and armrun.
set -euo pipefail
if [ "${1:-}" != inner ] && [ "${1:-}" != inner-native ]; then
	here=$(cd "$(dirname "$0")" && pwd)
	rsc=$(dirname "$here")
	repo=$(dirname "$rsc")
	mkdir -p "$rsc/target/rsc-backend"
	(cd "$rsc" && RSC_LINK_OBJ="$rsc/target/rsc-backend/link.o" \
		cargo test -q --lib codegen::tests::object_matches_gas_and_reads_back >/dev/null)
	. "$here/runner.sh"
	if [ "$RSC_RUNNER" = native ]; then
		export N=$repo
		exec bash "$0" inner-native
	fi
	export ROOT=${ROOT:-/work/rsc-spike/root}
	if [ -d "$repo/tcc/tinycc" ]; then
		exec "$repo/tcc/run-host.sh" bash /native/rsc/harness/codegen-link-test.sh inner
	fi
	exec docker run --rm -i -e ROOT -v "$repo:/native" -v "${WORK_VOLUME:-rp2350-native-work}:/work" \
		rp2350-native-tcc bash /native/rsc/harness/codegen-link-test.sh inner
fi

if [ "$1" = inner-native ]; then	# on the host (runner.sh): armrun, the cross tcc
	XB=$NATIVE_WORK/tcc-cross-board
	Q=$NATIVE_WORK/bin/armrun
	TCC="$XB/armv7m-tcc -B$XB/B"
	W=$(mktemp -d "${TMPDIR:-/tmp}/rsc-infra-codegen-link.XXXXXX")
else	# in the container: the board's tcc under qemu-arm
	R=${ROOT:?}
	Q="qemu-arm -L $R"
	TCC="$Q $R/usr/bin/tcc"
	N=/native
	W=$(mktemp -d /work/rsc-infra-codegen-link.XXXXXX)
fi
trap 'rm -rf "$W"' EXIT
rm -rf $W
mkdir -p $W
cd $W
cp "$N/rsc/target/rsc-backend/link.o" "$N/spikes/rsc-backend/c_helper.c" .
$TCC -c c_helper.c -o c_helper.o
$TCC -o prog link.o c_helper.o
echo "link: ok"
set +e
out=$($Q ./prog)
status=$?
set -e
echo "stdout: $out"
echo "exit status $status (want 42)"
arm-none-eabi-readelf -lW prog | grep -E "LOAD|Entry"
$TCC -g -o progg link.o c_helper.o
OBJDUMP=arm-none-eabi-objdump READELF=arm-none-eabi-readelf python3 "$N/atrans/check-atrans.py" progg
[ "$status" = 42 ] && [ "$out" = "hello from rsc's Thumb-2 backend" ]
echo "link test: PASS"
