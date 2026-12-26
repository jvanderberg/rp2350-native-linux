#!/usr/bin/env bash
# build-extras.sh BR OUT: cross-compiles the ATRANS tests and busybox with
# the ATRANS toolchain (atrans-gcc on PATH, BR = its Buildroot output) into
# the tree OUT. The programs in extras/ are not in the image (they are
# built on the board, extras/README.md), but for glassterm; and the X
# server, crystalx, built on the host.
# Runs in the container; the repository is at /native, read-only.
set -euo pipefail
BR=$1 OUT=$2
T=/native/atrans/tests
CC=atrans-gcc
CFLAGS="-Os -Wall -Wno-unused-result -ffunction-sections -fdata-sections"
LDFLAGS="-Wl,--gc-sections"
B=$OUT/build
rm -rf "$OUT"
mkdir -p "$B" "$OUT/usr/bin" "$OUT/usr/sbin" "$OUT/usr/libexec/atrans-tests"

cc() { echo "  CC $*" | cut -c1-120; $CC $CFLAGS "$@" $LDFLAGS; }

# xauth (atrans/xauth.c): dropbear runs it to store an X11 forwarding's cookie
cc -o "$OUT/usr/bin/xauth" /native/atrans/xauth.c

# watchd, mdnsd, glass-login, vt-watch: small persistent helpers moved out of
# FDPIC low kernel RAM (where libuClibc/hush cost 64-125 KiB each) into ATRANS
# with a 16 KiB stack (their largest stack frames are < 2 KiB).
cc -Wl,--defsym=__atrans_stack=0x4000 -o "$OUT/usr/sbin/watchd" /native/tests/watchd.c
cc -Wl,--defsym=__atrans_stack=0x4000 -o "$OUT/usr/sbin/mdnsd" /native/tests/mdnsd.c
cc -Wl,--defsym=__atrans_stack=0x4000 -o "$OUT/usr/sbin/glass-login" /native/atrans/glass-login.c
cc -Wl,--defsym=__atrans_stack=0x4000 -o "$OUT/usr/sbin/vt-watch" /native/atrans/vt-watch.c
# ntpsync: 32 KiB, as musl's getaddrinfo keeps about 10 KiB of DNS buffers on
# the stack (name_from_dns)
cc -Wl,--defsym=__atrans_stack=0x8000 -o "$OUT/usr/sbin/ntpsync" /native/tests/ntpsync.c

# glassterm (extras/glassterm): the HDMI console's terminal, 256 colours;
# 32 KiB of stack (it runs all the time: the default 128 KiB is most of it)
V=/native/extras/lib/vt
cc -D_GNU_SOURCE -Wl,--defsym=__atrans_stack=0x8000 -o "$OUT/usr/bin/glassterm" /native/extras/glassterm/glassterm.c $V/vt.c $V/sb.c $V/lz.c $V/vtutil.c

# crystalx-web (extras/crystalx): serves the browser crystalX WASM client and
# bridges its terminal PTYs and X11 sockets; 32 KiB stack (runs all the time)
CW=/native/extras/crystalx
cc -D_GNU_SOURCE -Wl,--defsym=__atrans_stack=0x8000 -o "$OUT/usr/sbin/crystalx-web" \
  "$CW/main.c" "$CW/util.c" "$CW/auth.c" "$CW/http.c" "$CW/ws.c"

# crystalx (xserver/): the glass display's X server, which x11.h programs
# start on a console; built on the host (run-build.sh), Rust with std
X=/native/xserver/target/thumbv7em-atrans-linux-musleabi/release/crystalx
if [ -f "$X" ]; then
  install -m 755 "$X" "$OUT/usr/bin/crystalx"
  install -d "$OUT/usr/share/licenses/crystalx"
  install -m 644 /native/fonts/LICENSE "$OUT/usr/share/licenses/crystalx/LICENSE-dejavu"
  install -m 644 /native/fonts/LICENSE-glass-bitmaps "$OUT/usr/share/licenses/crystalx/LICENSE-glass-bitmaps"
else
  echo "build-extras: no $X (xserver/build.sh board)" >&2
  exit 1
fi

# config (extras/config/): paged config utility sharing boot/setup-ui with nativeboot
CFG=/native/extras/config/target/thumbv7em-atrans-linux-musleabi/release/config
if [ -f "$CFG" ]; then
  install -m 755 "$CFG" "$OUT/usr/bin/config"
else
  echo "build-extras: no $CFG (extras/config/build.sh board)" >&2
  exit 1
fi

# ATRANS tests (tests/README in this directory)
for t in "$T"/*.c; do
  n=$(basename "$t" .c)
  cc -o "$OUT/usr/libexec/atrans-tests/$n" "$t" -lpthread
done
cp "$T/run-tests.sh" "$OUT/usr/libexec/atrans-tests/"

# busybox as an ATRANS program: the shell and interactive applets of the
# native image (busybox-atrans.sh)
/native/atrans/busybox-atrans.sh "$OUT"

rm -rf "$B"
