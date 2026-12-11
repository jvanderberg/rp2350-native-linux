# offset vs plain under load: K copies of a job at once (whole batch timed),
# and pipe latency with K compute jobs in the background
cd /mnt/sd/ofs
for v in ref ofs; do
  B=$PWD/$v/busybox
  echo "== $v"
  for K in 1 2 4 8; do
    echo -n "ash_loop x$K  "; ./tmr 3 $B sh -c "for j in \$(seq $K); do $B sh -c 'i=0; while [ \$i -lt 1000 ]; do i=\$((i+1)); done' & done; wait"
    echo -n "pipeline x$K  "; ./tmr 3 $B sh -c "for j in \$(seq $K); do $B sh -c '$B seq 2000 | $B sed s/0/X/g | $B grep X | $B wc -l >/dev/null' & done; wait"
    echo -n "lua_table x$K "; ./tmr 3 $B sh -c "for j in \$(seq $K); do $v/lua /tmp/b2.lua & done; wait"
  done
  for K in 0 2 4; do
    for j in $(seq $K); do $B sh -c 'while :; do :; done' & done
    sleep 1
    echo -n "pipe_rtt with $K spinners: "; $v/perfbench 2>&1 | grep pipe_rtt
    kill $(jobs -p) 2>/dev/null; wait 2>/dev/null
  done
done
grep offset /proc/atrans
