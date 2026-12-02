#!/usr/bin/env bash
# gen-expected.sh [CASE...]: on the host, build each cases/CASE.rs with
# host rustc and write what it does to cases/CASE.expected (all cases with
# a .rs when none are named). The .expected files are committed; rerun
# this after changing a .rs, and say which rustc made them.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
[ $# -gt 0 ] || set -- $(ls cases/*.rs | sed 's#cases/##; s#\.rs$##')
echo "rustc: $(rustc --version)"
for c in "$@"; do
	rustc --edition 2021 -C overflow-checks=on -o "$tmp/$c" "cases/$c.rs" 2> "$tmp/$c.log" || { cat "$tmp/$c.log"; exit 1; }
	runs=cases/$c.runs; [ -f "$runs" ] || runs=/dev/null
	[ -s "$runs" ] || { runs=$tmp/one; echo - > "$runs"; }
	in=$PWD/cases/$c.stdin; [ -f "$in" ] || in=/dev/null
	RS_STDIN=$in bash runcase.sh "$runs" "$tmp/$c" > "cases/$c.expected" 2>/dev/null
	echo "$c: $(grep -c '^=== run' "cases/$c.expected") runs"
done
