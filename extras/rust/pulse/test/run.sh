#!/bin/sh
# run.sh A B [OUT]: run programs A and B (C pulse from cref.sh, pulse-rs,
# or anything that reads $PULSE_PROC) through drive.py's scripted session
# on each fixture and size, and compare what they wrote.
#   cases: one 100x32 (one core), quad 100x32 (stacked per-core graphs),
#          quad 80x24 (per-core loads on one line)
# Prints SAME (byte-identical output) or DIFF per case; exit 1 on a DIFF.
here=$(cd "$(dirname "$0")" && pwd)
a=$1 b=$2 out=${3:-${TMPDIR:-/tmp}/pulse-rs-test}
mkdir -p "$out" || exit 1
python3 "$here/mkfixtures.py" "$here/fixtures/board/proc" "$out/fx" || exit 1
status=0
for c in one:100x32 quad:100x32 quad:80x24; do
	fx=${c%%:*} size=${c#*:}
	for who in a b; do
		eval prog=\$$who
		w=$out/$fx-$size-$who
		rm -rf "$w"
		cp -R "$out/fx/$fx" "$w"
		PULSE_PROC=$w/cur/proc python3 "$here/drive.py" --size "$size" \
			--switch "read x && mv '$w/cur' '$w/a' && mv '$w/b' '$w/cur'" "$w" -- "$prog" >/dev/null || status=1
	done
	if cmp -s "$out/$fx-$size-a.raw" "$out/$fx-$size-b.raw"; then
		echo "SAME $fx $size ($(wc -c < "$out/$fx-$size-a.raw") bytes)"
	else
		echo "DIFF $fx $size: diff $out/$fx-$size-a.txt $out/$fx-$size-b.txt"
		status=1
	fi
done
exit $status
