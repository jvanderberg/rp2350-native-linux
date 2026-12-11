#!/bin/sh
# offset processes swapped out and back (at other addresses) while they run
cd /mnt/sd/ofs/ofs
N=${1:-100}
cat /proc/swaps
grep offset /proc/atrans
./movetest -n 3000 -u 500 -f 2 > /tmp/s1.log 2>&1 & p1=$!
./movetest -n 3000 -u 100 -k 96 > /tmp/s2.log 2>&1 & p2=$!
./lua -e 'local s=0 for r=1,40 do local t={} for i=1,3000 do t[i]={i,tostring(i)} end table.sort(t,function(a,b) return a[2]<b[2] end) for i=1,#t do s=s+t[i][1]*i end end print("lua", s)' > /tmp/s3.log 2>&1 & p3=$!
i=0; ok=0
while [ $i -lt $N ]; do
  i=$((i+1))
  for p in $p1 $p2 $p3; do kill -STOP $p 2>/dev/null; usleep 20000; echo out $p > /proc/atrans-swap 2>/dev/null && ok=$((ok+1)); done; usleep 300000; echo 2 > /sys/module/rp2350_atrans/parameters/shake; kill -CONT $p1 $p2 $p3 2>/dev/null
  echo 2 > /sys/module/rp2350_atrans/parameters/shake
  usleep 50000
done
echo "swap-outs requested ok: $ok"
wait
cat /tmp/s1.log /tmp/s2.log /tmp/s3.log
grep offset /proc/atrans
grep -E "^(outs|ins|swap)" /proc/atrans-swap | head -5
dmesg | grep -i "segfault\|oops\|bug\|ofs" | tail
