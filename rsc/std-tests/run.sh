#!/usr/bin/env bash
# run.sh: std-lite's tests under host rustc, before rsc can compile them.
#
#   rsc/std-tests/run.sh [--bless] [--keep] [NAME...]
#
# The programs are rsc's M5 std corpus, rsc/tests/run-pass/std_*.rs, plus
# the oracle-only ones here. Each NAME.rs is an ordinary Rust program (no inner attributes, no
# `?` or iterators: what M5's rsc will have; `vec!` and `format!` are
# std-lite's, std/host/lib.rs's, as rsc lowers them). It is built
# twice with the pinned rustc (rust-toolchain.toml), edition 2021,
# overflow checks on, panic=unwind:
#   1. the oracle: as it is, against real std;
#   2. the candidate: against std-lite (rsc/std/host/lib.rs, the crate
#      `stdlite`), through a wrapper that glob-imports stdlite::prelude
#      (which shadows std's prelude: Vec, String, Box, Option, Result,
#      drop) and stdlite's `vec!` and `format!`, and include!s the program. The wrapper also checks at exit
#      that no std-lite heap block is still live (the shim's table also
#      catches double frees and size mismatches as panics).
# A program marked `//@ std-lite: 32-bit-only` (its output depends on
# usize's width: the harness blesses it on 32 bits) is skipped here.
# A program marked `//@ std-lite: oracle-only` (one that, under rustc,
# would reach core's methods, not std-lite's) is built and run only as
# the oracle. host/ext_check.rs then checks the std-lite code it uses.
# Both run, and stdout, the exit status, and a panic's LINE:COL and
# message must match. --bless writes NAME.stdout and NAME.outcome (the
# oracle's, in rsc/tests/run-pass's format) so the files can join the
# rsc corpus at M5 step 4. The work directory, rsc/target/std-tests, is
# removed at the end unless --keep.
set -euo pipefail
D=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$D")
REPO=$(dirname "$R")
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")
W=$R/target/std-tests
# run_in EXE OUT ERR: $W/EXE with $inp on stdin and the args in ra, in a
# fresh directory under $W; its status
run_in() {
	local c s
	c=$(mktemp -d "$W/cwd.XXXXXX")
	(cd "$c" && "$W/$1" ${ra[@]+"${ra[@]}"} >"$W/$2" 2>"$W/$3" <"$inp")
	s=$?
	rm -rf "$c"
	return $s
}
bless=0 keep=0 all=0 names=()
for a in "$@"; do
	case $a in
	--bless) bless=1 ;;
	--keep) keep=1 ;;
	*) names+=("${a%.rs}") ;;
	esac
done
if [[ ${#names[@]} -eq 0 ]]; then
	for f in "$R"/tests/run-pass/std_*.rs "$D"/*.rs; do names+=("$(basename "$f" .rs)"); done
	all=1
fi
rm -rf "$W"
mkdir -p "$W"
[[ $keep -eq 1 ]] || trap 'rm -rf "$W"' EXIT
RUSTC=(rustc "+$TC" --edition 2021 -C overflow-checks=on -C panic=unwind)

"${RUSTC[@]}" --crate-type rlib --crate-name stdlite -D warnings "$R/std/host/lib.rs" --out-dir "$W"

# outcome ERRFILE STATUS: rsc/tests/run-pass's NAME.outcome line
outcome() {
	if [[ $2 -eq 0 ]]; then
		echo "class=0"
	elif [[ $2 -eq 101 ]] && grep -q "panicked at " "$1"; then
		echo "class=101 panic=$(sed -n 's/.*panicked at .*:\([0-9]*:[0-9]*\):$/\1/p' "$1" | head -1)"
	else
		echo "class=other status=$2"
	fi
}
# message ERRFILE: the panic message (the lines between the header and the note)
message() {
	sed -n '/panicked at /,/^note: run with/p' "$1" | sed '1d;$d'
}

pass=0 fail=0
for n in "${names[@]}"; do
	dir=$D
	[[ -f $dir/$n.rs ]] || dir=$R/tests/run-pass
	src=$dir/$n.rs
	# output that depends on the target's usize width (blessed on 32 bits)
	if grep -q '^//@ std-lite: 32-bit-only' "$src"; then
		echo "skip $n (32-bit output)"
		continue
	fi
	cat >"$W/${n}_wrap.rs" <<WRAP
extern crate stdlite;
#[allow(unused_imports)]
use stdlite::prelude::*;
#[allow(unused_imports)]
use stdlite::{format, vec};
include!("$src");

extern "C" {
    fn atexit(f: extern "C" fn()) -> i32;
    fn _exit(code: i32) -> !;
}
extern "C" fn stdlite_leak_check() {
    let n = stdlite::intrinsics::live_blocks();
    if n != 0 {
        eprintln!("std-lite: {} heap blocks leaked", n);
        unsafe { _exit(99) }
    }
}
extern "C" fn stdlite_init() {
    unsafe { atexit(stdlite_leak_check) };
}
#[used]
#[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(not(target_os = "macos"), link_section = ".init_array")]
static STDLITE_INIT: extern "C" fn() = stdlite_init;
WRAP
	why=
	only=0
	# inputs, as the harness's (docs/rsc-m6-plan.md 3.5.6): NAME.stdin
	# and "//@ run-args:"; each run in a fresh directory
	inp=/dev/null
	[[ -f $dir/$n.stdin ]] && inp=$dir/$n.stdin
	ra=()
	read -ra ra <<<"$(sed -n 's,^//@ run-args: *,,p' "$src")" || true
	grep -q '^//@ std-lite: oracle-only' "$src" && only=1
	if ! "${RUSTC[@]}" -A warnings -o "$W/$n.oracle" "$src" 2>"$W/$n.oracle.cc"; then
		why="the oracle doesn't build"; cat "$W/$n.oracle.cc" >&2
	elif [[ $only -eq 1 ]]; then
		set +e
		run_in "$n.oracle" "$n.o.out" "$n.o.err"; os=$?
		set -e
		oo=$(outcome "$W/$n.o.err" $os)
		if [[ $bless -eq 1 ]]; then
			cp "$W/$n.o.out" "$dir/$n.stdout"
			echo "$oo" >"$dir/$n.outcome"
		elif [[ ! -f $dir/$n.outcome ]] || ! cmp -s "$W/$n.o.out" "$dir/$n.stdout" || [[ "$(cat "$dir/$n.outcome")" != "$oo" ]]; then
			why="the oracle doesn't match $n.stdout/$n.outcome (--bless?)"
		fi
		[[ -n $why ]] || n="$n (oracle only)"
	elif ! "${RUSTC[@]}" -A warnings -L "$W" --extern "stdlite=$W/libstdlite.rlib" -o "$W/$n.cand" "$W/${n}_wrap.rs" 2>"$W/$n.cand.cc"; then
		why="the candidate doesn't build"; cat "$W/$n.cand.cc" >&2
	else
		set +e
		run_in "$n.oracle" "$n.o.out" "$n.o.err"; os=$?
		run_in "$n.cand" "$n.c.out" "$n.c.err"; cs=$?
		set -e
		oo=$(outcome "$W/$n.o.err" $os)
		co=$(outcome "$W/$n.c.err" $cs)
		if ! cmp -s "$W/$n.o.out" "$W/$n.c.out"; then
			why="stdout differs"; diff "$W/$n.o.out" "$W/$n.c.out" | head -20 >&2
		elif [[ $oo != "$co" ]]; then
			why="outcome: oracle '$oo', std-lite '$co'"; cat "$W/$n.c.err" >&2
		elif [[ "$(message "$W/$n.o.err")" != "$(message "$W/$n.c.err")" ]]; then
			why="panic message differs"; diff <(message "$W/$n.o.err") <(message "$W/$n.c.err") >&2
		fi
		if [[ $bless -eq 1 ]]; then
			cp "$W/$n.o.out" "$dir/$n.stdout"
			echo "$oo" >"$dir/$n.outcome"
		elif [[ -z $why && -f $dir/$n.outcome ]]; then
			if ! cmp -s "$W/$n.o.out" "$dir/$n.stdout" || [[ "$(cat "$dir/$n.outcome")" != "$oo" ]]; then
				why="the oracle no longer matches $n.stdout/$n.outcome (--bless?)"
			fi
		fi
	fi
	if [[ -z $why ]]; then
		pass=$((pass + 1)); echo "ok   $n"
	else
		fail=$((fail + 1)); echo "FAIL $n: $why"
	fi
done
# host-only: std-lite's methods against core's, by path (host/*.rs:
# ext_check the extension traits, iter_check the iterators, hash_check
# Hash, Hasher and the collections)
if [[ $all -eq 1 ]]; then
	for f in "$D"/host/*.rs; do
		h=$(basename "$f" .rs)
		if "${RUSTC[@]}" -L "$W" --extern "stdlite=$W/libstdlite.rlib" -o "$W/$h" "$f" && "$W/$h"; then
			pass=$((pass + 1)); echo "ok   host/$h"
		else
			fail=$((fail + 1)); echo "FAIL host/$h"
		fi
	done
fi
echo "$pass passed, $fail failed"
[[ $fail -eq 0 ]]
