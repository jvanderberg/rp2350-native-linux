#!/bin/sh
# offset-process move stress: pointer-heavy programs while the pool shakes
cd /mnt/sd/ofs/ofs
N=${1:-200}
grep offset /proc/atrans
./movetest -n 4000 -u 0 -f 4 > /tmp/m1.log 2>&1 &
./movetest -n 4000 -u 200 -k 64 > /tmp/m2.log 2>&1 &
./lua -e 'local s=0 for r=1,40 do local t={} for i=1,3000 do t[i]={i,tostring(i)} end table.sort(t,function(a,b) return a[2]<b[2] end) for i=1,#t do s=s+t[i][1]*i end end print("lua", s)' > /tmp/l.log 2>&1 &
./coremark > /tmp/c.log 2>&1 &
./busybox sh -c 'i=0; while [ $i -lt 300 ]; do i=$((i+1)); echo $i; done | ./busybox md5sum' > /tmp/b.log 2>&1 &
i=0; while [ $i -lt $N ]; do echo 2 > /sys/module/rp2350_atrans/parameters/shake; i=$((i+1)); usleep 20000 2>/dev/null || sleep 0; done
wait
cat /tmp/m1.log /tmp/m2.log /tmp/l.log /tmp/b.log; grep -E "Iterations/Sec|Correct|Errors" /tmp/c.log
grep offset /proc/atrans; cat /sys/module/rp2350_atrans/parameters/shake
dmesg | grep -i "segfault\|oops\|bug" | tail
