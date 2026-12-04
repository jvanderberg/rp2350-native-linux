#!/usr/bin/env bash
# make-sysroot.sh BR SR: the on-board sysroot for cc (tcc) in SR, from the
# Buildroot output BR. It needs only the toolchain stage, so the host's
# Rust builds (xserver/build.sh board) can link against it before the
# extras stage. Runs in the container.
set -euo pipefail
BR=$1 SR=$2
# the real path: gcc -M names the headers by it (staging is a symlink)
STG=$(readlink -f "$BR/staging")
export PATH=$BR/host/bin:$PATH
rm -rf "$SR"
# the on-board sysroot for cc (tcc) at /usr/lib/atrans: musl's headers, the
# kernel UAPI headers they and the tests need, ncurses; crt*.o, libc.a,
# libgcc.a, libncursesw.a. Nothing links dynamically, so .a only.
mkdir -p "$SR/include" "$SR/lib"
W=$(mktemp -d)
MUSL=$(ls -d "$BR"/build/musl-[0-9]*)
{
  (cd "$MUSL/include" && find . -name '*.h' | sed 's|^\./||')
  (cd "$MUSL/arch/arm" && find bits -name '*.h')
  (cd "$MUSL/arch/generic" && find bits -name '*.h')
  echo bits/alltypes.h; echo bits/syscall.h
  echo curses.h; echo ncurses.h; echo term.h; echo panel.h; echo menu.h; echo form.h
  echo linux/gpio.h; echo linux/i2c-dev.h; echo linux/spi/spidev.h; echo linux/input.h
  echo linux/fb.h; echo linux/if.h; echo linux/random.h; echo linux/limits.h
} | sort -u | sed 's|.*|#include <&>|' > "$W/headers.c"
atrans-gcc -M -E -D_GNU_SOURCE -D_XOPEN_SOURCE_EXTENDED "$W/headers.c" -o "$W/headers.d" 2>/dev/null ||
  atrans-gcc -M -MG -E -D_GNU_SOURCE "$W/headers.c" -o "$W/headers.d"
sed 's/[\\ ]/\n/g' "$W/headers.d" | grep "^$STG/usr/include/" | sort -u | while read -r f; do
  rel=${f#"$STG"/usr/include/}
  mkdir -p "$SR/include/$(dirname "$rel")"
  cp "$f" "$SR/include/$rel"
done
rm -rf "$W"
for f in crt1.o crti.o crtn.o rcrt1.o libc.a libm.a libpthread.a libcrypt.a libdl.a librt.a libutil.a libresolv.a libxnet.a; do
  [ -e "$STG/usr/lib/$f" ] && cp "$STG/usr/lib/$f" "$SR/lib/"
  [ -e "$STG/lib/$f" ] && cp "$STG/lib/$f" "$SR/lib/"
done
for f in libncursesw.a libpanelw.a libmenuw.a libformw.a; do
  [ -e "$STG/usr/lib/$f" ] && cp "$STG/usr/lib/$f" "$SR/lib/"
done
GCCLIB=$(atrans-gcc -print-libgcc-file-name)
cp "$GCCLIB" "$(dirname "$GCCLIB")"/crtbeginT.o "$(dirname "$GCCLIB")"/crtend.o "$SR/lib/"
# the v3 link script atrans-gcc uses by default (build.sh v3_default)
install -m 644 /native/atrans/atrans-v3.ld "$SR/lib/atrans-v3.ld"
# narrow-curses names for builds that say -lncurses
for l in ncurses panel menu form; do ln -sf lib${l}w.a "$SR/lib/lib$l.a"; done
# no debug info on the board (libgcc.a is 10 MB with it)
find "$SR/lib" -type f \( -name "*.a" -o -name "*.o" \) -exec atrans-strip --strip-debug {} +
chmod -R u+rwX,go+rX,go-w "$SR"
