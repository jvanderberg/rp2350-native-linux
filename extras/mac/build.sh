#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
if [[ ${1:-} == --profile ]]; then
    if [[ $# != 3 || ! -f $2 || ! -f $3 ]]; then
        echo "usage: $0 --profile ROM DISK" >&2
        exit 2
    fi
    rom=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
    disk=$(cd "$(dirname "$3")" && pwd)/$(basename "$3")
    set -- --profile
fi
cd "$(dirname "$0")/../.."
. tools/preflight.sh
mkdir -p out/mac
mounts=()
if [[ ${1:-} == --profile ]]; then
    # Run the instrumented ARM binary with QEMU from the test image.
    qdir=$(mktemp -d "$PWD/out/mac/qemu.XXXXXX")
    trap 'rm -rf "$qdir"' EXIT
    docker build -q -t atrans-qemu atrans/qemu
    docker run --rm --user "$(id -u):$(id -g)" -v "$qdir:/q" atrans-qemu \
        cp /usr/bin/qemu-arm-static /q/qemu-arm-static
    mounts=(-v "$qdir:/q:ro" -v "$rom:/train/Plus.rom:ro" -v "$disk:/train/Boot.dsk:ro")
fi
docker run --rm -v "$PWD:/native:ro" -v "$PWD/out/mac:/out" -v "$WORK_VOLUME:/work:ro" \
    -e GLASS_UTEXT="${GLASS_UTEXT:-}" \
    ${mounts[@]+"${mounts[@]}"} --user "$(id -u):$(id -g)" "$BUILD_IMAGE" /native/extras/mac/build-gcc.sh /out "$@"
