#!/usr/bin/env bash
# test.sh [NAME...]: armrun's own tests. Each tests/NAME.rs is built by the
# oracle's rustc (rust-toolchain.toml's, armv7-unknown-linux-musleabi,
# static, as run.sh builds the oracle) and run under this tree's armrun
# (built from armrun.c as native.sh builds it); its stdout and exit status
# must be tests/NAME.stdout and tests/NAME.status. --bless writes them
# from a run (check them against the host first). The threads tests are
# G240's: rsc can't compile std::thread yet, so they aren't run-pass tests.
# A test with a NAME.tty file runs on a pty, by tests/onpty.py (the file's
# words are its arguments): the terminal tests.
set -u
H=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$H/../../.." && pwd)
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")
T=armv7-unknown-linux-musleabi
NW=${NATIVE_WORK:-$HOME/.cache/rp2350-native-work}
bless=0
[ "${1:-}" = --bless ] && { bless=1; shift; }
A=${ARMRUN:-$NW/bin/armrun-$(shasum "$H/armrun.c" | cut -c1-12)}
if [ ! -x "$A" ]; then
	mkdir -p "$NW/bin"
	cc -O2 -Wall -o "$A.$$" "$H/armrun.c" $(pkg-config --cflags --libs unicorn) && mv -f "$A.$$" "$A" || { echo "test.sh: cannot build armrun" >&2; exit 2; }
fi
W=$(mktemp -d "${TMPDIR:-/tmp}/armrun-test.XXXXXX")
trap 'rm -rf "$W"' EXIT
names=("$@")
[ ${#names[@]} -eq 0 ] && for f in "$H"/tests/*.rs; do names+=("$(basename "$f" .rs)"); done
pass=0 fail=0
for n in "${names[@]}"; do
	if ! rustc +"$TC" --edition 2021 --target $T -C debuginfo=0 -A warnings -C linker=rust-lld -C linker-flavor=ld.lld \
		-C link-self-contained=yes -C target-feature=+crt-static -o "$W/$n" "$H/tests/$n.rs" 2> "$W/$n.cerr"; then
		echo "FAIL $n: rustc: $(head -1 "$W/$n.cerr")"; fail=$((fail + 1)); continue
	fi
	if [ -f "$H/tests/$n.tty" ]; then	# on a pty (onpty.py)
		python3 -I "$H/tests/onpty.py" "$A" "$W/$n" $(cat "$H/tests/$n.tty") > "$W/$n.out" 2> "$W/$n.err"
	else
		"$A" -t 60 "$W/$n" < /dev/null > "$W/$n.out" 2> "$W/$n.err"
	fi
	echo $? > "$W/$n.st"
	if [ $bless = 1 ]; then cp "$W/$n.out" "$H/tests/$n.stdout"; cp "$W/$n.st" "$H/tests/$n.status"; fi
	if cmp -s "$W/$n.out" "$H/tests/$n.stdout" && cmp -s "$W/$n.st" "$H/tests/$n.status"; then
		pass=$((pass + 1))
	else
		echo "FAIL $n: status $(cat "$W/$n.st") (want $(cat "$H/tests/$n.status" 2>/dev/null)); $(diff "$W/$n.out" "$H/tests/$n.stdout" 2>&1 | head -3 | tr '\n' ' ')"
		fail=$((fail + 1))
	fi
done
echo "armrun tests: $pass passed, $fail failed"
[ $fail -eq 0 ]
