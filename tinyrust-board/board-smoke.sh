#!/usr/bin/env bash
# board-smoke.sh [--run [HOST]]: a light smoke test of tinyrust's pieces on the
# board, a few seconds long (no alloc-stress: the board has about 3 MB free).
#
# On the host it packs target/board-smoke/:
#   tinyrust              the board binary (build.sh)
#   sample.rs             a file for tinyrust to report on
#   link.o, c_helper.c    tinyrust's codegen link test object and its C helper
#   runtime/              librsrt's sources and build.sh, rebuilt with cc
#   cases/                hello, dbg, casts and panics (runtime/tests/cases):
#                         NAME.c, and per run NAME.ID.stdout plus a line of
#                         NAME.list: ID|ARGS|STATUS|PANIC-LINE:COL
#   smoke.sh              the on-board part (POSIX sh: busybox)
# With --run it copies the package to /mnt/sd/tinyrust-smoke on HOST (default
# root@rp2350.local) over ssh, runs smoke.sh there and exits with its
# status. TINYRUST_SRC=the tinyrust tree (default: the tinyrust/ submodule
# beside this directory); another tree builds the board binary too (its
# build.sh --rp2350-linux, of this crate against it).
#
# The expected stdout of each run is the text between "--- stdout\n" and
# "\n--- end" in NAME.expected (runtime/tests/runcase.sh), byte for byte,
# so output without a final newline (panics: "before 1\npartial") is kept.
# The on-board script compares stdout exactly, the exit status, and for a
# panic the LINE:COL of "panicked at" (not the message's wording).
set -euo pipefail
P=$(cd "$(dirname "$0")" && pwd)
REPO=$(dirname "$P")
R=${TINYRUST_SRC:-$REPO/tinyrust}
run= host=root@rp2350.local
if [[ ${1:-} == --run ]]; then run=1; [[ -n ${2:-} ]] && host=$2; fi
CASES="hello dbg casts panics"

K=$P/target/board-smoke
rm -rf "$K"
mkdir -p "$K/runtime" "$K/cases"
if [[ -n ${TINYRUST_SRC:-} ]]; then
	RP2350_LINUX=$REPO "$R/build.sh" --rp2350-linux >/dev/null
	cp "$R/target/thumbv7m-none-eabi/release/tinyrust" "$K/tinyrust"
else
	"$P/build.sh" >/dev/null
	cp "$P/target/thumbv7m-none-eabi/release/tinyrust" "$K/tinyrust"
fi
cp "$R/tests/run-pass/hello_board.rs" "$K/sample.rs"
# the parser on the board: the largest source we have, and nesting at the
# depth limit (the board's 64 KiB stack is the real limit; qemu's is large)
cp "$R/src/syntax/parse.rs" "$K/big.rs"
python3 -c 'n=60; print("fn main() { let x = " + "(" * n + "1" + ")" * n + "; }")' > "$K/deep_parens.rs"
python3 -c 'n=30; print("fn main() " + "{ " * n + "1" + " }" * n)' > "$K/deep_blocks.rs"
python3 -c 'n=300; print("fn main() { let x = " + "(" * n + "1" + ")" * n + "; }")' > "$K/too_deep.rs"
(cd "$R" && TINYRUST_LINK_OBJ="$K/link.o" cargo test -q --lib codegen::tests::object_matches_gas_and_reads_back >/dev/null)
cat > "$K/c_helper.c" <<'EOF'
int rs_add(int a, int b);
int c_helper(int x) { return rs_add(x * 7, 0); }
EOF
# tinyrust's hand-built IR programs, lowered to objects (with their
# .stdout, .status and .loc), to link with the board's cc: the M33 faults on
# things qemu-arm's CPU allows (unaligned ldrd/ldm, for one)
mkdir -p "$K/lower"
(cd "$R" && TINYRUST_LOWER_OUT="$K/lower" cargo test -q --lib codegen::lower_tests::lower_programs >/dev/null 2>&1)
cp "$R"/runtime/*.c "$R"/runtime/*.h "$R/runtime/build.sh" "$K/runtime/"
for c in $CASES; do
	cp "$R/runtime/tests/cases/$c.c" "$K/cases/"
	python3 - "$R/runtime/tests/cases/$c.expected" "$K/cases" "$c" <<'PY'
import re, sys
src, out, name = sys.argv[1:4]
text = open(src, encoding="utf-8").read()
lines = []
for i, block in enumerate(re.split(r"^=== run: ", text, flags=re.M)[1:], 1):
    args, _, body = block.partition("\n")
    if args.startswith("| "):
        continue  # piped runs (head -n 1) aren't part of the smoke test
    def section(n):
        m = re.search(r"^--- %s\n(.*?)\n--- end$" % n, body, re.S | re.M)
        if not m:
            sys.exit("board-smoke: %s run %d: no %s section" % (src, i, n))
        return m.group(1)
    status = re.search(r"^--- status: (\d+)$", body, re.M).group(1)
    loc = re.findall(r"panicked at .*?:(\d+:\d+):", section("stderr"))
    with open("%s/%s.%d.stdout" % (out, name, i), "w", encoding="utf-8", newline="") as f:
        f.write(section("stdout"))
    lines.append("%d|%s|%s|%s" % (i, args.strip() or "-", status, loc[-1] if loc else "-"))
with open("%s/%s.list" % (out, name), "w") as f:
    f.write("\n".join(lines) + "\n")
PY
done

cat > "$K/smoke.sh" <<'EOF'
#!/bin/sh
# smoke.sh: light on-board checks of tinyrust's pieces (busybox sh), packed by
# tinyrust-board/board-smoke.sh. EMU= a command to run Arm programs with
# (qemu-arm, when this is tested off the board); empty on the board.
cd "$(dirname "$0")" || exit 2
E=${EMU:-}
fail=0
check() {	# check NAME WANT-STATUS WANT-SUBSTRING CMD...
	n=$1 st=$2 want=$3; shift 3
	out=$("$@" 2>&1); got=$?
	if [ "$got" = "$st" ] && case $out in *"$want"*) true ;; *) false ;; esac; then echo "PASS $n"
	else echo "FAIL $n: status $got: $out"; fail=1; fi
}
t0=$(date +%s)
echo "== the board binary"
check version 0 "tinyrust 0.6.0 (" $E ./tinyrust --version
check report 0 "sample.rs: " $E ./tinyrust sample.rs
# (no lib/ here: the std it looks for, in the target's directory)
check no-std 1 "lib/thumbv7em-atrans-linux-musleabi/std.rmeta" $E ./tinyrust -c sample.rs
check missing-file 1 "no such file or directory" $E ./tinyrust nope.rs
check usage 2 "unknown option" $E ./tinyrust --bogus
check spawn 0 "status 7" $E ./tinyrust -Z spawn -- /bin/sh -c 'test "$TINYRUST_SPAWN_TEST" = 1 && exit 7'
check spawn-signal 0 "status 137" $E ./tinyrust -Z spawn -- /bin/sh -c 'kill -9 $$'
check parse-big 0 "0 errors" $E ./tinyrust --parse-only big.rs
check parse-deep-parens 0 "0 errors" $E ./tinyrust --parse-only deep_parens.rs
check parse-deep-blocks 0 "0 errors" $E ./tinyrust --parse-only deep_blocks.rs
check parse-too-deep 1 "1 errors" $E ./tinyrust --parse-only too_deep.rs

echo "== the backend's object, linked by the board's cc"
if cc -c c_helper.c -o c_helper.o && cc -o prog link.o c_helper.o; then
	$E ./prog > /dev/null; st=$?
	[ $st = 42 ] && echo "PASS link-object (exit 42)" || { echo "FAIL link-object: exit $st"; fail=1; }
else
	echo "FAIL link-object: cc"; fail=1
fi

echo "== the runtime, rebuilt on the board with cc"
if sh runtime/build.sh board build-board > build.log 2>&1; then
	echo "PASS runtime build"
	for c in $(ls cases/*.list | sed 's,cases/,,; s,\.list$,,'); do
		if ! cc -o "$c" "cases/$c.c" -Ibuild-board build-board/librsrt.a 2> "$c.log"; then
			echo "FAIL runtime $c: cc"; cat "$c.log"; fail=1; continue
		fi
		n=0 bad=0
		while IFS='|' read -r id args st loc; do
			[ "$args" = - ] && args=
			# shellcheck disable=SC2086
			$E "./$c" $args > got 2> err < /dev/null
			s=$?
			why=
			cmp -s "cases/$c.$id.stdout" got || why="stdout differs"
			[ "$s" = "$st" ] || why="${why:+$why, }status $s, want $st"
			if [ "$loc" != - ]; then
				got_loc=$(sed -n 's/.*panicked at .*:\([0-9][0-9]*:[0-9][0-9]*\):.*/\1/p' err | tail -1)
				[ "$got_loc" = "$loc" ] || why="${why:+$why, }panic at ${got_loc:-?}, want $loc"
			fi
			n=$((n + 1))
			if [ -n "$why" ]; then
				bad=$((bad + 1)); echo "FAIL runtime $c run $id ($args): $why"
				[ "$bad" -le 1 ] && { echo "  want:"; od -c "cases/$c.$id.stdout" | head -5; echo "  got:"; od -c got | head -5; }
			fi
		done < "cases/$c.list"
		if [ $bad = 0 ]; then echo "PASS runtime $c ($n runs)"; else fail=1; fi
	done
else
	echo "FAIL runtime build"; cat build.log; fail=1
fi

echo "== lowered IR programs, linked by the board's cc with the board-built runtime"
for o in lower/*.o; do
	n=$(basename "$o" .o) d=${o%.o}
	if ! cc -o "lw_$n" "$o" build-board/librsrt.a 2> "lw_$n.log"; then
		echo "FAIL lower $n: cc"; cat "lw_$n.log"; fail=1; continue
	fi
	$E "./lw_$n" > got 2> err < /dev/null
	s=$?
	why=
	cmp -s "$d.stdout" got || why="stdout differs"
	[ "$s" = "$(cat "$d.status")" ] || why="${why:+$why, }status $s, want $(cat "$d.status")"
	loc=$(cat "$d.loc")
	if [ -n "$loc" ] && ! grep -q "panicked at $loc:" err; then why="${why:+$why, }no panic at $loc"; fi
	if [ -n "$why" ]; then echo "FAIL lower $n: $why"; head -5 err; fail=1; else echo "PASS lower $n"; fi
done
echo "time: $(( $(date +%s) - t0 )) s"
[ $fail = 0 ] && echo "smoke: PASS" || { echo "smoke: FAIL"; exit 1; }
EOF
chmod +x "$K/smoke.sh"
echo "board-smoke: packed $K"

if [[ -n $run ]]; then
	D=/mnt/sd/tinyrust-smoke
	ssh "$host" "rm -rf $D && mkdir -p $D"
	tar -C "$K" -cf - . | ssh "$host" "tar -xf - -C $D"
	exec ssh "$host" "sh $D/smoke.sh"
fi
