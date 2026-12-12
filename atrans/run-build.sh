#!/usr/bin/env bash
# Host wrapper: build the ATRANS toolchain and programs in Docker.
# Usage: atrans/run-build.sh [all|toolchain|sysroot|extras|pic|root|shell]
#   toolchain  gcc + musl (static, Thumb-2 ARMv7-M, soft-float, the ATRANS
#              v3 layout) and the Buildroot packages (tmux, dropbear, ...)
#   sysroot    out/atrans-sysroot.tar.gz, which the host's Rust builds link with
#   extras     the ATRANS tests, busybox, claude-guest-mcp and crystalx (the
#              last two built here, with host Rust)
#   pic        v4 X clients and compiler in out/tcc-root after native-build.sh
#   root       out/atrans-root/ and its tarballs
#   shell      a shell in the container with the toolchain on PATH
#   make ARGS  make in the Buildroot output, e.g. make dropbear-dirclean all
# Runs in the rp2350-native-build image with the Buildroot checkout in src/
# (see ../run-build.sh); the trees live in the work volume under
# /work/atrans-*. The busybox source busybox-atrans.sh builds is the one the
# native rootfs build downloads (../run-build.sh rootfs): run that first.
set -euo pipefail
cd "$(dirname "$0")"
. ../tools/preflight.sh
stage=${1:-all}
case "$stage" in all|toolchain|sysroot|extras|pic|root|shell|make) ;; *)
  echo "Usage: $0 [all|toolchain|sysroot|extras|pic|root|shell|make ARGS...]" >&2; exit 2;;
esac
for tool in git docker; do need_tool "$tool" 'See README.md.'; done
docker info >/dev/null || { echo 'Start Docker and retry.' >&2; exit 1; }
buildroot_src "$(cd .. && pwd)"
# claude-guest-mcp and crystalx are Rust; the container has none, so they
# are built here. crystalx links with the board's musl: out/atrans-sysroot.tar.gz
# (the sysroot stage), so in "all" they come after the toolchain.
if [[ $stage == all || $stage == extras ]]; then
  need_tool cargo 'Install Rust (rustup) to build claude-guest-mcp.'
fi
host_rust() {
  rustup target list --installed | grep -qx thumbv7m-none-eabi || rustup target add thumbv7m-none-eabi
  # claude-remote/.cargo/config.toml links it with link-arm.x; kept
  # unstripped for check-atrans.py (install-root.sh strips it)
  (cd ../claude-remote && CARGO_PROFILE_RELEASE_STRIP=false cargo build --release --locked --target thumbv7m-none-eabi \
    --target-dir ../out/atrans-cargo)
  # the board's X server (xserver/, Rust with std), installed by build-extras.sh
  ../xserver/build.sh board
  ../extras/config/build.sh board
  # the browser crystalX WASM client (crystalx/ submodule), installed by install-root.sh
  [ -f ../crystalx/wasm/Cargo.toml ] || {
    echo "atrans/run-build: no crystalx submodule; run: git submodule update --init crystalx" >&2
    exit 1
  }
  rustup target list --installed | grep -qx wasm32-unknown-unknown || rustup target add wasm32-unknown-unknown
  (cd ../crystalx && cargo build -p crystalx-wasm --target wasm32-unknown-unknown --profile wasm-release --locked \
    --target-dir ../out/crystalx-wasm-cargo)
  mkdir -p ../out/crystalx-web
  cp ../crystalx/web/index.html ../crystalx/web/app.js ../out/crystalx-web/
  gzip -9 -c ../out/crystalx-wasm-cargo/wasm32-unknown-unknown/wasm-release/crystalx_wasm.wasm \
    > ../out/crystalx-web/crystalx.wasm.gz
}
mkdir -p ../out
docker build -q -t $BUILD_IMAGE ../docker >/dev/null
docker volume create $WORK_VOLUME >/dev/null
run() { # STAGE-AND-ARGS [docker run options]
  local args=$1; shift
  docker run --rm "$@" -v "$PWD/../src:/src" -v "$PWD/../out:/out" -v "$PWD/..:/native:ro" \
    -v $WORK_VOLUME:/work --user 0 $BUILD_IMAGE bash -c '
      set -e
      trap "chown -R $1 /out" EXIT
      chown builder /work; chown -R builder /out
      if [ "$2" = shell ]; then  # one word: the stage alone
        su builder -c "PATH=/work/atrans-br/host/bin:\$PATH bash"
      else
        su builder -c "/native/atrans/build.sh $2"  # $2: the stage and its arguments
      fi
    ' _ "$(id -u):$(id -g)" "$args"
}
logged() { # STAGE-AND-ARGS
  run "$1" 2>&1 | tee "../out/atrans-build-${1%% *}.log"
}
case $stage in
  shell) run shell -it ;;
  all) logged toolchain; logged sysroot; host_rust; logged extras; logged root ;;
  extras) host_rust; logged extras ;;
  *) logged "$*" ;;
esac
