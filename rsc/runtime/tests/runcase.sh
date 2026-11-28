#!/usr/bin/env bash
# runcase.sh RUNSFILE PROGRAM...: run PROGRAM once per line of RUNSFILE
# (its arguments; an empty line or "-" for none; "| ARGS" pipes stdout into
# `head -n 1`) and print what each run did, in the .expected format:
# stdout, stderr and both together (2>&1), then the exit status. Panic
# thread ids and rustc's source hash are normalised away.
set -u
runs=$1; shift
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
norm() {
	sed -E -e "s/^thread 'main' \([0-9]+\) panicked/thread 'main' (TID) panicked/" \
		-e 's#/rustc/[0-9a-f]+/##' "$1"
}
section() { echo "--- $1"; norm "$2"; echo; echo "--- end"; }
while IFS= read -r line || [ -n "$line" ]; do
	pipe=
	case $line in
	"| "*) pipe=1; line=${line#| } ;;
	-) line= ;;
	esac
	# shellcheck disable=SC2086
	set -- "$@" $line
	echo "=== run: ${pipe:+| }$line"
	if [ -n "$pipe" ]; then
		"$@" 2> "$t/err" | head -n 1 > "$t/out"
		st=${PIPESTATUS[0]}
		section stdout "$t/out"
		section stderr "$t/err"
	else
		"$@" > "$t/out" 2> "$t/err"
		st=$?
		"$@" > "$t/both" 2>&1
		section stdout "$t/out"
		section stderr "$t/err"
		if [ -s "$t/err" ]; then
			section combined "$t/both"
		elif cmp -s "$t/out" "$t/both"; then
			echo "--- combined: as stdout"
		else
			section combined "$t/both"
		fi
	fi
	echo "--- status: $st"
	# drop this run's arguments again
	# shellcheck disable=SC2086
	n=$(set -- $line; echo $#)
	set -- "${@:1:$(($# - n))}"
done < "$runs"
