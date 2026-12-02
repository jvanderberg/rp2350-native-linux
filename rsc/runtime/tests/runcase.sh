#!/usr/bin/env bash
# runcase.sh RUNSFILE PROGRAM...: run PROGRAM once per line of RUNSFILE
# (its arguments; an empty line or "-" for none; "| ARGS" pipes stdout into
# `head -n 1`) and print what each run did, in the .expected format:
# stdout, stderr and both together (2>&1), then the exit status. Panic
# thread ids and rustc's source hash are normalised away. Each run starts
# in a fresh, empty working directory, with stdin from RS_STDIN (the
# case's CASE.stdin; /dev/null without one).
set -u
in=${RS_STDIN:-/dev/null}
runs=$1; shift
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
norm() {
	sed -E -e "s/^thread '([^']*)' \([0-9]+\) panicked/thread '\1' (TID) panicked/" \
		-e 's#/rustc/[0-9a-f]+/##' "$1"
}
section() { echo "--- $1"; norm "$2"; echo; echo "--- end"; }
# a fresh working directory for the next run (the program and the files
# here are absolute paths)
fresh() { cd "$t"; rm -rf "$t/wd"; mkdir "$t/wd"; cd "$t/wd"; }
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
		fresh
		"$@" < "$in" 2> "$t/err" | head -n 1 > "$t/out"
		st=${PIPESTATUS[0]}
		section stdout "$t/out"
		section stderr "$t/err"
	else
		fresh
		"$@" < "$in" > "$t/out" 2> "$t/err"
		st=$?
		fresh
		"$@" < "$in" > "$t/both" 2>&1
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
