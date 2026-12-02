#!/usr/bin/env bash
# bench.sh: rsc's code against rustc -Oz and tcc (plan, M4), from the host.
#
#   rsc/harness/bench.sh [NAME...]      (default: every rsc/harness/bench/*.rs)
#
# Each benchmark is rsc/harness/bench/NAME.rs, a compute-heavy program
# from the run-pass corpus with its work scaled up and one line of output;
# NAME.c, when there is one, is a C port of it for tcc.
#   1. rsc: rsc-host --emit=obj (the LIR; RSC_FLAGS adds options, e.g.
#      -Z regalloc=off), linked in the container as run.sh links it
#   2. rustc (the pinned toolchain) for armv7-unknown-linux-musleabi in
#      Thumb mode with hardware divide (+thumb-mode,+hwdiv: the board's
#      Thumb-2, soft float), -C opt-level=z, overflow checks on, panic=abort
#      (rsc doesn't unwind), one codegen unit
#   3. tcc: the board's cross tcc, for NAME.c
# In the rp2350-native-tcc image (bench-in-container.sh) each program runs
# under qemu-arm once for its output and once with -singlestep -d exec,
# which logs every instruction executed: a histogram of the PCs. With the
# native runner (runner.sh) on the host instead: armrun, and armrun -hist. bench.py
# then reports, per program and compiler: the text of the program's own
# object file, and the instructions executed in its own functions (those
# defined in that object: not libc, std or librsrt) and in all. Outputs
# must agree with rustc's.
#
# Results: rsc/target/bench/run-ID/report.md (the table), and the objects
# and executables beside it for reading the disassembly.
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
REPO=$(dirname "$R")
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")
T=armv7-unknown-linux-musleabi
. "$H/runner.sh"
RSRT=${RSRT:-$(rsc_rsrt "$R")}
RSC_FLAGS=${RSC_FLAGS:-}

names=("$@")
if [[ ${#names[@]} -eq 0 ]]; then
	for f in "$H"/bench/*.rs; do names+=("$(basename "$f" .rs)"); done
fi

rustup target list --installed --toolchain "$TC" | grep -qx $T || rustup target add --toolchain "$TC" $T
(cd "$R" && cargo build --release --quiet --bin rsc-host)
RSC_HOST=$R/target/release/rsc-host

OUT=$R/target/bench
rm -rf "$OUT"/run-*
run=run-$(date +%s)-$$
W=$OUT/$run
mkdir -p "$W/rsc" "$W/rustc" "$W/tcc"
# std as the board has it (docs/rsc-m5-rmeta.md): DIR/std.rmeta for
# the compiles (RSC_LIB), DIR/libstd.a for the links; built with the
# run's flags, so -Z regalloc=off lowers std's code with v0 too
mkdir -p "$W/std"
"$RSC_HOST" $RSC_FLAGS -Z build-std -o "$W/std" > /dev/null || echo "bench.sh: rsc-host -Z build-std failed" >&2
export RSC_LIB=$W/std
RUSTC_FLAGS="--edition 2021 --target $T -C opt-level=z -C overflow-checks=on -C panic=abort -C codegen-units=1
	-C target-feature=+thumb-mode,+hwdiv -C debuginfo=0 -A warnings
	-C linker=rust-lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static"
for n in "${names[@]}"; do
	src=$H/bench/$n.rs
	"$RSC_HOST" $RSC_FLAGS --emit=obj -o "$W/rsc/$n.o" "$src" > /dev/null 2> "$W/rsc/$n.cerr" || { echo "bench: rsc: $n:"; cat "$W/rsc/$n.cerr"; }
	# shellcheck disable=SC2086
	rustc +"$TC" $RUSTC_FLAGS --emit=obj,link -o "$W/rustc/$n" "$src" 2> "$W/rustc/$n.cerr" || { echo "bench: rustc: $n:"; cat "$W/rustc/$n.cerr"; }
	[[ -f $H/bench/$n.c ]] && cp "$H/bench/$n.c" "$W/tcc/"
done

if [[ $RSC_RUNNER == native ]]; then
	bash "$H/bench-in-container.sh" "$W" "$RSRT"
	python3 "$H/bench.py" "$W" "${names[@]}"
	exit
fi
case $RSRT in "$REPO"/*) rsrt=/native/${RSRT#"$REPO"/} ;; *) echo "bench.sh: RSRT must be under $REPO" >&2; exit 2 ;; esac
cdir=/native/rsc/target/bench/$run
if [[ -d $REPO/tcc/tinycc ]]; then
	"$REPO/tcc/run-host.sh" bash /native/rsc/harness/bench-in-container.sh "$cdir" "$rsrt"
else
	# the cross tcc's headers are the tinycc tree's (/tcc-src/include):
	# TINYCC, or tcc/tinycc of a checkout that has it
	TINYCC=${TINYCC:-$REPO/tcc/tinycc}
	src=()
	if [[ -d $TINYCC/include ]]; then src=(-v "$TINYCC:/tcc-src:ro"); else
		echo "bench.sh: no tinycc tree (set TINYCC): the C ports won't compile" >&2; fi
	docker run --rm -v "$REPO:/native" -v "${WORK_VOLUME:-rp2350-native-work}:/work" "${src[@]}" rp2350-native-tcc \
		bash /native/rsc/harness/bench-in-container.sh "$cdir" "$rsrt"
fi
python3 "$H/bench.py" "$W" "${names[@]}"
