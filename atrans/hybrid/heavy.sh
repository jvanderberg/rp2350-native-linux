#!/bin/sh
# Optional full-image test. Keep compiler outputs and X sockets in RAM.
set -eu
# /run is only 256 KiB. XMaze's object and ELF together exceed that.
work=$(mktemp -d /tmp/hybrid.XXXXXX)
server=
client=
cleanup() {
    if [ -n "$client" ]; then kill "$client" 2>/dev/null || true; fi
    if [ -n "$server" ]; then kill "$server" 2>/dev/null || true; fi
    rm -rf "$work"
}
trap cleanup EXIT
cd "$work"
src=/usr/share/hybrid
export TMPDIR="$work"
echo 'v4 compiler start'
hybrid-cc -v
hybrid-cc -o mandel "$src/mandel.c"
./mandel 30 >output
set -- $(cksum output)
test "$1" = 1195226944
echo 'v4 compiler mandel PASS'
rm -f mandel output
hybrid-cc -c "$src/maze/xmaze.c" -o xmaze.o
echo "v4 compiler xmaze object $(wc -c <xmaze.o) bytes"
hybrid-cc -o xmaze xmaze.o
test -s xmaze
echo "v4 compiler xmaze linked $(wc -c <xmaze) bytes"
rm -f xmaze.o
export DISPLAY=:15
mkfifo control
exec 3<>control
crystalx "$DISPLAY" --depth 4 <control 3>&- >server.log 2>&1 &
server=$!
sleep 1
kill -0 "$server"
echo 'v3 compiler output start'
timeout 60 ./xmaze -b 30
echo 'v3 compiler output PASS'
rm -f xmaze
echo 'v4 xmaze start'
timeout 60 hybrid-xmaze -b 30
echo 'v4 xmaze PASS'
hybrid-xpulse &
client=$!
sleep 4
kill -0 "$client"
echo list >&3
echo mem >&3
sleep 1
cat server.log
grep -q ' mapped .*pulse' server.log
echo 'v4 xpulse PASS'
kill "$client" 2>/dev/null || true
wait "$client" || true
client=
echo quit >&3
wait "$server"
server=
grep '^hybrid ' /proc/atrans
echo 'v4 heavy complete'
