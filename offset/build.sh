#!/usr/bin/env bash
# Offset-process prototype (docs/offset-processes.md): the rewritten musl and
# libgcc, and the test programs, each built twice with the same flags:
# plain atrans-gcc ("ref") and offset-gcc ("ofs"). Runs in the build
# container (atrans/run-build.sh shell, or docker run with /work and /native).
#   offset/build.sh [lib] [progs]     default: both
# Output: /work/offset/lib (OFFSET_LIB), /work/offset/out/{ref,ofs}/
set -euo pipefail
export PATH=/work/atrans-br/host/bin:$PATH
O=/work/offset
D=/native/offset
OUT=$O/out
stages=${*:-lib progs}
REF=arm-atrans-linux-musleabi-gcc
OFS=$D/offset-gcc
J=$(nproc)

lib() {
  mkdir -p $O/lib
  # musl, with offset memcpy and memset (arm/memcpy.S uses r9 as a general
  # register): offset/lib, passed through the rewriter as they are
  rm -rf $O/musl
  cp -a /work/atrans-br/build/musl-1.2.6 $O/musl
  cd $O/musl
  make clean >/dev/null 2>&1 || true
  cp $D/lib/memcpy.S $D/lib/memset.S src/string/arm/
  CC="$REF -ffixed-r9 -mword-relocations -B$D/bin/" CFLAGS="-Os -g0 -fno-lto" ./configure \
    --target=arm-atrans-linux-musleabi --host=arm-atrans-linux-musleabi --prefix=/usr --libdir=/lib \
    --disable-gcc-wrapper --with-malloc=oldmalloc --enable-static --disable-shared >/dev/null
  make -j$J lib/libc.a lib/crt1.o lib/crti.o lib/crtn.o lib/rcrt1.o lib/Scrt1.o >/dev/null
  cp lib/*.o lib/libc.a $O/lib/
  # libgcc: its build tree, copied, with the compiler flags and -B for bin/as
  local B=/work/atrans-br/build/host-gcc-final-15.3.0
  local G=$B/build/arm-atrans-linux-musleabi/libgcc
  rm -rf $O/libgcc
  cp -a $G $O/libgcc
  cd $O/libgcc
  for f in $(find $G -maxdepth 1 -type l); do rm -f "$(basename "$f")"; ln -s "$(readlink -f "$f")" "$(basename "$f")"; done
  rm -f ./*.dep ./*.o libgcc.a libgcov.a libgcc_eh.a
  sed -i "s|^srcdir = .*|srcdir = $B/libgcc|; s|^gcc_objdir = .*|gcc_objdir = $B/build/gcc|; \
    s|^libgcc_topdir = .*|libgcc_topdir = $B|; \
    s|^CC = $B/build/./gcc/xgcc |CC = $B/build/./gcc/xgcc -ffixed-r9 -mword-relocations -B$D/bin/ |" Makefile
  # libunwind.S (C++/Rust exceptions) can't be rewritten (sp in macro
  # arguments), and the unwinder reads the exception tables in the text
  # through data pointers: no exceptions in offset programs
  make -k -j$J libgcc.a crtbeginT.o crtend.o crtbegin.o >$O/libgcc.log 2>&1 || true
  local have=
  for m in $(arm-atrans-linux-musleabi-ar t "$($REF -print-libgcc-file-name)"); do
    [ -f "$m" ] && have="$have $m"
  done
  rm -f $O/lib/libgcc.a
  # shellcheck disable=SC2086
  arm-atrans-linux-musleabi-ar rcs $O/lib/libgcc.a $have
  cp crtbeginT.o crtend.o crtbegin.o $O/lib/
  echo "offset lib: $(ls $O/lib | tr '\n' ' ')"
}

# build PROGRAM with CC into $OUT/VARIANT
progs() {
  mkdir -p $OUT/ref $OUT/ofs $OUT/neg $O/src
  cd $O/src
  # CoreMark
  if [ ! -d coremark ]; then
    curl -fsSL https://github.com/eembc/coremark/archive/refs/heads/main.tar.gz | tar xz
    mv coremark-main coremark
  fi
  # Lua, from the ATRANS Buildroot tree
  [ -d lua ] || cp -a /work/atrans-br/build/lua-5.4.8 lua
  for v in ${OFS_VARIANTS:-ref ofs}; do
    local cc=$REF
    [ $v != ref ] && cc=$OFS
    local o=$OUT/$v
    $cc -O2 -o $o/hello $D/tests/hello.c
    $cc -O2 -fno-builtin -o $o/memtest $D/tests/memtest.c
    $cc -O2 -o $o/perfbench /native/tests/perfbench.c
    $cc -O2 -o $o/movetest $D/tests/movetest.c -lpthread
    (cd coremark && $cc -O2 -Iposix -I. -DPERFORMANCE_RUN=1 -DITERATIONS=3000 \
      -DFLAGS_STR="\"-O2 $v\"" core_list_join.c core_main.c core_matrix.c core_state.c core_util.c \
      posix/core_portme.c -o $o/coremark)
    (cd lua/src && $cc -O2 -DLUA_USE_POSIX -DLUA_COMPAT_5_3 -o $o/lua \
      $(ls ./*.c | grep -v luac.c) -lm)
    busybox $v
  done
  ls -la $OUT/ref $OUT/ofs
}

# busybox: atrans/busybox-atrans.sh's config, built with each compiler
busybox() {
  local v=$1 W=$O/busybox-$1 cc=$REF
  [ "$v" != ref ] && cc=$OFS
  local SRC=/work/dl/busybox/busybox-1.38.0.tar.bz2
  local CFG="/src/buildroot/package/busybox/busybox-minimal.config /native/busybox.fragment /native/atrans/busybox-atrans.config"
  if [ ! -f $W/.config ]; then
    rm -rf $W && mkdir -p $W
    tar -xjf $SRC -C $W --strip-components=1
    for p in /src/buildroot/package/busybox/*.patch /native/patches/busybox/*.patch; do patch -d $W -p1 -s < "$p"; done
    : > $W/.config
    for f in $CFG; do
      for s in $(sed -n 's/^\(CONFIG_[A-Z0-9_]*\)=.*/\1/p; s/^# \(CONFIG_[A-Z0-9_]*\) is not set$/\1/p' "$f"); do
        sed -i "/^# $s is not set\$/d; /^$s=/d" $W/.config
      done
      grep -E '^(CONFIG_|# CONFIG_.* is not set$)' "$f" >> $W/.config
    done
    { yes '' || true; } | make -C $W CROSS_COMPILE=arm-atrans-linux-musleabi- ARCH=arm oldconfig >/dev/null
  fi
  # make doesn't know the rewriter or the rewritten libc: rebuild after them
  if [ "$v" != ref ] && [ -f $W/busybox ] &&
     { [ $D/offset-rewrite.py -nt $W/busybox ] || [ $D/bin/as -nt $W/busybox ] || [ $O/lib/libc.a -nt $W/busybox ]; }; then
    make -C $W ARCH=arm clean >/dev/null
  fi
  make -C $W CROSS_COMPILE=arm-atrans-linux-musleabi- CC="$cc" ARCH=arm SKIP_STRIP=y \
    CONFIG_EXTRA_CFLAGS="-Os" CONFIG_EXTRA_LDFLAGS="-Wl,--defsym=__atrans_stack=0x8000" \
    -j$J busybox >$O/busybox-$v.log 2>&1 || { tail -30 $O/busybox-$v.log; exit 1; }
  cp $W/busybox $OUT/$v/busybox
}

for s in $stages; do $s; done
