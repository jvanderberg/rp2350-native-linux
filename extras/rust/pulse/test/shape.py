#!/usr/bin/env python3
"""shape.py A.txt B.txt: compare two drive.py snapshot files by layout only,
for runs on live /proc whose numbers differ: digits become #, graph and
meter glyphs are dropped, colour runs are dropped, and the process rows
(different processes, sorted by changing CPU use) are reduced to their
column structure. Prints the differing lines, or "same layout"."""
import re, sys

def shape(path):
    out = []
    for line in open(path, encoding="utf-8"):
        if not line.startswith("|") and not line.startswith("==="):
            continue  # colour runs
        line = re.sub(r"[0-9]", "#", line)
        line = re.sub(r"[⠀-⣿▀-▟]", "", line)
        line = re.sub(r"#[#.]*[BKMGT]?", "#", line)   # numbers of any width
        line = re.sub(r" +", " ", line)
        # process rows: keep only that the row has the PID/state/thread columns
        line = re.sub(r"│ +# \S.*? [SRDIZTW] +# .*│\|$", "│ <proc row> │|", line)
        out.append(line)
    return out

a, b = shape(sys.argv[1]), shape(sys.argv[2])
# a process row against an empty one: the two runs saw different numbers
# of processes
blank = re.compile("\u2502 <proc row> \u2502\\|$|\u2502 \u2502\\|$")
diffs = [(i, x, y) for i, (x, y) in enumerate(zip(a, b))
         if x != y and not (blank.search(x) and blank.search(y)
                            and x[:x.rindex("\u2502\u2502")] == y[:y.rindex("\u2502\u2502")])]
for i, x, y in diffs[:40]:
    print("%5d < %s%5d > %s" % (i, x, i, y), end="")
print("same layout" if not diffs and len(a) == len(b) else "%d lines differ (%d vs %d lines)" % (len(diffs), len(a), len(b)))
