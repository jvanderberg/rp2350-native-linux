#!/usr/bin/env bash
# gate.sh: the gates, timed, with one exit status.
#
#   harness/gate.sh full            every step (the merge queue's gate)
#   harness/gate.sh fast AREA...    a worker's check before queueing:
#                                   cargo test, then each AREA's suite
#
# AREA is one of
#   run-pass   harness/run.sh run-pass (the LIR)
#   v0         harness/run.sh run-pass --regalloc=off
#   borrowck   harness/run.sh borrowck
#   std        std-tests/run.sh
#   llt        harness/lower-link-test.sh
#   thumb      the board library (thumbv7m, --features board)
#   memcheck   harness/memcheck.sh: each run-pass program's board compile
#              peak (armrun -atrans8: the grow-eighth kernel); one of
#              200 lines or fewer fails over 2560 KiB, larger ones are
#              only reported
#   armrun     harness/armrun/test.sh: armrun's own tests (threads, G240),
#              rustc-built programs against their stdout and status
#
# full is: cargo test (default features), cargo test --no-default-features,
# thumb, run-pass, v0, borrowck, std, llt, bench (reported, never fails)
# armrun (armrun's own tests), pack (the board binary: its text against the 768 KiB budget) and
# memcheck (the board compile's peak memory, small programs gated).
#
# Each step runs inside ~/.cache/rsc-heavy/heavy.sh when it is there (3
# slots, load under 30), with RUST_TEST_THREADS, CARGO_BUILD_JOBS and JOBS
# at 3 unless set. A line per step: name, ok/FAIL, seconds, a summary.
# The full logs are in target/gate/NAME.log. RSC_RUNNER defaults to native.
# GATE_FAILFAST=1 stops at the first failing step (the merge queue sets it).
set -uo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
export RSC_RUNNER=${RSC_RUNNER:-native}
export RUST_TEST_THREADS=${RUST_TEST_THREADS:-3} CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3} JOBS=${JOBS:-3}
LOG=$R/target/gate
mkdir -p "$LOG"
cd "$R" || exit 2

heavy() {
	if [ -x "$HOME/.cache/rsc-heavy/heavy.sh" ]; then "$HOME/.cache/rsc-heavy/heavy.sh" "$@"; else "$@"; fi
}

# summary NAME: one line from NAME's log
summary() {
	local f=$LOG/$1.log
	case $1 in
	cargo-test*) grep "test result" "$f" | awk '{p+=$4; q+=$6} END {printf "%d passed, %d failed", p, q}'
		grep -E "^test .* FAILED$" "$f" | head -5 | sed 's/^/\n    /' | tr -d '\n' ;;
	thumb) grep -cE "^(warning|error)" "$f" | awk '{printf "%d warnings/errors", $1}' ;;
	run-pass|v0) grep -E "^M[0-9]" "$f" | sed -E 's/: ([0-9]+) tests.*candidate ([0-9]+) passed, ([0-9]+) failed.*/ \2\/\1 (\3 failed)/' | tr '\n' ' '
		grep -E "^FAIL" "$f" | head -5 | sed 's/^/\n    /' | tr -d '\n' ;;
	borrowck) grep -E "^borrowck:" "$f" | sed 's/^borrowck: //'
		grep -E "^(FAIL|FALSE|FIXED)" "$f" | head -5 | sed 's/^/\n    /' | tr -d '\n' ;;
	std) tail -1 "$f"; grep -E "^FAIL" "$f" | head -5 | sed 's/^/\n    /' | tr -d '\n' ;;
	llt) tail -1 "$f" ;;
	armrun) tail -1 "$f" ;;
	bench) grep -E "^\| [a-z]" "$f" | awk -F'|' '{printf "%s %s/%s  ", $2, $3, $7}' | tr -s ' ' ;;
	pack) grep "text segment" "$f" ;;
	memcheck) grep -E "^memcheck:" "$f" | sed 's/^memcheck: //; s/ (res: .*//'
		grep -E "^FAIL" "$f" | head -5 | sed 's/^/\n    /' | tr -d '\n' ;;
	esac
}

fail=0
total0=$(date +%s)
step() {	# step NAME CMD...
	local name=$1 t0 st
	shift
	t0=$(date +%s)
	heavy "$@" > "$LOG/$name.log" 2>&1
	st=$?
	# bench never fails the gate; pack fails on its own status
	[ "$name" = bench ] && st=0
	printf '%-14s %-4s %5ss  %s\n' "$name" "$([ $st = 0 ] && echo ok || echo FAIL)" $(( $(date +%s) - t0 )) "$(summary "$name")"
	[ $st = 0 ] || fail=1
	if [ $fail = 1 ] && [ -n "${GATE_FAILFAST:-}" ]; then
		printf 'total %ss: FAIL (GATE_FAILFAST: stopped at %s)\n' $(( $(date +%s) - total0 )) "$name"
		exit 1
	fi
}

area() {
	case $1 in
	run-pass) step run-pass harness/run.sh run-pass ;;
	v0) step v0 harness/run.sh run-pass --regalloc=off ;;
	borrowck) step borrowck harness/run.sh borrowck ;;
	std) step std std-tests/run.sh ;;
	llt) step llt harness/lower-link-test.sh ;;
	memcheck) step memcheck harness/memcheck.sh ;;
	armrun) if [ -x harness/armrun/test.sh ]; then step armrun harness/armrun/test.sh; fi ;;
	thumb) step thumb cargo build --lib --target thumbv7m-none-eabi --no-default-features --features board ;;
	*) echo "gate.sh: unknown area $1" >&2; exit 2 ;;
	esac
}

mode=${1:-}
shift || true
echo "gate $mode at $(git rev-parse --short=8 HEAD) $(git log -1 --format=%s | cut -c1-70)"
case $mode in
full)
	step cargo-test cargo test
	step cargo-test-nd cargo test --no-default-features
	for a in thumb run-pass v0 borrowck std llt armrun; do area $a; done
	step bench harness/bench.sh
	step pack harness/pack-board.sh
	area memcheck
	;;
fast)
	step cargo-test cargo test
	for a in "$@"; do area "$a"; done
	;;
*) echo "usage: gate.sh full | fast AREA..." >&2; exit 2 ;;
esac
printf 'total %ss: %s\n' $(( $(date +%s) - total0 )) "$([ $fail = 0 ] && echo PASS || echo FAIL)"
exit $fail
