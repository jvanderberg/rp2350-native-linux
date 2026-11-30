#!/usr/bin/env bash
# build.sh: build rsc for the board and for the host, on the host (rustup's
# pinned toolchain; the containers have no Rust).
#   target/thumbv7m-none-eabi/release/rsc  the board binary, an ATRANS v3
#                                          program (unstripped, for
#                                          check-atrans.py)
#   target/release/rsc-host                the host driver (tests, harness/)
# Then it prints the board binary's text size against the 768 KiB budget
# (plan 6.1) and, with arm-none-eabi-objdump and -readelf on PATH (or in
# OBJDUMP/READELF), runs atrans/check-atrans.py on it.
#   rsc/build.sh [--board|--host]
# Every cargo build of rsc runs rustc through rustc-remap.sh
# (.cargo/config.toml): std's source paths stay /rustc/COMMIT with the
# toolchain's rust-src installed or not, so sizes compare across machines.
set -euo pipefail
cd "$(dirname "$0")"
what=${1:-all}
rustup target list --installed | grep -qx thumbv7m-none-eabi || rustup target add thumbv7m-none-eabi
if [[ $what != --host ]]; then
  # without lowering v0 (the `v0` feature, a default): the board compiles
  # through the LIR only (Cargo.toml)
  cargo build --release --locked --target thumbv7m-none-eabi --no-default-features --features board --bin rsc
  B=target/thumbv7m-none-eabi/release/rsc
  OBJDUMP=${OBJDUMP:-$(command -v arm-none-eabi-objdump || true)}
  READELF=${READELF:-$(command -v arm-none-eabi-readelf || true)}
  # text and rodata: what the shared text block holds
  if [[ -n $READELF ]]; then
    text=$(( $("$READELF" -lW "$B" | awk '$1 == "LOAD" && $7 == "R" && $8 == "E" { print $5 }') ))
    echo "rsc: text segment $text bytes ($((text / 1024)) KiB of the 768 KiB budget)"
  fi
  if [[ -n $OBJDUMP && -n $READELF ]]; then
    OBJDUMP=$OBJDUMP READELF=$READELF python3 ../atrans/check-atrans.py "$B"
  else
    echo "rsc: no arm-none-eabi-objdump/readelf: check-atrans.py skipped" >&2
  fi
fi
if [[ $what != --board ]]; then
  cargo build --release --locked --bin rsc-host
fi
