#!/usr/bin/env bash
# run.sh [NAME...]: run the ports (tests/ports/NAME.rs) through rustc (the
# harness's 32-bit oracle, armv7-unknown-linux-musleabi under qemu-arm) and
# through rsc-host + the cross tcc + librsrt.a, and diff the two. It reuses
# harness/in-container.sh, so NAME.stdin and "//@ run-args:" work as in
# run-pass. No NAME: every port. Results: rsc/target/ports/last/.
# RSC_TREE=DIR builds and uses DIR's rsc-host instead (another checkout's
# rsc/, e.g. a preview merge of unmerged branches). RSRT=path (under the
# repository) links with another librsrt.a; default rsc/runtime/librsrt.a.
#
#   ok    NAME             same stdout and exit status
#   DIFF  NAME             both ran, the output or status differs
#   RSC   NAME             rsc rejected it (its errors follow)
#   LINK  NAME             rsc's object didn't link
#   RUSTC NAME             rustc rejected it (a bug in the port)
set -uo pipefail
P=${PORTS_DIR:-$(cd "$(dirname "$0")" && pwd)}
R=$(cd "$(dirname "$0")/../.." && pwd)
REPO=$(dirname "$R")
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")
T=armv7-unknown-linux-musleabi
OUT=$R/target/ports
RT=${RSC_TREE:-$R}
(cd "$RT" && cargo build --release --quiet --bin rsc-host) || exit 2
RSC=$RT/target/release/rsc-host
rm -rf "$OUT"/run-*
run=run-$(date +%s)-$$
W=$OUT/$run
mkdir -p "$W/oracle" "$W/cand" "$W/in" "$W/std"
"$RSC" -Z build-std -o "$W/std" > /dev/null || { echo "build-std failed" >&2; exit 2; }
export RSC_LIB=$W/std
names=("$@")
if [[ ${#names[@]} -eq 0 ]]; then for f in "$P"/*.rs; do names+=("$(basename "$f" .rs)"); done; fi
OF="--edition 2021 --target $T -C overflow-checks=on -C debuginfo=0 -A warnings"
LF="-C linker=rust-lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static"
export P W TC OF LF RSC
printf '%s\n' "${names[@]}" | xargs -P 8 -n 1 bash -c '
	n=$1; src=$P/$n.rs
	[[ -f $P/$n.stdin ]] && cp "$P/$n.stdin" "$W/in/$n.stdin"
	ra=$(sed -n "s,^//@ run-args: *,,p" "$src")
	[[ -n $ra ]] && printf "%s\n" "$ra" > "$W/in/$n.args"
	rustc +$TC $OF $LF -o "$W/oracle/$n" "$src" 2> "$W/oracle/$n.cerr" || true
	"$RSC" --emit=obj -o "$W/cand/$n.o" "$src" > /dev/null 2> "$W/cand/$n.cerr" || rm -f "$W/cand/$n.o"
' _
RSRT=${RSRT:-$R/runtime/librsrt.a}
RSRT=$(cd "$(dirname "$RSRT")" && pwd)/$(basename "$RSRT")
case $RSRT in "$REPO"/*) ;; *) echo "RSRT must be under $REPO" >&2; exit 2 ;; esac
docker run --rm -v "$REPO:/native" -v "${WORK_VOLUME:-rp2350-native-work}:/work" rp2350-native-tcc \
	bash /native/rsc/harness/in-container.sh /native/rsc/target/ports/$run "/native/${RSRT#"$REPO"/}" > /dev/null
ln -sfn "$run" "$OUT/last"
fail=0
for n in "${names[@]}"; do
	o=$W/oracle/$n c=$W/cand/$n
	if [[ ! -x $o ]]; then echo "RUSTC $n"; head -20 "$o.cerr"; fail=1; continue; fi
	if [[ ! -f $c.o ]]; then echo "RSC   $n"; head -30 "$c.cerr"; fail=1; continue; fi
	if [[ ! -f $c.status ]]; then echo "LINK  $n"; head -20 "$c.lerr"; fail=1; continue; fi
	if cmp -s "$o.stdout" "$c.stdout" && cmp -s "$o.status" "$c.status"; then
		echo "ok    $n ($(wc -l < "$o.stdout") lines, status $(cat "$o.status"))"
	else
		echo "DIFF  $n (status rustc $(cat "$o.status"), rsc $(cat "$c.status"))"
		diff "$o.stdout" "$c.stdout" | head -20
		head -5 "$c.stderr"
		fail=1
	fi
done
exit $fail
