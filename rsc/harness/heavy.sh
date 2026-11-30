#!/bin/bash
# heavy.sh CMD...: run CMD as one of at most HEAVY_SLOTS (default 2) heavy
# jobs on this Mac, started only while the 1-minute load average is under
# HEAVY_MAXLOAD (default 30). It waits otherwise, printing why every minute
# to stderr. "Heavy" means cargo test, cargo build --release, harness/run.sh,
# std-tests/run.sh, fuzz batches, bench and coverage runs: anything that
# keeps several cores busy for more than a few seconds.
#
#   heavy.sh --status    the slots in use (holder, label, started) and the load
#
# The slots are directories in ~/.cache/rsc-heavy (shared by every
# checkout); a slot whose holder died is freed by the next caller. Set
# HEAVY_LABEL to say who you are in --status (default: the cwd's name).
# Inside a slot, keep parallelism down: RUST_TEST_THREADS=3
# CARGO_BUILD_JOBS=3 JOBS=3.
D=$HOME/.cache/rsc-heavy
SLOTS=${HEAVY_SLOTS:-2}
MAX=${HEAVY_MAXLOAD:-30}
mkdir -p "$D"
load1() { sysctl -n vm.loadavg | awk '{print int($2)}'; }

if [ "${1:-}" = --status ]; then
	echo "load: $(sysctl -n vm.loadavg)"
	for s in "$D"/slot.*; do
		[ -d "$s" ] || continue
		echo "$(basename "$s"): pid $(cat "$s/pid" 2>/dev/null) $(cat "$s/label" 2>/dev/null) since $(cat "$s/since" 2>/dev/null)"
	done
	exit 0
fi
[ $# -gt 0 ] || { echo "usage: heavy.sh CMD... | --status" >&2; exit 2; }

label=${HEAVY_LABEL:-$(basename "$PWD")}
got= waited=0
while :; do
	for i in $(seq 1 "$SLOTS"); do
		s=$D/slot.$i
		pid=$(cat "$s/pid" 2>/dev/null)
		if [ -d "$s" ] && [ -n "$pid" ] && ! kill -0 "$pid" 2>/dev/null; then
			rm -rf "$s"	# its holder died
		fi
	done
	if [ "$(load1)" -lt "$MAX" ]; then
		for i in $(seq 1 "$SLOTS"); do
			s=$D/slot.$i
			if mkdir "$s" 2>/dev/null; then
				echo $$ > "$s/pid"; echo "$label: $*" | cut -c1-120 > "$s/label"; date '+%H:%M:%S' > "$s/since"
				got=$s; break
			fi
		done
	fi
	[ -n "$got" ] && break
	if [ $((waited % 60)) -eq 0 ]; then
		echo "heavy.sh: waiting (load $(load1), max $MAX; slots: $(ls -d "$D"/slot.* 2>/dev/null | wc -l | tr -d ' ')/$SLOTS in use) for: $*" >&2
	fi
	sleep 5; waited=$((waited + 5))
done
trap 'rm -rf "$got"' EXIT
trap 'exit 130' INT TERM
"$@"
