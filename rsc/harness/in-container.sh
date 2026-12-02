#!/bin/bash
# in-container.sh OUT [RSRT]: the half of the differential harness that runs in the
# rp2350-native-tcc image (run.sh starts it; qemu-arm and the cross tcc
# are there, Rust is not). OUT is this run's directory as the container
# sees it (/native/rsc/target/harness/run-ID).
#
#   OUT/oracle/NAME        rustc's executable (armv7-unknown-linux-musleabi)
#   OUT/cand/NAME.o        rsc-host's object, when it made one
#   OUT/std/libstd.a       std's code (rsc-host -Z build-std), linked before
#                          librsrt.a when it is there
# For each, NAME.stdout, NAME.stderr and NAME.status are written next to it;
# a candidate's link errors go to OUT/cand/NAME.lerr. The candidate is
# linked as the board's cc links: the cross tcc (XB, the rp2350-native-work
# volume's tcc-cross-board), the board's musl sysroot and librsrt.a (RSRT,
# default /native/rsc/runtime/librsrt.a, when it exists), with -g so
# check-atrans.py could read it.
set -u
OUT=${1:?usage: in-container.sh OUT [RSRT]}
XB=${XB:-/work/tcc-cross-board}
XTCC="$XB/armv7m-tcc -B$XB/B"
RSRT=${2:-/native/rsc/runtime/librsrt.a}
TIMEOUT=${TIMEOUT:-10}
# scratch for the links, in the volume: one directory per run, since
# every checkout shares the volume and runs may overlap
W=$(mktemp -d /work/rsc-infra-run.XXXXXX)
rm -rf "$W"
mkdir -p "$W"
trap 'rm -rf "$W"' EXIT

# run() BASE EXE NAME: qemu-arm EXE, its results next to BASE. Each run
# gets a fresh, empty working directory, argv[0] NAME, stdin from
# OUT/in/NAME.stdin (else /dev/null) and the arguments in OUT/in/NAME.args
# (docs/rsc-m6-plan.md 3.5.6).
run() {
	local in=/dev/null cwd a=()
	[ -f "$OUT/in/$3.stdin" ] && in=$OUT/in/$3.stdin
	[ -f "$OUT/in/$3.args" ] && read -ra a < "$OUT/in/$3.args"
	cwd=$(mktemp -d "$W/cwd.XXXXXX")
	(cd "$cwd" && timeout "$TIMEOUT" qemu-arm -0 "$3" "$2" ${a[@]+"${a[@]}"}) > "$1.stdout" 2> "$1.stderr" < "$in"
	echo $? > "$1.status"
	rm -rf "$cwd"
}

n_oracle=0
for exe in "$OUT"/oracle/*; do
	case ${exe##*/} in *.*) continue ;; esac
	[ -x "$exe" ] || continue
	run "$exe" "$exe" "${exe##*/}"
	n_oracle=$((n_oracle + 1))
done

n_cand=0
rsrt=
if [ -f "$RSRT" ]; then rsrt=$RSRT; else echo "in-container: no $RSRT: candidates are linked without librsrt.a" >&2; fi
libstd=
[ -f "$OUT/std/libstd.a" ] && libstd=$OUT/std/libstd.a
for obj in "$OUT"/cand/*.o; do
	[ -f "$obj" ] || continue
	base=${obj%.o}
	name=${base##*/}
	rm -f "$base.stdout" "$base.stderr" "$base.status" "$base.lerr"
	if ! $XTCC -g -o "$W/$name" "$obj" $libstd $rsrt 2> "$base.lerr"; then
		continue
	fi
	run "$base" "$W/$name" "$name"
	n_cand=$((n_cand + 1))
done
echo "in-container: ran $n_oracle oracle and $n_cand candidate programs"
