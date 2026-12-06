#!/usr/bin/env bash
# install-root.sh BR EX ROOT: assembles the ATRANS overlay tree ROOT from the
# Buildroot output BR (packages in BR/target, toolchain in BR/host) and the
# extras tree EX, checks every program against the ATRANS contract, strips
# them, and writes ROOT.tar.gz, the on-board sysroot tarball and the reports
# atrans-check.txt and atrans-sizes.txt next to ROOT.
# Runs in the container.
set -euo pipefail
BR=$1 EX=$2 ROOT=$3
OUT=$(dirname "$ROOT")
TGT=$BR/target
export PATH=$BR/host/bin:$PATH
rm -rf "$ROOT"
mkdir -p "$ROOT"/usr/bin "$ROOT"/usr/sbin "$ROOT"/usr/share "$ROOT"/etc/init.d

# Buildroot packages: every ELF executable under bin/sbin, with the symlinks
# that point at them (dropbearmulti's applets, ...)
for d in bin sbin usr/bin usr/sbin; do
  [ -d "$TGT/$d" ] || continue
  for f in "$TGT/$d"/*; do
    [ -e "$f" ] || continue
    if [ -L "$f" ]; then
      cp -P "$f" "$ROOT/usr/${d#usr/}/"
    elif head -c4 "$f" | grep -q ELF; then
      cp "$f" "$ROOT/usr/${d#usr/}/"
    fi
  done
done
# ncurses' config scripts are host tools; its terminfo compilers and the
# lesskey compiler are not needed on the board (each is ~100-190 KB static)
rm -f "$ROOT"/usr/bin/*-config "$ROOT"/usr/bin/*config6
rm -f "$ROOT"/usr/bin/{tic,infocmp,toe,tabs,captoinfo,infotocap,lesskey}
# dangling links (to programs not taken, e.g. busybox's) go
find "$ROOT" -xtype l -delete
cp -a "$TGT/usr/share/terminfo" "$ROOT/usr/share/"
# lua's modules directory, tmux and nano data if any
for d in lua nano; do [ -d "$TGT/usr/share/$d" ] && cp -a "$TGT/usr/share/$d" "$ROOT/usr/share/"; done
# SSH: Buildroot's S50dropbear, host keys in /home/dropbear so they last
# across reboots
install -m 755 /src/buildroot/package/dropbear/S50dropbear "$ROOT/etc/init.d/S50dropbear"
ln -sfn /home/dropbear "$ROOT/etc/dropbear"
mkdir -p "$ROOT/etc/default"
cat > "$ROOT/etc/default/dropbear" <<'D'
# read by /etc/init.d/S50dropbear
mkdir -p -m 700 /home/dropbear
D

# xauth, the ATRANS tests and busybox (build-extras.sh)
cp -a "$EX/usr" "$ROOT/"
# claude-remote: the script and claude-guest-mcp (Rust, built on the host)
install -m 755 /native/claude-remote/claude-remote "$ROOT/usr/bin/claude-remote"
install -m 755 /out/atrans-cargo/thumbv7m-none-eabi/release/claude-guest-mcp "$ROOT/usr/bin/claude-guest-mcp"
# crystalx-web: WASM client assets built on the host (atrans/run-build.sh)
# and init script starting the server on port 8080 at boot
if [ -f /out/crystalx-web/crystalx.wasm.gz ]; then
  mkdir -p "$ROOT/usr/share/crystalx"
  install -m 644 /out/crystalx-web/index.html /out/crystalx-web/app.js /out/crystalx-web/crystalx.wasm.gz "$ROOT/usr/share/crystalx/"
  cat > "$ROOT/etc/init.d/S55crystalx" <<'S'
#!/bin/sh
PID=/var/run/crystalx-web.pid
PORT=8080
DIR=/usr/share/crystalx
[ -r /etc/default/crystalx ] && . /etc/default/crystalx
case "$1" in
start)
  [ -x /usr/sbin/crystalx-web ] && [ -f "$DIR/index.html" ] || exit 0
  if [ -f "$PID" ] && kill -0 "$(cat "$PID")" 2>/dev/null; then
    exit 0
  fi
  HOME=/root /usr/sbin/crystalx-web -d "$DIR" -p "$PORT" </dev/null >/dev/null 2>&1 &
  echo $! > "$PID"
  echo "crystalx-web: http://$(hostname).local:$PORT/"
  ;;
stop)
  [ -f "$PID" ] && kill "$(cat "$PID")" 2>/dev/null
  rm -f "$PID"
  ;;
restart)
  "$0" stop; sleep 1; "$0" start
  ;;
esac
S
  chmod 755 "$ROOT/etc/init.d/S55crystalx"
else
  echo "install-root: no /out/crystalx-web/crystalx.wasm.gz (atrans/run-build.sh)" >&2
  exit 1
fi

# the builder's umask shows through (terminfo 0600, some programs 0700):
# everything readable by all, directories and executables searchable
chmod -R u+rwX,go+rX,go-w "$ROOT"

# the contract check runs on the unstripped files
find "$ROOT" -type f | sort | xargs python3 /native/atrans/check-atrans.py > "$OUT/atrans-check.txt" || {
  grep FAIL "$OUT/atrans-check.txt" >&2; echo "check-atrans: failures, see $OUT/atrans-check.txt" >&2; exit 1;
}
cat "$OUT/atrans-check.txt"
find "$ROOT" -type f -exec sh -c 'head -c4 "$1" | grep -q ELF' _ {} \; -print | xargs atrans-strip
find "$ROOT" -type f -exec sh -c 'head -c4 "$1" | grep -q ELF' _ {} \; -print | sort | xargs ls -l |
  awk '{printf "%8d  %s\n", $5, $9}' | sed "s|$ROOT||" > "$OUT/atrans-sizes.txt"

# the on-board sysroot for cc (tcc) at /usr/lib/atrans (make-sysroot.sh)
SR=$ROOT/usr/lib/atrans
/native/atrans/make-sysroot.sh "$BR" "$SR"

tar -C "$ROOT" --owner=0 --group=0 -czf "$OUT/atrans-root.tar.gz" .
tar -C "$SR" --owner=0 --group=0 -czf "$OUT/atrans-sysroot.tar.gz" .
du -sh "$ROOT" "$SR" "$OUT/atrans-root.tar.gz" "$OUT/atrans-sysroot.tar.gz"
