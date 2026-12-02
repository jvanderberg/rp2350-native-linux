#!/usr/bin/env bash
# run.sh: the differential harness (plan section 8), from the host.
#
#   rsc/harness/run.sh [run-pass|borrowck|all] [--bless] [--milestone M1] [--regalloc=off] [--only NAME...]
#
# --regalloc=off compiles the candidates with -Z regalloc=off (every local
# in a frame slot: lowering v0, the reference), so both code generation
# paths stay covered; the default is the LIR (virtual registers). RSC_FLAGS
# adds other rsc options.
#
# run-pass (rsc/tests/run-pass/):
#   1. the oracle: host rustc (the pinned toolchain, rust-toolchain.toml) for
#      armv7-unknown-linux-musleabi, a 32-bit Arm target so that usize and
#      overflow match the board's; static, linked by rust-lld with musl's
#      self-contained crt and libc; edition 2021 (a "//@ edition: 2024"
#      line changes it, for both compilers), -C overflow-checks=on,
#      panic=unwind (a panic in main exits 101, as rsc's runtime does)
#   2. the candidate: rsc-host --emit=obj makes NAME.o (until it can, the
#      test is skipped: rsc says "not implemented"). CANDIDATE=CMD runs CMD
#      instead; harness/stub/candidate.sh tests this path before rsc can.
#   3. in the rp2350-native-tcc image (tcc/run-host.sh, or plain docker when
#      tcc/tinycc isn't there: linking needs nothing from it), or on the
#      on the host (native.sh: armrun for qemu-arm, the cross tcc built for
#      the host), the default once native-setup.sh has built them
#      (runner.sh; RSC_RUNNER=docker|native chooses):
#      in-container.sh runs the oracle under qemu-arm, links each NAME.o with
#      the cross tcc and librsrt.a (RSRT, a path under the repository;
#      default rsc/runtime/librsrt.a, or with the native runner, when that
#      is stale, runtime/build-native's: runner.sh) and runs it under qemu-arm
#   4. compare.py: stdout (floats as values), the status class and the panic
#      location, against NAME.stdout and NAME.outcome, which --bless writes
#      from the oracle
# borrowck (rsc/tests/borrowck/): rustc --emit=metadata and rsc-host
#   --emit=metadata on the host, accept/reject and error codes against
#   each test's "//@ expect:" line.
#
# The work directory is rsc/target/harness (ignored by git: run-pass in
# run-ID/ there, borrowck in borrowck/); the container's
# scratch is /work/rsc-infra-run in the rp2350-native-work volume.
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
REPO=$(dirname "$R")
OUT=$R/target/harness
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")
T=armv7-unknown-linux-musleabi
JOBS=${JOBS:-$( (sysctl -n hw.ncpu || nproc) 2>/dev/null || echo 4)}
. "$H/runner.sh"
RSRT=${RSRT:-$(rsc_rsrt "$R")}

mode=all
args=()
if [[ $# -gt 0 && $1 != -* ]]; then mode=$1; shift; fi
args=()
RSC_FLAGS=${RSC_FLAGS:-}
for a in "$@"; do
	case $a in
	--regalloc=*) RSC_FLAGS="$RSC_FLAGS -Z regalloc=${a#--regalloc=}" ;;
	*) args+=("$a") ;;
	esac
done
only=()
for ((i = 0; i < ${#args[@]}; i++)); do
	if [[ ${args[i]} == --only ]]; then only=("${args[@]:i+1}"); break; fi
done
selected() {	# selected DIR: the test names, all or --only's
	if [[ ${#only[@]} -gt 0 ]]; then printf '%s\n' "${only[@]}"; else
		for f in "$1"/*.rs; do basename "$f" .rs; done; fi
}

rustup target list --installed --toolchain "$TC" | grep -qx $T || rustup target add --toolchain "$TC" $T
(cd "$R" && cargo build --release --quiet --bin rsc-host)
RSC_HOST=$R/target/release/rsc-host
# CANDIDATE: another command that takes rsc's arguments (harness/stub/candidate.sh)
[[ -n ${CANDIDATE:-} ]] && RSC_HOST=$(cd "$(dirname "$CANDIDATE")" && pwd)/$(basename "$CANDIDATE")
export TC T RSC_HOST OUT RSC_FLAGS
ORACLE_FLAGS="--edition 2021 --target $T -C overflow-checks=on -C debuginfo=0 -A warnings"
LINK_FLAGS="-C linker=rust-lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static"
export ORACLE_FLAGS LINK_FLAGS

status=0
if [[ $mode == run-pass || $mode == all ]]; then
	D=$R/tests/run-pass
	# a new directory for each run, OUT/run-ID: Docker Desktop's bind mount
	# can hide from the container a file that the host removed and made
	# again under the same name (every other run)
	rm -rf "$OUT"/run-* "$OUT"/res.* "$OUT/oracle" "$OUT/cand"
	run=run-$(date +%s)-$$
	mkdir -p "$OUT/$run/oracle" "$OUT/$run/cand" "$OUT/$run/in"
	# std as the board has it (docs/rsc-m5-rmeta.md): DIR/std.rmeta for
	# the compiles (RSC_LIB), DIR/libstd.a for the links; built with the
	# run's flags, so -Z regalloc=off lowers std's code with v0 too
	mkdir -p "$OUT/$run/std"
	"$RSC_HOST" $RSC_FLAGS -Z build-std -o "$OUT/$run/std" > /dev/null || echo "run.sh: rsc-host -Z build-std failed" >&2
	export RSC_LIB=$OUT/$run/std
	selected "$D" | OUT=$OUT/$run D=$D xargs -P "$JOBS" -n 1 bash -c '
		n=$1; src=$D/$n.rs
		ed=$(sed -n "s,^//@ edition: *\([0-9]*\).*,--edition \1,p" "$src")
		of=$ORACLE_FLAGS; [[ -n $ed ]] && of=${of/--edition 2021/$ed}
		# inputs (docs/rsc-m6-plan.md 3.5.6): NAME.stdin and "//@ run-args:"
		[[ -f $D/$n.stdin ]] && cp "$D/$n.stdin" "$OUT/in/$n.stdin"
		ra=$(sed -n "s,^//@ run-args: *,,p" "$src")
		[[ -n $ra ]] && printf "%s\n" "$ra" > "$OUT/in/$n.args"
		rustc +$TC $of $LINK_FLAGS -o "$OUT/oracle/$n" "$src" 2> "$OUT/oracle/$n.cerr" || true
		"$RSC_HOST" $RSC_FLAGS $ed --emit=obj -o "$OUT/cand/$n.o" "$src" > /dev/null 2> "$OUT/cand/$n.cerr" || rm -f "$OUT/cand/$n.o"
	' _
	rsrt=
	if [[ $RSC_RUNNER != native ]]; then
		case $RSRT in "$REPO"/*) rsrt=/native/${RSRT#"$REPO"/} ;; *) echo "run.sh: RSRT must be under $REPO" >&2; exit 2 ;; esac
	fi
	if [[ $RSC_RUNNER == native ]]; then
		bash "$H/native.sh" "$OUT/$run" "$RSRT"
	elif [[ -d $REPO/tcc/tinycc ]]; then
		"$REPO/tcc/run-host.sh" bash /native/rsc/harness/in-container.sh /native/rsc/target/harness/$run "$rsrt"
	else
		docker run --rm -v "$REPO:/native" -v "${WORK_VOLUME:-rp2350-native-work}:/work" rp2350-native-tcc \
			bash /native/rsc/harness/in-container.sh /native/rsc/target/harness/$run "$rsrt"
	fi
	python3 "$H/compare.py" run-pass "$OUT/$run" "$D" "${args[@]}" || status=1
fi
if [[ $mode == borrowck || $mode == all ]]; then
	D=$R/tests/borrowck
	rm -rf "$OUT/borrowck"
	mkdir -p "$OUT/borrowck"
	# std as the board has it (docs/rsc-m5-rmeta.md): DIR/std.rmeta for
	# the compiles (RSC_LIB), DIR/libstd.a for the links; built with the
	# run's flags, so -Z regalloc=off lowers std's code with v0 too
	mkdir -p "$OUT/borrowck/std"
	"$RSC_HOST" $RSC_FLAGS -Z build-std -o "$OUT/borrowck/std" > /dev/null || echo "run.sh: rsc-host -Z build-std failed" >&2
	export RSC_LIB=$OUT/borrowck/std
	selected "$D" | D=$D xargs -P "$JOBS" -n 1 bash -c '
		n=$1; src=$D/$n.rs; b=$OUT/borrowck/$n
		rustc +$TC $ORACLE_FLAGS --emit=metadata -o "$b.rmeta" "$src" 2> "$b.oracle.stderr"; echo $? > "$b.oracle.status"
		"$RSC_HOST" --emit=metadata -o "$b.cand.rmeta" "$src" > /dev/null 2> "$b.cand.stderr"; echo $? > "$b.cand.status"
	' _
	python3 "$H/compare.py" borrowck "$OUT" "$D" "${args[@]}" || status=1
fi
exit $status
