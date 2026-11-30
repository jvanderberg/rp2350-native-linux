#!/bin/bash
# bench-in-container.sh DIR [RSRT]: bench.sh's half in the rp2350-native-tcc
# image (qemu-arm and the cross tcc). DIR is the run's directory as the
# container sees it, with rsc/NAME.o, rustc/NAME and tcc/NAME.c in it.
# Links rsc/NAME (tcc and librsrt.a, as in-container.sh) and tcc/NAME,
# then for every executable E writes E.stdout and E.status (a plain run)
# and E.hist ("PC COUNT" lines in hex: -singlestep logs each instruction).
# With RSC_RUNNER=native (bench.sh: harness/runner.sh) it runs on the host
# instead: DIR and RSRT are host paths, the cross tcc and armrun are
# native-setup.sh's, and armrun -hist counts the instructions.
set -u
D=${1:?usage: bench-in-container.sh DIR [RSRT]}
ARMRUN=
if [ "${RSC_RUNNER:-docker}" = native ]; then
	XB=${XB:-$NATIVE_WORK/tcc-cross-board}
	ARMRUN=$NATIVE_WORK/bin/armrun
fi
XB=${XB:-/work/tcc-cross-board}
XTCC="$XB/armv7m-tcc -B$XB/B"
RSRT=${2:-/native/rsc/runtime/librsrt.a}
TIMEOUT=${TIMEOUT:-600}

# std's code (D/std/libstd.a, rsc-host -Z build-std) before librsrt.a
libstd=
[ -f "$D/std/libstd.a" ] && libstd=$D/std/libstd.a
for obj in "$D"/rsc/*.o; do
	[ -f "$obj" ] || continue
	$XTCC -g -o "${obj%.o}" "$obj" $libstd "$RSRT" 2> "${obj%.o}.lerr" || echo "bench: link failed: $obj"
done
for c in "$D"/tcc/*.c; do
	[ -f "$c" ] || continue
	b=${c%.c}
	$XTCC -c -o "$b.o" "$c" 2> "$b.cerr" && $XTCC -g -o "$b" "$b.o" 2>> "$b.cerr" || echo "bench: tcc failed: $c"
done

for e in "$D"/rsc/* "$D"/rustc/* "$D"/tcc/*; do
	case ${e##*/} in *.*) continue ;; esac
	[ -x "$e" ] || continue
	if [ -n "$ARMRUN" ]; then
		"$ARMRUN" -t "$TIMEOUT" "$e" > "$e.stdout" 2> /dev/null < /dev/null
		echo $? > "$e.status"
		"$ARMRUN" -t "$TIMEOUT" -hist "$e.hist" "$e" > /dev/null 2>&1 < /dev/null &
		continue
	fi
	timeout "$TIMEOUT" qemu-arm "$e" > "$e.stdout" 2> /dev/null < /dev/null
	echo $? > "$e.status"
	timeout "$TIMEOUT" qemu-arm -singlestep -d exec,nochain -D /dev/stderr "$e" 2>&1 > /dev/null < /dev/null |
		awk '/^Trace/ { split($4, f, "/"); c[f[2]]++ } END { for (k in c) print k, c[k] }' > "$e.hist" &
done
wait
echo "bench: ran $(ls "$D"/*/*.hist | wc -l) programs"
