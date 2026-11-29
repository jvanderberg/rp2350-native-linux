#!/usr/bin/env python3
"""counts.py DOC: the checklist's per-area counts table (docs/rsc-coverage.md 1.3), from section 1.4's tables."""
import re
import sys

t = open(sys.argv[1]).read()
sec = t.split("### 1.4 The items")[1].split("\n## 2. ")[0]
area = None
c, order = {}, []
for line in sec.splitlines():
    m = re.match(r"#### (\d+)\. (.*) \(`(\w+)/`\)", line)
    if m:
        area = m.group(3)
        order.append((m.group(1), m.group(2), area))
        c[area] = [0] * 5
        continue
    m = re.match(r"\| (\w+) \| (\d) \|", line)
    if m and area:
        c[area][0] += 1
        c[area][int(m.group(2))] += 1
tot = [0] * 5
print("| # | Area | Items | Rank 1 | Rank 2 | Rank 3 | Rank 4 |")
print("|---|---|---|---|---|---|---|")
for n, name, a in order:
    v = c[a]
    tot = [x + y for x, y in zip(tot, v)]
    print("| %s | %s | %d | %d | %d | %d | %d |" % (n, name, *v))
print("| | **Total** | **%d** | **%d** | **%d** | **%d** | **%d** |" % tuple(tot))
