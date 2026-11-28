#!/bin/bash
# lower-link-test.sh: workstream F's end-to-end test of the IR lowering,
# before semantic analysis can build IR. The programs are hand-built IR
# (src/codegen/lower_tests.rs): cargo test writes each one's object and
# expected results, and here each object is linked with the board's tcc
# under qemu-arm against librsrt.a, run, and checked: stdout byte for byte,
# the exit status, and a panic's FILE:LINE:COL on stderr. Each program is
# built three times: with the register allocator (NAME), without it
# (NAME-ra0, -Z regalloc=off) and through the LIR (NAME-lir, -Z
# regalloc=lir); all must give the same results, and the text sizes are
# printed side by side.
#
#   rsc/harness/lower-link-test.sh
#
# ROOT is the board's tcc root in the work volume (default
# /work/rsc-spike/root). RSRT is the runtime archive, a path under the
# repository (default rsc/runtime/librsrt.a: runtime/build.sh gcc makes it).
# Scratch: /work/rsc-lower-link.
set -euo pipefail
if [ "${1:-}" != inner ]; then
	here=$(cd "$(dirname "$0")" && pwd)
	rsc=$(dirname "$here")
	repo=$(dirname "$rsc")
	out=$rsc/target/rsc-lower
	rm -rf "$out"
	mkdir -p "$out"
	(cd "$rsc" && RSC_LOWER_OUT="$out" cargo test -q --lib codegen::lower_tests::lower_programs 2>&1 | grep -v '^$' | grep -v 'running\|test result\|^\.' || true)
	export ROOT=${ROOT:-/work/rsc-spike/root}
	RSRT=${RSRT:-$rsc/runtime/librsrt.a}
	case $RSRT in "$repo"/*) export RSRT=/native/${RSRT#"$repo"/} ;; *) echo "RSRT must be under $repo" >&2; exit 2 ;; esac
	exec docker run --rm -i -e ROOT -e RSRT -v "$repo:/native" -v "${WORK_VOLUME:-rp2350-native-work}:/work" \
		rp2350-native-tcc bash /native/rsc/harness/lower-link-test.sh inner
fi

R=${ROOT:?}
Q="qemu-arm -L $R"
TCC="$Q $R/usr/bin/tcc"
W=/work/rsc-lower-link
rm -rf $W
mkdir -p $W
cd $W
fail=0
for o in /native/rsc/target/rsc-lower/*.o; do
	n=$(basename "$o" .o)
	d=${o%.o}
	if ! $TCC -o "$n" "$o" "$RSRT" 2> "$n.lerr"; then
		echo "FAIL $n: link"; cat "$n.lerr"; fail=1; continue
	fi
	set +e
	timeout 10 $Q ./"$n" > "$n.out" 2> "$n.err"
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
echo "text bytes: regalloc off -> on -> lir"
for o in /native/rsc/target/rsc-lower/*-ra0.o; do
	n=$(basename "$o" -ra0.o)
	a=$(arm-none-eabi-size -A "$o" | awk '$1 == ".text" { print $2 }')
	b=$(arm-none-eabi-size -A "${o%-ra0.o}.o" | awk '$1 == ".text" { print $2 }')
	c=$(arm-none-eabi-size -A "${o%-ra0.o}-lir.o" | awk '$1 == ".text" { print $2 }')
	echo "  $n: $a -> $b ($(( (b - a) * 100 / a ))%) -> $c ($(( (c - a) * 100 / a ))%)"
done
$TCC -g -o hello-g /native/rsc/target/rsc-lower/hello.o "$RSRT"
OBJDUMP=arm-none-eabi-objdump READELF=arm-none-eabi-readelf python3 /native/atrans/check-atrans.py hello-g
[ $fail = 0 ] && echo "lower link test: PASS"
exit $fail
