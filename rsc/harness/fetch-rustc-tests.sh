#!/usr/bin/env bash
# fetch-rustc-tests.sh [DEST] [--volume]: rustc's tests/ui/borrowck and
# tests/ui/nll (plan section 8: the differential borrow-checking corpus) at
# a pinned rust-lang/rust commit, outside the repository.
#
#   DEST      default ~/.cache/rsc-infra/rustc-tests/COMMIT
#   --volume  also copy them into the rp2350-native-work volume
#             (WORK_VOLUME) at /work/rsc-infra-rustc-tests
#   COMMIT    default: the commit of the pinned toolchain's rustc (1.97.1,
#             8bab26f4f68e), so the tests match the oracle that judges them
#   DIRS      the tests/ui directories, default "borrowck nll"
#             (import-rustc-tests.py reads more: see there)
#
# A sparse, blobless, depth-1 fetch of that one commit: only those two
# directories are downloaded. Classifying them (rsc --parse-only, then
# accept/reject and codes against rustc --emit=metadata) comes later.
set -euo pipefail
COMMIT=${COMMIT:-8bab26f4f68e0e26f0bb7960be334d5b520ea452}
DIRS=${DIRS:-borrowck nll}
DEST= volume=
for a in "$@"; do
	case $a in
	--volume) volume=1 ;;
	*) DEST=$a ;;
	esac
done
DEST=${DEST:-$HOME/.cache/rsc-infra/rustc-tests/$COMMIT}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
case $(cd "$(dirname "$DEST")" 2>/dev/null && pwd || echo "$DEST")/ in
"$REPO"/*) echo "fetch-rustc-tests: $DEST is inside the repository; give a path outside it" >&2; exit 2 ;;
esac
have=1
for d in $DIRS; do [[ -d $DEST/tests/ui/$d ]] || have=; done
sparse=()
for d in $DIRS; do sparse+=("/tests/ui/$d/"); done
if [[ -n $have ]] && [[ $(git -C "$DEST" rev-parse HEAD 2>/dev/null) == "$COMMIT" ]]; then
	echo "fetch-rustc-tests: already in $DEST"
elif [[ $(git -C "$DEST" rev-parse HEAD 2>/dev/null) == "$COMMIT" ]]; then
	# the commit is there: widen the checkout to the new directories
	git -C "$DEST" sparse-checkout set --no-cone "${sparse[@]}"
else
	rm -rf "$DEST"
	mkdir -p "$DEST"
	git -C "$DEST" init -q
	git -C "$DEST" remote add origin https://github.com/rust-lang/rust.git
	git -C "$DEST" sparse-checkout set --no-cone "${sparse[@]}"
	git -C "$DEST" fetch -q --depth 1 --filter=blob:none origin "$COMMIT"
	git -C "$DEST" checkout -q FETCH_HEAD
fi
counts=
for d in $DIRS; do counts="$counts tests/ui/$d $(find "$DEST/tests/ui/$d" -name '*.rs' | wc -l | tr -d ' ')"; done
echo "fetch-rustc-tests: $DEST at ${COMMIT:0:12}:$counts (.rs files)"
if [[ -n $volume ]]; then
	srcs=
	for d in $DIRS; do srcs="$srcs /src/$d"; done
	docker run --rm -v "$DEST/tests/ui:/src:ro" -v "${WORK_VOLUME:-rp2350-native-work}:/work" alpine \
		sh -c "rm -rf /work/rsc-infra-rustc-tests && mkdir -p /work/rsc-infra-rustc-tests && cp -r$srcs /work/rsc-infra-rustc-tests/"
	echo "fetch-rustc-tests: copied to /work/rsc-infra-rustc-tests in ${WORK_VOLUME:-rp2350-native-work}"
fi
