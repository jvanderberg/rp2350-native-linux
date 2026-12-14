#!/usr/bin/env python3
"""Find the unsupported overhangs in STLs exported in print orientation.

A facet is an overhang when it faces down more steeply than LIMIT degrees
from vertical and is not on the bed. Flagged facets are grouped into
connected regions; each region is reported with its size and position, and
classed as:
  bridge  - flat ceiling no wider than BRIDGE mm (prints fine as a bridge)
  hole    - small ceiling of a horizontal hole (prints fine up to HOLE mm)
  OVERHANG - everything else: needs support or a redesign
Usage: tools/overhang.py file.stl [...]   (exit status 1 if any OVERHANG)
"""
import math
import struct
import sys

LIMIT = 45.5     # degrees from vertical a down-facing surface may lean
BRIDGE = 10.0    # mm: flat ceilings this narrow bridge cleanly
HOLE = 8.0       # mm: horizontal holes this small print without support


def read_stl(path):
    data = open(path, "rb").read()
    tris = []
    if data[:5] == b"solid" and b"facet" in data[:400]:
        v = []
        for line in data.decode().splitlines():
            line = line.strip()
            if line.startswith("vertex"):
                v.append(tuple(float(x) for x in line.split()[1:]))
                if len(v) == 3:
                    tris.append(v)
                    v = []
    else:
        n = struct.unpack("<I", data[80:84])[0]
        for i in range(n):
            f = struct.unpack("<12f", data[84 + 50 * i: 84 + 50 * i + 48])
            tris.append([f[3:6], f[6:9], f[9:12]])
    return tris


def normal(t):
    a, b, c = t
    u = [b[i] - a[i] for i in range(3)]
    w = [c[i] - a[i] for i in range(3)]
    n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]]
    l = math.sqrt(sum(x * x for x in n))
    return [x / l for x in n] if l else [0, 0, 0], l / 2


def analyse(path):
    tris = read_stl(path)
    z0 = min(p[2] for t in tris for p in t)
    lim = -math.sin(math.radians(LIMIT))   # a face leaning t from vertical has n_z = -sin(t)
    flagged = []
    for t in tris:
        n, area = normal(t)
        if n[2] < lim and max(p[2] for p in t) - z0 > 0.05:
            flagged.append((t, n, area))
    # group by shared vertices
    key = lambda p: (round(p[0], 3), round(p[1], 3), round(p[2], 3))
    parent = list(range(len(flagged)))
    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    owner = {}
    for i, (t, _, _) in enumerate(flagged):
        for p in t:
            k = key(p)
            if k in owner:
                parent[find(i)] = find(owner[k])
            else:
                owner[k] = i
    groups = {}
    for i in range(len(flagged)):
        groups.setdefault(find(i), []).append(flagged[i])
    out = []
    for g in groups.values():
        pts = [p for t, _, _ in g for p in t]
        lo = [min(p[i] for p in pts) for i in range(3)]
        hi = [max(p[i] for p in pts) for i in range(3)]
        size = [hi[i] - lo[i] for i in range(3)]
        area = sum(a for _, _, a in g)
        flat = all(n[2] < -0.999 for _, n, _ in g)
        # bridge span: the narrower of the bounding box and ~2x the mean width
        # (4 x area / perimeter), so a row of letters counts as its strokes
        edges = {}
        for t, _, _ in g:
            for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
                e = tuple(sorted((key(a), key(b))))
                edges[e] = edges.get(e, 0) + 1
        perim = sum(math.dist(a, b) for (a, b), c in edges.items() if c == 1)
        span = min(size[0], size[1], 4 * area / perim if perim else 1e9)
        if flat and span <= BRIDGE:
            kind = "bridge"
        elif not flat and max(size[0], size[1]) <= HOLE and size[2] <= HOLE / 2:
            kind = "hole"
        else:
            kind = "OVERHANG"
        out.append((kind, area, lo, size, z0))
    return out


def main():
    bad = 0
    for path in [a for a in sys.argv[1:] if not a.startswith("-")]:
        res = analyse(path)
        hard = [r for r in res if r[0] == "OVERHANG"]
        bad |= bool(hard)
        print(f"{path}: {len(hard)} overhang(s), {sum(r[0] == 'bridge' for r in res)} bridge(s), "
              f"{sum(r[0] == 'hole' for r in res)} small hole(s)")
        for kind, area, lo, size, z0 in sorted(res, key=lambda r: (r[0] != "OVERHANG", -r[1])):
            if kind == "OVERHANG" or "-v" in sys.argv:
                print(f"   {kind:8s} {area:7.1f} mm2  at x{lo[0]:7.1f} y{lo[1]:7.1f} z{lo[2] - z0:6.1f}"
                      f"  size {size[0]:5.1f} x {size[1]:5.1f} x {size[2]:5.1f}")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
