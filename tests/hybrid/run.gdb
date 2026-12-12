set print repeats 0
set pagination off
set confirm off
target extended-remote localhost:1337
load
set $pc = _entry_point
hbreak done
continue
p results
if results.error || results.stage != 8 || results.guards != 3 || results.checks != 41824
    detach
    quit 1
end
detach
quit 0
