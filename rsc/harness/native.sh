#!/usr/bin/env bash
# native.sh OUT [RSRT]: in-container.sh's half of the differential harness
# without Docker: run.sh uses it when RSC_RUNNER=native. The same OUT
# layout and results (see in-container.sh), on the host: the oracle runs
# under armrun (harness/armrun, a user-mode Arm Linux on Unicorn, in place
# of qemu-arm), each candidate is linked with the cross tcc built for the
# host and the board's sysroot, then run the same way. Programs run in
# parallel (JOBS, default the CPU count).
#
# native-setup.sh builds what this needs into NATIVE_WORK (default
# ~/.cache/rp2350-native-work): tcc-cross-board/ (armv7m-tcc and B/),
# tcc-sysroot-board/ and bin/armrun (bin/armrun-HASH: this tree's armrun.c).
set -u
H=$(cd "$(dirname "$0")" && pwd)
OUT=${1:?usage: native.sh OUT [RSRT]}
RSRT=${2:-$H/../runtime/librsrt.a}
NW=${NATIVE_WORK:-$HOME/.cache/rp2350-native-work}
XB=${XB:-$NW/tcc-cross-board}
# armrun from this tree's armrun.c (its run-pass tests may need what it
# added: G231's signals), one build per source, kept by its hash, so
# worktrees at different heads never overwrite each other's
if [ -z "${ARMRUN:-}" ]; then
	A=$H/armrun/armrun.c
	ARMRUN=$NW/bin/armrun-$(shasum "$A" | cut -c1-12)
	if [ ! -x "$ARMRUN" ]; then
		cc -O2 -Wall -o "$ARMRUN.$$" "$A" $(pkg-config --cflags --libs unicorn) && mv -f "$ARMRUN.$$" "$ARMRUN" || { rm -f "$ARMRUN.$$"; echo "native.sh: cannot build $A" >&2; exit 2; }
	fi
fi
TIMEOUT=${TIMEOUT:-10}
JOBS=${JOBS:-$( (sysctl -n hw.ncpu || nproc) 2>/dev/null || echo 4)}
if [ ! -x "$ARMRUN" ] || [ ! -x "$XB/armv7m-tcc" ]; then
	echo "native.sh: no $ARMRUN or $XB/armv7m-tcc: run rsc/harness/native-setup.sh" >&2
	exit 2
fi
W=$(mktemp -d "${TMPDIR:-/tmp}/rsc-native-run.XXXXXX")
trap 'rm -rf "$W"' EXIT

rsrt=
if [ -f "$RSRT" ]; then rsrt=$RSRT; else echo "native: no $RSRT: candidates are linked without librsrt.a" >&2; fi
libstd=
[ -f "$OUT/std/libstd.a" ] && libstd=$OUT/std/libstd.a
export OUT W XB ARMRUN TIMEOUT rsrt libstd

# one line per program: "o NAME" (the oracle's OUT/oracle/NAME) or
# "c NAME" (OUT/cand/NAME.o, linked first)
{
	for exe in "$OUT"/oracle/*; do
		case ${exe##*/} in *.*) continue ;; esac
		[ -x "$exe" ] && echo "o ${exe##*/}"
	done
	for obj in "$OUT"/cand/*.o; do
		[ -f "$obj" ] && { n=${obj##*/}; echo "c ${n%.o}"; }
	done
} | xargs -P "$JOBS" -n 2 bash -c '
	kind=$1 name=$2
	if [ "$kind" = o ]; then
		base=$OUT/oracle/$name exe=$base
	else
		base=$OUT/cand/$name exe=$W/$name
		rm -f "$base.stdout" "$base.stderr" "$base.status" "$base.lerr"
		"$XB/armv7m-tcc" -B"$XB/B" -g -o "$exe" "$base.o" $libstd $rsrt 2> "$base.lerr" || exit 0
	fi
	# as in-container.sh: a fresh, empty working directory, argv[0] NAME,
	# stdin from OUT/in/NAME.stdin (else /dev/null), the arguments in
	# OUT/in/NAME.args
	in=/dev/null a=()
	[ -f "$OUT/in/$name.stdin" ] && in=$OUT/in/$name.stdin
	[ -f "$OUT/in/$name.args" ] && read -ra a < "$OUT/in/$name.args"
	cwd=$(mktemp -d "$W/cwd.XXXXXX")
	(cd "$cwd" && "$ARMRUN" -t "$TIMEOUT" -0 "$name" "$exe" ${a[@]+"${a[@]}"}) > "$base.stdout" 2> "$base.stderr" < "$in"
	echo $? > "$base.status"
	rm -rf "$cwd"
' _

n_oracle=$(find "$OUT/oracle" -maxdepth 1 -name '*.status' 2>/dev/null | wc -l)
n_cand=$(find "$OUT/cand" -maxdepth 1 -name '*.status' 2>/dev/null | wc -l)
echo "native: ran $((n_oracle)) oracle and $((n_cand)) candidate programs"
