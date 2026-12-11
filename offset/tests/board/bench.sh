cd /mnt/sd/ofs
cat > /tmp/b1.lua <<'L'
local s=0.0; for i=1,50000 do s=s+(i*0.5)/(i+1.0) end
L
cat > /tmp/b2.lua <<'L'
local t={} for i=1,5000 do t[i]=tostring((i*7919)%5000) end
table.sort(t) local n=0 for k,v in ipairs(t) do n=n+#v end
local m={} for i=1,5000 do m["k"..i]={i,i*2} end local x=0 for k,v in pairs(m) do x=x+v[2] end
L
for v in ref ofs; do
  B=$PWD/$v/busybox
  echo "== $v"
  echo -n "ash_loop  "; ./tmr 5 $B sh -c 'i=0; while [ $i -lt 2000 ]; do i=$((i+1)); done'
  echo -n "pipeline  "; ./tmr 5 $B sh -c 'seq 3000 | sed s/0/X/g | grep X | wc -l >/dev/null'
  echo -n "md5sum    "; ./tmr 5 $B sh -c 'dd if=/dev/zero bs=64k count=8 2>/dev/null | md5sum >/dev/null'
  echo -n "sort      "; ./tmr 5 $B sh -c 'seq 4000 | sort -r | sort -n | tail -1 >/dev/null'
  echo -n "awk       "; ./tmr 5 $B awk 'BEGIN{for(i=0;i<20000;i++){a[i%97]+=i}; s=0; for(k in a) s+=a[k]}'
  echo -n "lua_comp  "; ./tmr 5 $v/lua /tmp/b1.lua
  echo -n "lua_table "; ./tmr 3 $v/lua /tmp/b2.lua
  echo -n "exec_true "; ./tmr 20 $B true
done
for v in ref ofs; do echo "== $v perfbench"; ./$v/perfbench 2>&1 | tail -20; done
for v in ref ofs; do echo "== $v coremark"; ./$v/coremark 0x0 0x0 0x66 0 7 1 2000 2>&1 | grep -E "Iterations/Sec|Total time|Correct|Errors|ERROR"; done
