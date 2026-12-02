#!/usr/bin/env python3
"""memtrace.py STRACE.log: peak heap of a process from qemu-arm -strace
output: brk growth past the first brk plus live anonymous mmap2 bytes."""
import re
import sys

brk0 = brk = None
maps = {}
peak = 0
for line in open(sys.argv[1], errors="replace"):
    m = re.search(r"\bbrk\((0x[0-9a-f]+|NULL)\) = (0x[0-9a-f]+)", line)
    if m:
        v = int(m.group(2), 16)
        if brk0 is None:
            brk0 = v
        brk = v
    m = re.search(r"\bmmap2?\(\w+,(\d+),[^)]*MAP_ANON[^)]*\) = (0x[0-9a-f]+)", line)
    if m:
        maps[int(m.group(2), 16)] = int(m.group(1))
    m = re.search(r"\bmunmap\((0x[0-9a-f]+),(\d+)\) = 0", line)
    if m:
        a, n = int(m.group(1), 16), int(m.group(2))
        if a in maps:
            if maps[a] <= n:
                del maps[a]
            else:
                maps[a + n] = maps.pop(a) - n
    cur = (brk - brk0 if brk is not None else 0) + sum(maps.values())
    peak = max(peak, cur)
print("peak heap %d KiB" % (peak // 1024))
