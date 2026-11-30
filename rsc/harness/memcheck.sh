#!/usr/bin/env bash
# memcheck.sh: the board compile's peak memory, for every run-pass program,
# against the user's budget (2560 KiB, getrusage ru_maxrss on the board).
#
#   rsc/harness/memcheck.sh [--bless] [--only NAME...]
#
# 1. builds the board rsc (build.sh --board's cargo line) and rsc-host,
#    and std with rsc-host -Z build-std (DIR/std.rmeta, as run.sh does)
# 2. compiles each tests/run-pass program with the board binary under
#    `armrun -atrans` (-Z time-passes --emit=obj): armrun emulates the board
#    kernel's ATRANS data block (linux/drivers/rp2350/rp2350-atrans.c:
#    placement, growth, shrink), and its getrusage reports what the board
#    does, the text plus the block's high-water. The figure is the largest
#    "peak memory" time-passes prints.
# 3. the ratchet, harness/memory-known.txt ("NAME KIB" lines, # comments):
#    - a program over the budget that isn't listed fails;
#    - a listed one fails if it grew by more than SLACK (16 KiB);
#    - a listed one now under the budget, or SLACK or more below its
#      figure, is reported: --bless rewrites the file from this run (the
#      programs over the budget, each at its figure).
# Programs rsc rejects (no peak line) are skipped and counted.
#
# The emulated block always grows to grow_target's first choice; the board
# falls back to just `need` when no run that big is free, so the figure is
# the board's upper bound for the same allocations (deterministic: no other
# programs, no fragmentation).
#
# BUDGET, SLACK (KiB), JOBS, TIMEOUT (seconds per compile, default 900) and
# ARMRUN can be set. ARMRUN defaults to rsc/target/armrun-atrans, built here
# from harness/armrun/armrun.c (with Unicorn) when that is newer, so the
# shared NATIVE_WORK armrun is left alone. Work and logs: rsc/target/memcheck
# (one .log per program, results in res.txt: "NAME KIB BLOCK STACK", sorted;
# STACK is armrun's deepest stack use, KiB, against the link's 128 KiB).
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
BUDGET=${BUDGET:-2560}
SLACK=${SLACK:-16}
TIMEOUT=${TIMEOUT:-900}
JOBS=${JOBS:-$( (sysctl -n hw.ncpu || nproc) 2>/dev/null || echo 4)}
KNOWN=$H/memory-known.txt
OUT=$R/target/memcheck
D=$R/tests/run-pass

bless=0
only=()
while [[ $# -gt 0 ]]; do
	case $1 in
	--bless) bless=1 ;;
	--only) shift; only=("$@"); break ;;
	*) echo "usage: memcheck.sh [--bless] [--only NAME...]" >&2; exit 2 ;;
	esac
	shift
done

if [[ -z ${ARMRUN:-} ]]; then
	ARMRUN=$R/target/armrun-atrans
	A=$H/armrun/armrun.c
	if [[ ! -x $ARMRUN || $A -nt $ARMRUN ]]; then
		mkdir -p "$R/target"
		cc -O2 -Wall -o "$ARMRUN.new" "$A" $(pkg-config --cflags --libs unicorn) && mv -f "$ARMRUN.new" "$ARMRUN" || exit 2
	fi
fi
if [[ ! -x $ARMRUN ]] || ! grep -q -- -atrans "$ARMRUN"; then
	echo "memcheck: $ARMRUN has no -atrans mode" >&2
	exit 2
fi

(cd "$R" && cargo build --release --quiet --locked --target thumbv7m-none-eabi --no-default-features --features board --bin rsc)
(cd "$R" && cargo build --release --quiet --bin rsc-host)
RSC=$R/target/thumbv7m-none-eabi/release/rsc
rm -rf "$OUT"
mkdir -p "$OUT/std"
"$R/target/release/rsc-host" -Z build-std -o "$OUT/std" > /dev/null
export RSC_LIB=$OUT/std ARMRUN RSC OUT D TIMEOUT

if [[ ${#only[@]} -gt 0 ]]; then printf '%s\n' "${only[@]}"; else
	for f in "$D"/*.rs; do basename "$f" .rs; done; fi |
	xargs -P "$JOBS" -n 1 bash -c '
		n=$1; src=$D/$n.rs
		ed=$(sed -n "s,^//@ edition: *\([0-9]*\).*,--edition \1,p" "$src")
		"$ARMRUN" -atrans -t "$TIMEOUT" "$RSC" -Z time-passes $ed --emit=obj -o /dev/null "$src" > "$OUT/$n.log" 2>&1 || true
		kib=$(sed -n "s/.*peak memory \([0-9]*\) KiB.*/\1/p" "$OUT/$n.log" | sort -n | tail -1)
		blk=$(sed -n "s/^armrun: atrans: .*block high-water \([0-9]*\) KiB.*/\1/p" "$OUT/$n.log")
		stk=$(sed -n "s/^armrun: atrans: .*; stack \([0-9]*\) KiB.*/\1/p" "$OUT/$n.log")
		echo "$n ${kib:--} ${blk:--} ${stk:--}"
	' _ | sort > "$OUT/res.txt"

# the ratchet: memory-known.txt's figures against this run's
status=0
awk -v B="$BUDGET" -v S="$SLACK" -v out="$OUT/res.txt" -v kf="$KNOWN" '
	BEGIN { while ((getline l < kf) > 0) { split(l, f, " "); if (f[1] != "" && f[1] !~ /^#/) k[f[1]] = f[2] } }
	{
		t++
		if ($4 != "-" && $4 + 0 > ms) { ms = $4 + 0; msn = $1 }
		if ($2 == "-") { sk++; next }
		if ($2 + 0 > mx) { mx = $2 + 0; mn = $1 }
		if ($2 > B) ov++
		if (!($1 in k)) {
			if ($2 > B) { printf "FAIL %s: %d KiB (block %s) over the %d KiB budget, not in memory-known.txt\n", $1, $2, $3, B; bad = 1 }
		} else if ($2 > k[$1] + S) {
			printf "FAIL %s: %d KiB (block %s), up from its known %d KiB\n", $1, $2, $3, k[$1]; bad = 1
		} else if ($2 <= B) {
			printf "note %s: %d KiB, now within the budget (known %d): --bless drops it\n", $1, $2, k[$1]
		} else if ($2 + S <= k[$1]) {
			printf "note %s: %d KiB, down from its known %d: --bless lowers it\n", $1, $2, k[$1]
		}
	}
	END {
		printf "memcheck: %d programs, %d not compiled, %d over %d KiB; the largest %s at %d KiB; deepest stack %s %d KiB (res: %s)\n", t, sk, ov, B, mn, mx, msn, ms, out
		exit bad
	}' "$OUT/res.txt" || status=1

if ((bless)); then
	{
		echo "# memcheck.sh's known programs over the board's peak-memory budget:"
		echo "# NAME KIB (ru_maxrss under armrun -atrans). Each may grow by SLACK at most;"
		echo "# memcheck.sh --bless rewrites this file."
		awk -v b="$BUDGET" '$2 != "-" && $2 > b { print $1, $2 }' "$OUT/res.txt"
	} > "$KNOWN"
	echo "memcheck: wrote $KNOWN"
	status=0
fi
exit $status
