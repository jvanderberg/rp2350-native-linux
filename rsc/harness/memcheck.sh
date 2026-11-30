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
#    does, the text plus the block's high-water. The figure is armrun's
#    (its getrusage high-water: time-passes' "peak memory", and the same
#    for a compile that dies of the block's 4 MiB before it prints one).
# 3. the ratchet, harness/memory-known.txt ("NAME PEAK HEAP" lines, #
#    comments). PEAK is the figure above; HEAP is rsc's own heap peak
#    (time-passes' "heap peak", the allocator's most bytes mapped). PEAK
#    is path-dependent: the block grows in 1.5x steps from wherever its
#    shrinks left it, so a change that lowers the heap can raise PEAK by a
#    step (std_iter_step_by_fold at C5: heap down, 2168 -> 2612 KiB), and
#    the block's least size (NEED, reported) moves by ~100 KiB with the
#    mmaps' placement. HEAP moves with what rsc allocates.
#    - a program whose PEAK is over the budget and isn't listed fails (the
#      user's ceiling; one that crosses it by a step is listed by --bless in
#      the commit that crosses it, saying so);
#    - a listed one fails if its HEAP grew by more than SLACK (16 KiB);
#    - a listed one now under the budget, or SLACK or more below its HEAP,
#      is reported: --bless rewrites the file from this run (the programs
#      over the budget, each at its figures).
# Programs rsc rejects (no peak line) are skipped and counted; one that
# faults (a stack overflow, as on the board) or times out fails.
#
# The emulated block always grows to grow_target's first choice; the board
# falls back to just `need` when no run that big is free, so the figure is
# the board's upper bound for the same allocations (deterministic: no other
# programs, no fragmentation).
#
# ATRANS_MODE=-atrans8 measures the kernel's growth as
# ~/.cache/rsc-share/kernel-growth/grow-eighth.patch would have it.
# BUDGET, SLACK (KiB), JOBS, TIMEOUT (seconds per compile, default 900) and
# ARMRUN can be set. ARMRUN defaults to rsc/target/armrun-atrans, built here
# from harness/armrun/armrun.c (with Unicorn) when that is newer, so the
# shared NATIVE_WORK armrun is left alone. Work and logs: rsc/target/memcheck
# (one .log per program, results in res.txt: "NAME KIB BLOCK STACK NEED HEAP", sorted;
# STACK is armrun's deepest stack use, KiB, against link-arm.x's 64 KiB).
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
BUDGET=${BUDGET:-2560}
# -atrans8: the block grows as kernel-growth/grow-eighth.patch has it (what if)
MODE=${ATRANS_MODE:--atrans}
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
export RSC_LIB=$OUT/std ARMRUN RSC OUT D TIMEOUT MODE

if [[ ${#only[@]} -gt 0 ]]; then printf '%s\n' "${only[@]}"; else
	for f in "$D"/*.rs; do basename "$f" .rs; done; fi |
	xargs -P "$JOBS" -n 1 bash -c '
		n=$1; src=$D/$n.rs
		ed=$(sed -n "s,^//@ edition: *\([0-9]*\).*,--edition \1,p" "$src")
		st=0
		"$ARMRUN" "$MODE" -t "$TIMEOUT" "$RSC" -Z time-passes $ed --emit=obj -o /dev/null "$src" > "$OUT/$n.log" 2>&1 || st=$?
		# the armrun figure (ru_maxrss): the last time-passes line is short
		# of it when the compile dies of the 4 MiB block (many_blocks)
		kib=$(sed -n "s/^armrun: atrans: .*: peak \([0-9]*\) KiB.*/\1/p" "$OUT/$n.log")
		[ -n "$kib" ] || kib=$(sed -n "s/.*peak memory \([0-9]*\) KiB.*/\1/p" "$OUT/$n.log" | sort -n | tail -1)
		# a fault (the stack, as the board has it: armrun -atrans maps the
		# 64 KiB below the data) or the timeout: no figure, a failure
		[ $st -ge 124 ] && kib=crash$st
		blk=$(sed -n "s/^armrun: atrans: .*block high-water \([0-9]*\) KiB.*/\1/p" "$OUT/$n.log")
		stk=$(sed -n "s/^armrun: atrans: .*; stack \([0-9]*\) KiB.*/\1/p" "$OUT/$n.log")
		need=$(sed -n "s/^armrun: atrans: .*; need \([0-9]*\) KiB.*/\1/p" "$OUT/$n.log")
		heap=$(sed -n "s/.*(heap peak \([0-9]*\) KiB).*/\1/p" "$OUT/$n.log" | sort -n | tail -1)
		echo "$n ${kib:--} ${blk:--} ${stk:--} ${need:--} ${heap:--}"
	' _ | sort > "$OUT/res.txt"

# the ratchet: memory-known.txt's figures against this run's
status=0
awk -v B="$BUDGET" -v S="$SLACK" -v out="$OUT/res.txt" -v kf="$KNOWN" '
	BEGIN { while ((getline l < kf) > 0) { split(l, f, " "); if (f[1] != "" && f[1] !~ /^#/) { k[f[1]] = f[2]; kn[f[1]] = f[3] } } }
	{
		t++
		if ($4 != "-" && $4 + 0 > ms) { ms = $4 + 0; msn = $1 }
		if ($2 ~ /^crash/) { printf "FAIL %s: armrun exit %s (a fault, or 124: the timeout; %s.log)\n", $1, substr($2, 6), $1; bad = 1; cr++; next }
		if ($2 == "-") { sk++; next }
		if ($2 + 0 > mx) { mx = $2 + 0; mn = $1 }
		if ($2 > B) ov++
		if (!($1 in k)) {
			if ($2 > B) { printf "FAIL %s: %d KiB (block %s) over the %d KiB budget, not in memory-known.txt\n", $1, $2, $3, B; bad = 1 }
		} else if ($2 <= B) {
			printf "note %s: %d KiB, now within the budget (known %d): --bless drops it\n", $1, $2, k[$1]
		} else if ($6 > kn[$1] + S) {
			printf "FAIL %s: heap peak %d KiB (peak %d, block %s), up from its known %d KiB\n", $1, $6, $2, $3, kn[$1]; bad = 1
		} else if ($6 + S <= kn[$1]) {
			printf "note %s: heap peak %d KiB (peak %d), down from its known %d: --bless lowers it\n", $1, $6, $2, kn[$1]
		}
	}
	END {
		printf "memcheck: %d programs, %d not compiled, %d crashed, %d over %d KiB; the largest %s at %d KiB; deepest stack %s %d KiB (res: %s)\n", t, sk, cr, ov, B, mn, mx, msn, ms, out
		exit bad
	}' "$OUT/res.txt" || status=1

if ((bless)); then
	{
		echo "# memcheck.sh's known programs over the board's peak-memory budget:"
		echo "# NAME PEAK HEAP, KiB under armrun -atrans: PEAK is ru_maxrss (the text plus"
		echo "# the block's high-water), HEAP rsc's heap peak. HEAP may grow by SLACK (16)"
		echo "# at most (PEAK is path-dependent: memcheck.sh's header)."
		echo "# memcheck.sh --bless rewrites this file."
		awk -v b="$BUDGET" '$2 != "-" && $2 !~ /^crash/ && $2 > b { print $1, $2, $6 }' "$OUT/res.txt"
	} > "$KNOWN"
	echo "memcheck: wrote $KNOWN"
	status=0
	grep -q " crash" "$OUT/res.txt" && status=1	# (a crash isn't blessed away)
fi
exit $status
