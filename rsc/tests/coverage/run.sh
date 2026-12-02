#!/usr/bin/env bash
# run.sh: the coverage audit's runner (docs/rsc-coverage.md).
#
#   rsc/tests/coverage/run.sh [--only AREA|AREA/NAME ...] [--no-save]
#
# Each probe is rsc/tests/coverage/AREA/NAME.rs with a "//@ rank:" line
# (other .rs files are helpers, such as a `mod foo;` file). For each one:
#   1. the oracle: host rustc, as rsc/harness/run.sh builds it
#      (armv7-unknown-linux-musleabi, static, edition 2021,
#      overflow checks on);
#   2. the candidate: rsc-host --emit=obj, with the M6 std as the board has
#      it (rsc-host -Z build-std -o DIR, then RSC_LIB=DIR);
#   3. the runner (rsc/harness/runner.sh; RSC_RUNNER=native|docker): by
#      default rsc/harness/native.sh, on the host, runs the oracle under
#      armrun (Unicorn), links each candidate object with the host-built
#      cross tcc, libstd.a and librsrt.a (RSRT, default runner.sh's
#      rsc_rsrt: runtime/librsrt.a, or runtime/build-native's when that
#      is stale) and runs it under armrun. RSC_RUNNER=docker uses
#      rsc/harness/in-container.sh and qemu-arm in the rp2350-native-tcc
#      image instead (not used since 2026-11-29: no Docker runs);
#   4. classify.py sorts each probe into works, wrong output, rsc rejects
#      (compiler), rsc rejects (std missing), unsupported by design, or
#      crash, comparing as rsc/harness/compare.py does (stdout with floats
#      as values, the status class, a panic's line and column).
# Inputs as in run-pass: NAME.stdin, and a "//@ run-args:" line.
#
# Results: rsc/tests/coverage/results.tsv (one line per probe) and
# results.md (the matrix by area), unless --no-save or --only; RESULTS=NAME
# writes NAME.tsv and NAME.md instead. The work directory is
# rsc/target/coverage/run-ID (ignored by git).
#
# RSC_TREE=DIR takes rsc-host, std and librsrt.a from another rsc/
# directory (a preview merge of worker branches, say); its runtime is
# found (or built natively) as runner.sh does. With RSC_RUNNER=docker, DIR
# must be under this repository. The probes and the oracle are this
# tree's.
#
# On the shared Mac, run each heavy step (an rsc-host build, a run) in a
# slot of ~/.cache/rsc-heavy/heavy.sh, one at a time:
#   HEAVY_LABEL=A ~/.cache/rsc-heavy/heavy.sh sh -c 'cd rsc && cargo build --release --bin rsc-host'
#   HEAVY_LABEL=A ~/.cache/rsc-heavy/heavy.sh rsc/tests/coverage/run.sh
# (run.sh's own cargo build is then a no-op).
#
# With RSC_RUNNER=docker: Docker is colima on the shared Mac, and this
# never restarts it or removes containers. If the runner can't run,
# every probe rsc accepts is "not run".
set -euo pipefail
C=$(cd "$(dirname "$0")" && pwd)
R=$(cd "$C/../.." && pwd)
REPO=$(dirname "$R")
OUT=$R/target/coverage
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")
T=armv7-unknown-linux-musleabi
# parallelism: 3 by default, the shared Mac's limit inside a heavy.sh slot
# (exported, so native.sh's runs and cargo's build follow it too)
JOBS=${JOBS:-3}
CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3}
export JOBS CARGO_BUILD_JOBS
RT=$(cd "${RSC_TREE:-$R}" && pwd)
. "$R/harness/runner.sh"
RSRT=${RSRT:-$(rsc_rsrt "$RT")}
RESULTS=${RESULTS:-results}
# a compile that runs longer than this is a hang (classified as a crash)
CTIMEOUT=${CTIMEOUT:-120}

only=()
save=1
while [[ $# -gt 0 ]]; do
	case $1 in
	--only) shift; while [[ $# -gt 0 && $1 != --* ]]; do only+=("$1"); shift; done; save=0 ;;
	--no-save) save=0; shift ;;
	*) echo "run.sh: unknown argument $1" >&2; exit 2 ;;
	esac
done

# the probes, as AREA/NAME
probes() {
	local f id
	for f in "$C"/*/*.rs; do
		grep -q '^//@ rank:' "$f" || continue
		id=${f#"$C"/}; id=${id%.rs}
		if [[ ${#only[@]} -gt 0 ]]; then
			local o hit=0
			for o in "${only[@]}"; do [[ $id == "$o" || ${id%%/*} == "$o" ]] && hit=1; done
			[[ $hit == 1 ]] || continue
		fi
		echo "$id"
	done
}

rustup target list --installed --toolchain "$TC" | grep -qx $T || rustup target add --toolchain "$TC" $T
(cd "$RT" && cargo build --release --quiet --bin rsc-host)
RSC_HOST=$RT/target/release/rsc-host
echo "run.sh: rsc from $RT ($(git -C "$RT" log -1 --format=%h))"

rm -rf "$OUT"/run-*
run=run-$(date +%s)-$$
W=$OUT/$run
mkdir -p "$W/oracle" "$W/cand" "$W/in" "$W/std"
"$RSC_HOST" -Z build-std -o "$W/std" > /dev/null || echo "run.sh: rsc-host -Z build-std failed" >&2
export RSC_LIB=$W/std TC T RSC_HOST W C CTIMEOUT
export ORACLE_FLAGS="--edition 2021 --target $T -C overflow-checks=on -C debuginfo=0 -A warnings"
export LINK_FLAGS="-C linker=rust-lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static"

probes > "$W/probes"
echo "run.sh: $(wc -l < "$W/probes" | tr -d ' ') probes"
# NAME in the work directory is AREA__NAME: the runners take flat names
xargs -P "$JOBS" -n 1 bash -c '
	id=$1; src=$C/$id.rs; n=${id/\//__}
	[[ -f $C/$id.stdin ]] && cp "$C/$id.stdin" "$W/in/$n.stdin"
	ra=$(sed -n "s,^//@ run-args: *,,p" "$src")
	[[ -n $ra ]] && printf "%s\n" "$ra" > "$W/in/$n.args"
	rustc +$TC $ORACLE_FLAGS $LINK_FLAGS -o "$W/oracle/$n" "$src" 2> "$W/oracle/$n.cerr"
	echo $? > "$W/oracle/$n.cstatus"
	# perl: macOS has no timeout(1); SIGALRM (status 142) marks a hang
	perl -e "alarm shift; exec @ARGV" "$CTIMEOUT" "$RSC_HOST" --emit=obj -o "$W/cand/$n.o" "$src" > /dev/null 2> "$W/cand/$n.cerr"
	s=$?; echo $s > "$W/cand/$n.cstatus"
	[[ $s == 0 ]] || rm -f "$W/cand/$n.o"
' _ < "$W/probes"

echo "run.sh: runner $RSC_RUNNER, runtime $RSRT"
if [[ $RSC_RUNNER == native ]]; then
	bash "$R/harness/native.sh" "$W" "$RSRT" || echo "run.sh: the native run failed" >&2
else
case $RSRT in "$REPO"/*) rsrt=/native/${RSRT#"$REPO"/} ;; *) echo "run.sh: RSRT must be under $REPO" >&2; exit 2 ;; esac
cdir=/native/rsc/target/coverage/$run
if [[ -d $REPO/tcc/tinycc ]]; then
	"$REPO/tcc/run-host.sh" bash /native/rsc/harness/in-container.sh "$cdir" "$rsrt" || echo "run.sh: the container run failed" >&2
else
	docker run --rm -v "$REPO:/native" -v "${WORK_VOLUME:-rp2350-native-work}:/work" rp2350-native-tcc \
		bash /native/rsc/harness/in-container.sh "$cdir" "$rsrt" || echo "run.sh: the container run failed" >&2
fi
fi

sv=()
[[ $save == 1 ]] && sv=(--save "$RESULTS")
python3 "$C/classify.py" "$W" "$C" ${sv[@]+"${sv[@]}"}
