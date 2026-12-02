#!/usr/bin/env bash
# build.sh: the board binary, target/thumbv7m-none-eabi/release/tinyrust, an
# ATRANS v3 program (unstripped, for check-atrans.py), on the host with
# rustup's pinned toolchain. Then it prints the text segment's size against
# the 768 KiB budget and, with arm-none-eabi-objdump and -readelf on PATH (or
# in OBJDUMP/READELF), runs atrans/check-atrans.py on it.
set -euo pipefail
P=$(cd "$(dirname "$0")" && pwd)
cd "$P"
rustup target list --installed | grep -qx thumbv7m-none-eabi || rustup target add thumbv7m-none-eabi
cargo build --release --target thumbv7m-none-eabi --bin tinyrust
B=$P/target/thumbv7m-none-eabi/release/tinyrust
OBJDUMP=${OBJDUMP:-$(command -v arm-none-eabi-objdump || true)}
READELF=${READELF:-$(command -v arm-none-eabi-readelf || true)}
# text and rodata: what the shared text block holds
if [[ -n $READELF ]]; then
	text=$(($("$READELF" -lW "$B" | awk '$1 == "LOAD" && $7 == "R" && $8 == "E" { print $5 }')))
	echo "tinyrust: text segment $text bytes ($((text / 1024)) KiB of the 768 KiB budget)"
fi
CA=$(dirname "$P")/atrans/check-atrans.py
if [[ -n $OBJDUMP && -n $READELF && -f $CA ]]; then
	OBJDUMP=$OBJDUMP READELF=$READELF python3 "$CA" "$B"
else
	echo "tinyrust: no arm-none-eabi-objdump/readelf or no $CA: check-atrans.py skipped" >&2
fi
