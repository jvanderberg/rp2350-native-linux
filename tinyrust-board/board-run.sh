#!/bin/sh
# board-run.sh [--milestone M1] [NAME...]: tinyrust's run-pass corpus on the
# board, as /usr/libexec/atrans-tests/run-tests.sh runs its tests (the board
# sees the real stack and memory limits, which qemu hides).
#
# On the SD card (pack-board.sh makes the tree; copy it to the card):
#   /mnt/sd/extras/tinyrust/tinyrust                  the board binary
#   /mnt/sd/extras/tinyrust/tests/board-run.sh        this script
#   /mnt/sd/extras/tinyrust/tests/run-pass/NAME.rs    with NAME.stdout, NAME.outcome
# Each test is compiled with tinyrust (-Z time-passes: its pass times and peak
# memory go to the log), run, and compared with the oracle's results as
# tinyrust's harness/compare.py compares them: stdout with floats as values,
# the status class (0, 101, other) and the panic location. Prints
# PASS/FAIL/SKIP per test; the last line is a summary. TINYRUST=path to
# another tinyrust; TINYRUST_TMP=scratch (default /mnt/sd/.tinyrust-tmp,
# never /tmp, a small RAM disk).
D=$(cd "$(dirname "$0")" && pwd)
TINYRUST=${TINYRUST:-$D/../tinyrust}
TMPROOT=${TINYRUST_TMP:-/mnt/sd/.tinyrust-tmp}
T=$TMPROOT/board-run.$$
LOG=$T/log
milestone=
if [ "$1" = --milestone ]; then milestone=$2; shift 2; fi
mkdir -p "$T" || { echo "board-run: cannot make $T" >&2; exit 2; }
pass=0 fail=0 skip=0
ok() { pass=$((pass + 1)); echo "PASS $1"; }
bad() { fail=$((fail + 1)); echo "FAIL $1${2:+: $2}"; }

# outcome STATUS STDERR-FILE: the outcome line, as compare.py writes it
outcome() {
	case $1 in
	0) echo "class=0" ;;
	101)
		loc=$(sed -n 's/.*panicked at .*:\([0-9][0-9]*\):\([0-9][0-9]*\).*/\1:\2/p' "$2" | tail -1)
		echo "class=101 panic=${loc:-?}" ;;
	*) echo "class=other status=$1" ;;
	esac
}

# same_stdout WANT GOT: equal, with numbers that look like floats compared
# as values (to f32 precision, the coarser of the two)
same_stdout() {
	cmp -s "$1" "$2" && return 0
	awk -v gotf="$2" '
	function toks(s, P, N,   k) {
		k = 0
		while (match(s, /-?([0-9]+(\.[0-9]*)?([eE][-+]?[0-9]+)?|inf|NaN)/)) {
			P[k] = substr(s, 1, RSTART - 1); N[k] = substr(s, RSTART, RLENGTH)
			s = substr(s, RSTART + RLENGTH); k++
		}
		P[k] = s
		return k
	}
	function numeq(a, b,   x, y, d, m) {
		if (a == b) return 1
		if ((a b) !~ /[.eEin]/) return 0
		if (a ~ /NaN/ || b ~ /NaN/) return (a ~ /NaN/ && b ~ /NaN/)
		if (a ~ /inf/ || b ~ /inf/) return 0
		x = a + 0; y = b + 0
		if (x == y) return 1
		d = x - y; if (d < 0) d = -d
		m = x < 0 ? -x : x; if ((y < 0 ? -y : y) > m) m = (y < 0 ? -y : y)
		return d <= m * 1.2e-7
	}
	{
		if ((getline g < gotf) <= 0) { bad = 1; exit }
		if ($0 == g) next
		n = toks($0, WP, WN); m = toks(g, GP, GN)
		if (n != m) { bad = 1; exit }
		for (i = 0; i <= n; i++) if (WP[i] != GP[i]) { bad = 1; exit }
		for (i = 0; i < n; i++) if (!numeq(WN[i], GN[i])) { bad = 1; exit }
	}
	END { if (!bad && (getline g < gotf) > 0) bad = 1; exit bad }' "$1"
}

if [ $# -gt 0 ]; then names="$*"; else
	names=$(cd "$D/run-pass" && for f in *.rs; do echo "${f%.rs}"; done); fi
"$TINYRUST" --version > "$LOG" 2>&1 || { echo "board-run: cannot run $TINYRUST" >&2; exit 2; }
for n in $names; do
	src=$D/run-pass/$n.rs
	[ -f "$src" ] || { bad "$n" "no $src"; continue; }
	ms=$(sed -n 's,^//@ milestone: \(M[0-9]*\).*,\1,p' "$src" | head -1)
	[ -n "$milestone" ] && [ "$ms" != "$milestone" ] && continue
	mkdir -p "$T/bin"
	exe=$T/bin/$n
	ed=$(sed -n 's,^//@ edition: *\([0-9]*\).*,--edition \1,p' "$src" | head -1)
	# $ed is unquoted on purpose: empty, or the two words "--edition N"
	if ! "$TINYRUST" -Z time-passes $ed "$src" -o "$exe" > "$T/cout" 2> "$T/cerr"; then
		echo "== $n: tinyrust" >> "$LOG"; cat "$T/cerr" >> "$LOG"
		if grep -q "not implemented" "$T/cerr"; then skip=$((skip + 1)); echo "SKIP $n [$ms]"
		else bad "$n [$ms]" "tinyrust: $(tail -1 "$T/cerr")"; fi
		continue
	fi
	echo "== $n: tinyrust" >> "$LOG"; cat "$T/cerr" >> "$LOG"
	# as tinyrust's harness/in-container.sh runs a test: a fresh, empty cwd,
	# argv[0] NAME (found on PATH), stdin from NAME.stdin (else /dev/null),
	# "//@ run-args:" split at blanks
	in=/dev/null; [ -f "$D/run-pass/$n.stdin" ] && in=$D/run-pass/$n.stdin
	ra=$(sed -n 's,^//@ run-args: *,,p' "$src" | head -1)
	rm -rf "$T/cwd"; mkdir "$T/cwd"
	# $ra is unquoted on purpose: split into words, as read -ra splits it
	(cd "$T/cwd" && PATH=$T/bin:$PATH "$n" $ra) > "$T/out" 2> "$T/err" < "$in"
	st=$?
	rm -rf "$T/cwd"
	got=$(outcome $st "$T/err")
	want=$(sed 's/ status=[0-9]*//' "$D/run-pass/$n.outcome")
	rm -f "$exe"
	if [ "$(echo "$got" | sed 's/ status=[0-9]*//')" != "$want" ]; then
		bad "$n [$ms]" "outcome: want $want, got $got"
	elif ! same_stdout "$D/run-pass/$n.stdout" "$T/out"; then
		bad "$n [$ms]" "stdout differs"
		diff "$D/run-pass/$n.stdout" "$T/out" | head -5
	else
		ok "$n [$ms]"
	fi
done
echo "board-run: log in $LOG"
echo "board-run: $([ $fail = 0 ] && echo PASS || echo FAIL) ($pass passed, $fail failed, $skip skipped)"
[ $fail = 0 ]
