#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Run on the host after atrans/run-build.sh toolchain.
set -euo pipefail
cd "$(dirname "$0")/../.."
. tools/preflight.sh
dir="$PWD/out/consoles"
case ${GLASS_UTEXT:-} in
    1) dir="$dir/glass";;
    "") ;;
    *) echo 'Set GLASS_UTEXT=1 or leave it unset' >&2; exit 2;;
esac
mkdir -p "$dir"
docker run --rm -v "$PWD:/native:ro" -v "$dir:/out" -v "$WORK_VOLUME:/work:ro" \
    -e GLASS_UTEXT="${GLASS_UTEXT:-}" --user "$(id -u):$(id -g)" "$BUILD_IMAGE" \
    /native/extras/consoles/build-gcc.sh /out
cp extras/consoles/play extras/consoles/CoralRush.sfc "$dir/"
echo "Built $dir/nes, $dir/snes and $dir/snes-4m and copied the Coral Rush demo"
