#!/usr/bin/env bash
# bench-compile.sh: what one compile costs on the board binary, from the
# host: std.rmeta's import against the rest.
#
#   rsc/harness/bench-compile.sh [FILE.rs...]
#       (default: tests/run-pass/hello_board.rs, std_iter_closures.rs,
#       and an empty main)
#
# 1. build.sh --board (the board's rsc) and rsc-host -Z build-std (its
#    std.rmeta: one build id).
# 2. In the rp2350-native-tcc image (or on the host under armrun, -trace
#    for -d exec: harness/runner.sh), per program: `rsc -Z time-passes
#    --emit=obj` under qemu-arm (the heap peak, and qemu's times, which
#    are not the board's), then the same compile under qemu-arm
#    -singlestep -d exec, whose PC trace bench-compile.py attributes to
#    phases and to std.rmeta's sections. Each program's first lines are
#    its peak heap (rsc's own allocator: what the board must have free,
#    beside rsc's text) and its instructions.
#
# Instructions retired are the measure: the Mac is shared and noisy, and
# qemu's clock says little about the board's. Results:
# rsc/target/bench-compile/report.txt.
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
REPO=$(dirname "$R")
NM=${NM:-$(command -v arm-none-eabi-nm || command -v llvm-nm || echo /opt/homebrew/opt/llvm/bin/llvm-nm)}
W=$R/target/bench-compile
rm -rf "$W"
mkdir -p "$W/lib" "$W/in"
text=$("$R/build.sh" --board 2>&1 | sed -n 's/^rsc: text segment \([0-9]*\) bytes.*/\1/p')
(cd "$R" && cargo build --release --quiet --bin rsc-host)
"$R/target/release/rsc-host" -Z build-std -o "$W/lib" > /dev/null
cp "$R/target/thumbv7m-none-eabi/release/rsc" "$W/rsc"
python3 "$H/bench-compile.py" map "$NM" "$W/rsc" > "$W/map"
[ $# -gt 0 ] || set -- "$R/tests/run-pass/hello_board.rs" "$R/tests/run-pass/std_iter_closures.rs" empty
for f in "$@"; do
	if [ "$f" = empty ]; then echo 'fn main() {}' > "$W/in/empty.rs"; else cp "$f" "$W/in/"; fi
done
. "$H/runner.sh"
if [[ $RSC_RUNNER == native ]]; then	# on the host: armrun for qemu-arm (runner.sh)
	N=$REPO
	Q=$NATIVE_WORK/bin/armrun
	TRACE="$Q -trace /dev/stderr"
	run() { bash -s; }
else
	N=/native
	Q=qemu-arm
	TRACE="qemu-arm -singlestep -d exec,nochain -D /dev/stderr"
	run() { "$REPO/tcc/run-host.sh" bash -s; }
fi
run > "$W/report.txt" <<IN
cd $N/rsc/target/bench-compile
echo "rsc text segment $text bytes; std.rmeta \$(wc -c < lib/std.rmeta | tr -d ' ') bytes"
for f in in/*.rs; do
	echo
	echo "== \${f#in/}"
	tp=\$(RSC_LIB=\$PWD/lib $Q ./rsc -Z time-passes --emit=obj -o /tmp/bc.o "\$f" 2>&1 >/dev/null)
	echo "peak heap \$(echo "\$tp" | sed -n 's/.*(heap peak \([0-9]*\) KiB).*/\1/p') KiB"
	echo "\$tp" | sed 's/^/  /'
	RSC_LIB=\$PWD/lib $TRACE ./rsc --emit=obj -o /tmp/bc.o "\$f" 2>&1 >/dev/null </dev/null |
		python3 $N/rsc/harness/bench-compile.py attr map
done
IN
cat "$W/report.txt"
