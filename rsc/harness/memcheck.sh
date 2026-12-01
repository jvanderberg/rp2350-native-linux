#!/usr/bin/env bash
# memcheck.sh: the board compile's peak memory, for every run-pass program,
# against the user's budget (2560 KiB, getrusage ru_maxrss on the board).
#
#   rsc/harness/memcheck.sh [--only NAME...]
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
# 3. the rule (the user, 11-30: "This should compile small programs.
#    Let's not chase the ability to compile large programs in 2.5MB."):
#    - a small program, MAXLINES (200) source lines or fewer (`wc -l` of
#      the .rs), fails over BUDGET (2560 KiB), and fails if it faults or
#      times out;
#    - a larger one is information only: its figure is printed when it is
#      over BUDGET (or faults), never a failure, and nothing is kept.
#    - EXCEPT (below): small programs over BUDGET today, reported and not
#      failed until the board runs grow-eighth (kernel-growth/
#      grow-eighth.patch: ATRANS_MODE=-atrans8 fits all three) or a cut
#      brings them under; one that comes under is noted, to drop it.
#      Nothing else joins the list (the coordinator, 11-30).
#    The figure is path-dependent: the block grows in 1.5x steps from
#    wherever its shrinks left it, so a change that lowers the heap can
#    raise it by a step (std_iter_step_by_fold at C5: heap down, 2168 ->
#    2612 KiB). NEED, the block's least size, and HEAP, rsc's own heap
#    peak (the allocator's most bytes mapped), are reported beside it.
# Programs rsc rejects (no peak line) are skipped and counted.
#
# The emulated block always grows to grow_target's first choice; the board
# falls back to just `need` when no run that big is free, so the figure is
# the board's upper bound for the same allocations (deterministic: no other
# programs, no fragmentation).
#
# ATRANS_MODE=-atrans8 measures the kernel's growth as
# ~/.cache/rsc-share/kernel-growth/grow-eighth.patch would have it.
# BUDGET (KiB), MAXLINES, JOBS, TIMEOUT (seconds per compile, default 900) and
# ARMRUN can be set. ARMRUN defaults to rsc/target/armrun-atrans, built here
# from harness/armrun/armrun.c (with Unicorn) when that is newer, so the
# shared NATIVE_WORK armrun is left alone. Work and logs: rsc/target/memcheck
# (one .log per program, results in res.txt: "NAME KIB BLOCK STACK NEED HEAP
# LINES", sorted; STACK is armrun's deepest stack use, KiB, against
# link-arm.x's 64 KiB; LINES the source's).
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
BUDGET=${BUDGET:-2560}
# -atrans8: the block grows as kernel-growth/grow-eighth.patch has it (what if)
MODE=${ATRANS_MODE:--atrans}
MAXLINES=${MAXLINES:-200}
EXCEPT="chain_long std_btree std_iter_adapters"
TIMEOUT=${TIMEOUT:-900}
JOBS=${JOBS:-$( (sysctl -n hw.ncpu || nproc) 2>/dev/null || echo 4)}
OUT=$R/target/memcheck
D=$R/tests/run-pass

only=()
while [[ $# -gt 0 ]]; do
	case $1 in
	--only) shift; only=("$@"); break ;;
	*) echo "usage: memcheck.sh [--only NAME...]" >&2; exit 2 ;;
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
		lines=$(wc -l < "$src" | tr -d " ")
		echo "$n ${kib:--} ${blk:--} ${stk:--} ${need:--} ${heap:--} $lines"
	' _ | sort > "$OUT/res.txt"

# small programs against the budget; larger ones reported
status=0
awk -v B="$BUDGET" -v L="$MAXLINES" -v out="$OUT/res.txt" -v ex="$EXCEPT" '
	BEGIN { n = split(ex, e, " "); for (i = 1; i <= n; i++) x[e[i]] = 1 }
	{
		t++; small = $7 + 0 <= L
		if ($4 != "-" && $4 + 0 > ms) { ms = $4 + 0; msn = $1 }
		if ($2 ~ /^crash/) {
			if (small) { printf "FAIL %s: armrun exit %s (a fault, or 124: the timeout; %s.log)\n", $1, substr($2, 6), $1; bad = 1 }
			else printf "info %s (%d lines): armrun exit %s (%s.log)\n", $1, $7, substr($2, 6), $1
			cr++; next
		}
		if ($2 == "-") { sk++; next }
		if ($2 + 0 > mx) { mx = $2 + 0; mn = $1 }
		if ($2 <= B) {
			if ($1 in x) printf "note %s: %d KiB, within the budget: drop it from EXCEPT\n", $1, $2
			next
		}
		ov++
		if (small) os++
		if (small && ($1 in x)) { printf "excp %s (%d lines): %d KiB (block %s, heap %s): small, over: exception until grow-eighth or a cut\n", $1, $7, $2, $3, $6; xc++ }
		else if (small) { printf "FAIL %s (%d lines): %d KiB (block %s, heap %s) over the %d KiB budget\n", $1, $7, $2, $3, $6, B; bad = 1 }
		else printf "info %s (%d lines): %d KiB (block %s, heap %s)\n", $1, $7, $2, $3, $6
	}
	END {
		printf "memcheck: %d programs, %d not compiled, %d crashed, %d over %d KiB (%d of %d lines or fewer, %d of them excepted); the largest %s at %d KiB; deepest stack %s %d KiB (res: %s)\n", t, sk, cr, ov, B, os, L, xc, mn, mx, msn, ms, out
		exit bad
	}' "$OUT/res.txt" || status=1
exit $status
