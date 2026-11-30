#!/usr/bin/env bash
# fuzz.sh: the differential fuzzer (harness/fuzz/fuzz.py; see harness/fuzz/README.md).
#
#   rsc/harness/fuzz.sh [--minutes M | --n N] [--seed S] [--batch B] [--size X] [--no-reduce]
#   rsc/harness/fuzz.sh --reduce FILE.rs
#   rsc/harness/fuzz.sh --check FILE.rs...
#
# Builds rsc-host (release) and librsrt.a when it is missing, then runs
# fuzz.py: generated programs, rustc (the oracle) against rsc, on the host
# (native.sh) or in one rp2350-native-tcc container (runner.sh chooses); mismatches reduced into harness/fuzz/found/.
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd)
R=$(dirname "$H")
REPO=$(dirname "$R")
TC=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml")
T=armv7-unknown-linux-musleabi
rustup target list --installed --toolchain "$TC" | grep -qx $T || rustup target add --toolchain "$TC" $T
(cd "$R" && cargo build --release --quiet --bin rsc-host)
. "$H/runner.sh"
[[ $RSC_RUNNER == native ]] && export RSRT=${RSRT:-$(rsc_rsrt "$R")}
if [[ ! -f ${RSRT:-$R/runtime/librsrt.a} ]]; then
	docker run --rm -v "$REPO:/native" -v "${WORK_VOLUME:-rp2350-native-work}:/work" rp2350-native-tcc \
		sh /native/rsc/runtime/build.sh gcc
fi
exec python3 "$H/fuzz/fuzz.py" "$@"
