#!/usr/bin/env python3
"""bench-compile.py: the cost of one rsc compile, by phase (bench-compile.sh).

    bench-compile.py map NM RSC > MAP     (host) each function's address
                                          range, category and name
    bench-compile.py attr MAP < TRACE     (container) a qemu-arm -singlestep
                                          -d exec trace: instructions by
                                          category, by std.rmeta section,
                                          and the top functions

Categories, by the function's module: parse, sema (sema and ir), borrowck,
codegen, driver, rmeta-tables (meta: std.rmeta's import and the LEB
reader), rmeta-sema (sema::stdmeta: the sema section's import) and
rmeta-bodies (meta::body: the generic bodies, on demand). Shared code
(core, alloc, the heap, Tcx, the interner, syscalls) is charged to the
last categorised function that ran before it: its caller, most often.

std.rmeta's sections: each entry to Rmeta::section starts the next of
Rmeta::import's reads (strings, files, closures, tys, adts, adt_regions,
fns, data, lang), then the sema section's, and the rest of the compile.
"""
import bisect
import collections
import re
import subprocess
import sys

SEGS = ["before", "strings", "files", "closures", "tys", "adts", "adt_regions", "fns", "data", "lang", "sema+rest"]
# Rmeta::section, whatever Rmeta is generic over (Owned once, now
# Box<dyn Pread>): a name in the map, its spaces as `_`.
SECTION = re.compile(r"rsc::meta::rmeta::Rmeta<[^|]*>>::section(?:\||$)")


def category(n):
    n = n.lstrip("<")
    if n.startswith("rsc::meta::body"):
        return "rmeta-bodies"
    if n.startswith("rsc::meta"):
        return "rmeta-tables"
    if n.startswith("rsc::sema::stdmeta"):
        return "rmeta-sema"
    if n.startswith(("rsc::sema", "rsc::ir")):
        return "sema"
    if n.startswith("rsc::syntax::intern"):
        return "-"
    if n.startswith("rsc::syntax"):
        return "parse"
    if n.startswith("rsc::borrowck"):
        return "borrowck"
    if n.startswith("rsc::codegen"):
        return "codegen"
    if n.startswith(("rsc::driver", "rsc::main")):
        return "driver"
    return "-"


def cmd_map(nm, exe):
    out = subprocess.run([nm, "-C", "-S", "--defined-only", exe], capture_output=True, text=True, check=True).stdout
    by = {}
    for line in out.splitlines():
        p = line.split(" ", 3)
        if len(p) < 4 or p[2] not in "tT":
            continue
        a, s = int(p[0], 16) & ~1, int(p[1], 16)
        by.setdefault(a, []).append((a + s, category(p[3]), p[3].replace(" ", "_")))
    for a in sorted(by):
        xs = by[a]
        cs = {c for _, c, _ in xs}
        # identical code folding: one address, several names
        c = cs.pop() if len(cs) == 1 else "-"
        print("%d %d %s %s" % (a, max(e for e, _, _ in xs), c, "|".join(n for _, _, n in xs)[:300]))


def cmd_attr(mp):
    rows = [l.rstrip("\n").split(" ", 3) for l in open(mp)]
    starts = [int(r[0]) for r in rows]
    ends = [int(r[1]) for r in rows]
    cats = [r[2] for r in rows]
    names = [r[3] for r in rows]
    mark = next((r[0] for r in rows if SECTION.search(r[3])), None)
    mark = "%08x" % int(mark) if mark else None
    cache = {}
    bycat = collections.Counter()
    byseg = collections.Counter()
    byfn = collections.Counter()
    cur, seg, total = "driver", 0, 0
    for line in sys.stdin:
        if not line.startswith("Trace"):
            continue
        pc = line.split()[3].split("/")[1]
        i = cache.get(pc)
        if i is None:
            a = int(pc, 16)
            i = bisect.bisect_right(starts, a) - 1
            if i < 0 or a >= ends[i]:
                i = -1
            cache[pc] = i
        total += 1
        if pc == mark and seg < len(SEGS) - 1:
            seg += 1
        c = cats[i] if i >= 0 else "-"
        if c != "-":
            cur = c
        bycat[cur] += 1
        byseg[(seg, cur)] += 1
        byfn[(cur, names[i] if i >= 0 else "?")] += 1
    print("instructions %d" % total)
    for c, n in bycat.most_common():
        print("  %-13s %11d %5.1f%%" % (c, n, 100.0 * n / max(total, 1)))
    load = sum(n for (sg, c), n in byseg.items() if c.startswith("rmeta") and 1 <= sg < len(SEGS) - 1)
    print("std.rmeta tables, by section (%d in all):" % load)
    for sg in range(1, len(SEGS) - 1):
        n = sum(v for (s, c), v in byseg.items() if s == sg and c.startswith("rmeta"))
        if n:
            print("  %-13s %11d" % (SEGS[sg], n))
    last = len(SEGS) - 1
    for c in ("rmeta-tables", "rmeta-sema", "rmeta-bodies"):
        n = byseg.get((last, c), 0)
        if n:
            print("  then %-13s %8d   (the sema section; bodies on demand)" % (c, n))
    print("top functions:")
    for (c, f), n in byfn.most_common(25):
        print("  %-13s %10d %s" % (c, n, f[:110]))


def main(argv):
    if len(argv) == 4 and argv[1] == "map":
        cmd_map(argv[2], argv[3])
    elif len(argv) == 3 and argv[1] == "attr":
        cmd_attr(argv[2])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv)
