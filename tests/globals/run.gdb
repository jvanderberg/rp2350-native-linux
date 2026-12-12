set pagination off
set confirm off
target extended-remote localhost:1337
load
set $pc = _entry_point
hbreak done
continue
p results
detach
quit
