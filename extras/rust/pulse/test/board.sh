#!/bin/sh
# board.sh A B [OUT]: run.sh's cases on the board. A and B are programs in
# /mnt/sd/extras/pulse-rs (say pulse-c, from test/cref.sh built there with
# tcc, and pulse, built there by tinyrust); the fixtures are in fx/ there
# (mkfixtures.py's output). drive.py runs on this machine and reaches the
# board with ssh -tt, over one shared connection so the fixture switch
# (a rename on the board) is quick.
#   BOARD=root@rp2350.local  STEP=0.07 (drive.py: seconds of quiet that end a frame)
here=$(cd "$(dirname "$0")" && pwd)
a=$1 b=$2 out=${3:-${TMPDIR:-/tmp}/pulse-rs-board}
BOARD=${BOARD:-root@rp2350.local}
D=/mnt/sd/extras/pulse-rs
mkdir -p "$out" || exit 1
# (a short path: a Unix socket name has a length limit)
cm="$HOME/.ssh/cm-pulse-rs-%C"
ssh -o ControlMaster=yes -o ControlPath="$cm" -o ControlPersist=600 -fN "$BOARD" || exit 1
SSH="ssh -o ControlPath=$cm"
status=0
# drive.py's steps in three parts, each a session of its own: on the board
# a step takes 0.2-0.35 s, and all of them don't fit between pulse's
# samples at T0+1 and T0+6 s
for c in ${CASES:-one:100x32 quad:100x32 quad:80x24}; do
  fx=${c%%:*} size=${c#*:}
  for part in ${PARTS:-0:8 8:16 16:}; do
	for who in a b; do
		eval prog=\$$who
		w=$out/$fx-$size-${part%%:*}-$who
		f=$D/fx/$fx
		# put cur and b back as mkfixtures.py made them
		$SSH "$BOARD" "cd $f && if [ -d a ]; then mv cur b && mv a cur; fi" || exit 1
		python3 "$here/drive.py" --size "$size" --step "${STEP:-0.07}" --steps $part \
			--switch "$SSH $BOARD 'read x && cd $f && mv cur a && mv b cur'" "$w" -- \
			$SSH -tt "$BOARD" "cd $D && PULSE_PROC=$f/cur/proc exec ./$prog" || status=1
	done
	$SSH "$BOARD" "cd $D/fx/$fx && if [ -d a ]; then mv cur b && mv a cur; fi"
	r=$out/$fx-$size-${part%%:*}
	if cmp -s "$r-a.raw" "$r-b.raw"; then
		echo "SAME $fx $size steps $part ($(wc -c < "$r-a.raw") bytes)"
	else
		echo "DIFF $fx $size steps $part: diff $r-a.txt $r-b.txt"
		status=1
	fi
  done
done
$SSH -O exit "$BOARD" 2>/dev/null
exit $status
