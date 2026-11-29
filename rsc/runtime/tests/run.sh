#!/usr/bin/env bash
# run.sh [CASE...]: build librsrt.a both ways (build.sh), link each
# cases/CASE.c against each with the board's tcc, run it under qemu-arm
# and compare what it does with cases/CASE.expected (from host rustc,
# gen-expected.sh). Then check-atrans and the sizes. In rp2350-native-tcc:
#   ROOT=/work/rsc-spike/root tcc/run-host.sh bash /native/rsc/runtime/tests/run.sh
set -u
R=${ROOT:?ROOT=the board tcc root}
T=$(cd "$(dirname "$0")" && pwd)
RT=$(dirname "$T")
W=/work/rsc-runtime-test
B=/work/rsc-runtime-build
TCC="qemu-arm -L $R $R/usr/bin/tcc"
G=/work/atrans-br/host/bin/arm-atrans-linux-musleabi
rm -rf "$W"; mkdir -p "$W"
sh "$RT/build.sh" || exit 1
[ $# -gt 0 ] || set -- $(cd "$T/cases" && ls *.c | sed 's/\.c$//')
fail=0
for lib in gcc tcc; do
	mkdir -p "$W/$lib"
	for c in "$@"; do
		exe=$W/$lib/$c
		if ! $TCC -I"$RT" -o "$exe" "$T/cases/$c.c" "$B/$lib/librsrt.a" 2> "$exe.log"; then
			echo "FAIL $lib/$c: link"; cat "$exe.log"; fail=1; continue
		fi
		runs=$T/cases/$c.runs
		[ -s "$runs" ] || { runs=$W/one; echo - > "$runs"; }
		in=$T/cases/$c.stdin; [ -f "$in" ] || in=/dev/null
		RS_STDIN=$in bash "$T/runcase.sh" "$runs" qemu-arm -L "$R" "$exe" > "$exe.out" 2> /dev/null
		if cmp -s "$exe.out" "$T/cases/$c.expected"; then
			echo "ok   $lib/$c ($(grep -c '^=== run' "$exe.out") runs)"
		else
			echo "FAIL $lib/$c"; diff "$T/cases/$c.expected" "$exe.out" | head -20; fail=1
		fi
	done
done

export OBJDUMP=arm-none-eabi-objdump READELF=arm-none-eabi-readelf
echo "== check-atrans: hello and floats linked by tcc -g and by atrans-gcc"
for c in hello floats; do
	$TCC -g -I"$RT" -o "$W/$c-g" "$T/cases/$c.c" "$B/gcc/librsrt.a" &&
		python3 /native/atrans/check-atrans.py "$W/$c-g" | tail -1
	$G-gcc -Os -I"$RT" -o "$W/$c-gcc" "$T/cases/$c.c" "$B/gcc/librsrt.a" &&
		python3 /native/atrans/check-atrans.py "$W/$c-gcc" | tail -1
done

echo "== sizes (bytes)"
size=arm-none-eabi-size
for lib in gcc tcc; do
	echo "librsrt.a ($lib), text per object:"
	$size "$B/$lib/librsrt.a" | awk 'NR > 1 { t += $1; d += $2; b += $3; printf "  %-12s %6d\n", $6, $1 }
		END { printf "  %-12s %6d  (data %d, bss %d)\n", "total", t, d, b }'
done
printf '#include <unistd.h>\nint main(void){ write(1, "Hello, world!\\n", 14); return 0; }\n' > "$W/c-hello.c"
$TCC -o "$W/c-hello" "$W/c-hello.c"
for p in "$W/c-hello" "$W/gcc/hello" "$W/tcc/hello" "$W/gcc/floats" "$W/gcc/fmt_matrix"; do
	$size -A "$p" | awk -v n="${p#$W/}" '$1 == ".text" { t = $2 } $1 == ".rodata" { r = $2 }
		END { printf "  %-16s .text %6d  .rodata %6d\n", n, t, r }'
done
echo "== bench (qemu-arm)"
$TCC -I"$RT" -o "$W/bench" "$T/bench.c" "$B/gcc/librsrt.a" && qemu-arm -L "$R" "$W/bench"
exit $fail
