#!/bin/bash
# lower-link-test.sh: workstream F's end-to-end test of the IR lowering,
# before semantic analysis can build IR. The programs are hand-built IR
# (src/codegen/lower_tests.rs): cargo test writes each one's object and
# expected results, and here each object is linked with the board's tcc
# under qemu-arm against librsrt.a, run, and checked: stdout byte for byte,
# the exit status, and a panic's FILE:LINE:COL on stderr. Each program is
# built twice: through the LIR (NAME, the default) and through lowering
# v0 (NAME-ra0, -Z regalloc=off); both must give the same results, and
# the text sizes are printed side by side.
#
#   rsc/harness/lower-link-test.sh
#
# ROOT is the board's tcc root in the work volume (default
# /work/rsc-spike/root). RSRT is the runtime archive, a path under the
# repository (default rsc/runtime/librsrt.a: runtime/build.sh gcc makes it).
# Scratch: /work/rsc-lower-link. On the host instead (harness/runner.sh:
# the default once native-setup.sh has run): the cross tcc built for the
# host, from the same tinycc and the board's sysroot, and armrun.
set -euo pipefail
if [ "${1:-}" != inner ] && [ "${1:-}" != inner-native ]; then
	here=$(cd "$(dirname "$0")" && pwd)
	rsc=$(dirname "$here")
	repo=$(dirname "$rsc")
	out=$rsc/target/rsc-lower
	rm -rf "$out"
	mkdir -p "$out"
	(cd "$rsc" && RSC_LOWER_OUT="$out" cargo test -q --lib codegen::lower_tests 2>&1 | grep -v '^$' | grep -v 'running\|test result\|^\.' || true)
	. "$here/runner.sh"
	RSRT=${RSRT:-$(rsc_rsrt "$rsc")}
	if [ "$RSC_RUNNER" = native ]; then
		export RSRT N=$repo
		exec bash "$0" inner-native
	fi
	export ROOT=${ROOT:-/work/rsc-spike/root}
	case $RSRT in "$repo"/*) export RSRT=/native/${RSRT#"$repo"/} ;; *) echo "RSRT must be under $repo" >&2; exit 2 ;; esac
	exec docker run --rm -i -e ROOT -e RSRT -v "$repo:/native" -v "${WORK_VOLUME:-rp2350-native-work}:/work" \
		rp2350-native-tcc bash /native/rsc/harness/lower-link-test.sh inner
fi

if [ "$1" = inner-native ]; then	# on the host (runner.sh): armrun, the cross tcc
	XB=$NATIVE_WORK/tcc-cross-board
	Q=$NATIVE_WORK/bin/armrun
	RUN="$Q -t 10"
	TCC="$XB/armv7m-tcc -B$XB/B"
	W=$(mktemp -d "${TMPDIR:-/tmp}/rsc-lower-link.XXXXXX")
else	# in the container: the board's tcc under qemu-arm
	R=${ROOT:?}
	Q="qemu-arm -L $R"
	RUN="timeout 10 $Q"
	TCC="$Q $R/usr/bin/tcc"
	N=/native
	W=$(mktemp -d /work/rsc-lower-link.XXXXXX)
fi
trap 'rm -rf "$W"' EXIT
rm -rf $W
mkdir -p $W
cd $W
fail=0
for o in $N/rsc/target/rsc-lower/*.o; do
	n=$(basename "$o" .o)
	d=${o%.o}
	if ! $TCC -o "$n" "$o" "$RSRT" 2> "$n.lerr"; then
		echo "FAIL $n: link"; cat "$n.lerr"; fail=1; continue
	fi
	set +e
	$RUN ./"$n" > "$n.out" 2> "$n.err"
	st=$?
	set -e
	want=$(cat "$d.status")
	ok=1
	cmp -s "$n.out" "$d.stdout" || { echo "FAIL $n: stdout"; diff "$d.stdout" "$n.out" | head -20; ok=0; }
	[ "$st" = "$want" ] || { echo "FAIL $n: status $st, want $want"; cat "$n.err"; ok=0; }
	loc=$(cat "$d.loc")
	if [ -n "$loc" ] && ! grep -q "panicked at $loc:" "$n.err"; then
		echo "FAIL $n: no 'panicked at $loc:' on stderr:"; cat "$n.err"; ok=0
	fi
	if [ $ok = 1 ]; then
		echo "PASS $n ($(arm-none-eabi-size -A "$o" | awk '$1 == ".text" { print $2 }') bytes of text)"
	else
		fail=1
	fi
done
echo "text bytes: v0 -> lir"
for o in $N/rsc/target/rsc-lower/*-ra0.o; do
	n=$(basename "$o" -ra0.o)
	a=$(arm-none-eabi-size -A "$o" | awk '$1 == ".text" { print $2 }')
	b=$(arm-none-eabi-size -A "${o%-ra0.o}.o" | awk '$1 == ".text" { print $2 }')
	echo "  $n: $a -> $b ($(( (b - a) * 100 / a ))%)"
done
$TCC -g -o hello-g $N/rsc/target/rsc-lower/hello.o "$RSRT"
OBJDUMP=arm-none-eabi-objdump READELF=arm-none-eabi-readelf python3 $N/atrans/check-atrans.py hello-g
[ $fail = 0 ] && echo "lower link test: PASS"
exit $fail
