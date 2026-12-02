#!/usr/bin/env python3
"""mkfixtures.py SNAP OUT: proc trees for the scripted tests, from a /proc
snapshot captured on the board (fixtures/board/proc).

Writes OUT/{one,quad}/{cur,b}/proc: cur is the snapshot (with the
additions below), b the same some ticks later. drive.py points
$PULSE_PROC at cur/proc; pulse samples it twice before its first frame,
then drive.py renames b to cur, so the next sample sees CPU time pass.
Counters behind time-based rates (ctxt, intr, net, disk) stay fixed, so
the screens don't depend on timing. (Renames, not symlinks: the board's
SD card is FAT.)

  one   the snapshot's single core, plus a few made-up processes: states
        R, D and Z, a name with ')' in it, and a UTF-8 name that the
        23-byte cut splits inside a character
  quad  the same with four cores in /proc/stat
"""
import os, shutil, sys

snap, out = sys.argv[1], sys.argv[2]

EXTRA = {  # pid: (name, state, utime, stime, threads, rss pages)
    900: ("busy loop", "R", 500, 20, 1, 120),
    901: ("diskwait", "D", 10, 40, 2, 30),
    902: ("zombie", "Z", 0, 0, 1, 0),
    903: ("a) b", "S", 7, 3, 3, 64),
    904: ("café ☕ ünïcödé-wörker", "S", 70, 10, 4, 200),
}
# per-sample CPU time each process gains (user, system ticks)
GAIN = {900: (30, 2), 901: (0, 4), 903: (1, 0), 904: (6, 2), 99: (1, 1), 797: (2, 1), 1: (0, 1)}
CPU_GAIN = (40, 0, 25, 30, 5, 0, 0, 0)  # user nice system idle iowait irq softirq steal
QUAD_SPLIT = ((1, 1), (3, 2), (1, 5), (2, 3))  # per-core scale of cpu0's line
QUAD_GAIN = ((40, 0, 25, 30, 5, 0, 0, 0), (90, 0, 8, 2, 0, 0, 0, 0),
             (0, 0, 1, 99, 0, 0, 0, 0), (20, 0, 20, 50, 5, 3, 2, 0))


def stat_line(pid, name, st, ut, stt, thr, rss):
    f = [str(pid), "(" + name + ")", st, "1", str(pid), str(pid), "0", "-1", "4194560",
         "10", "0", "0", "0", str(ut), str(stt), "0", "0", "20", "0", str(thr), "0",
         "500", "1048576", str(rss)] + ["0"] * 28
    return " ".join(f) + "\n"


def add(vals, gain, k):
    return [v + g * k for v, g in zip(vals, gain)]


def make(dst, quad, k):
    shutil.copytree(snap, dst)
    with open(os.path.join(snap, "stat")) as f:
        lines = f.read().split("\n")
    res = []
    for l in lines:
        if l.startswith("cpu0 "):
            base = [int(x) for x in l.split()[1:]]
            if quad:
                tot = [0] * len(base)
                cores = []
                for i, (a, b) in enumerate(QUAD_SPLIT):
                    v = add([x * a // b for x in base], QUAD_GAIN[i] + (0,) * 2, k)
                    cores.append("cpu%d " % i + " ".join(map(str, v)))
                    tot = [t + x for t, x in zip(tot, v)]
                res[-1] = "cpu  " + " ".join(map(str, tot))
                res += cores
            else:
                v = add(base, CPU_GAIN + (0,) * 2, k)
                res[-1] = "cpu  " + " ".join(map(str, v))
                res.append("cpu0 " + " ".join(map(str, v)))
        else:
            res.append(l)
    with open(os.path.join(dst, "stat"), "w") as f:
        f.write("\n".join(res))
    for pid, (name, st, ut, stt, thr, rss) in EXTRA.items():
        os.makedirs(os.path.join(dst, str(pid)))
        with open(os.path.join(dst, str(pid), "stat"), "wb") as f:
            f.write(stat_line(pid, name, st, ut, stt, thr, rss).encode())
    for pid, (gu, gs) in GAIN.items():
        p = os.path.join(dst, str(pid), "stat")
        with open(p, "rb") as f:
            b = f.read()
        rp = b.rindex(b")")
        flds = b[rp + 2:].split(b" ")
        flds[11] = str(int(flds[11]) + gu * k).encode()
        flds[12] = str(int(flds[12]) + gs * k).encode()
        with open(p, "wb") as f:
            f.write(b[:rp + 2] + b" ".join(flds))


if os.path.exists(out):
    shutil.rmtree(out)
for kind in ("one", "quad"):
    for k, tag in enumerate(("cur", "b")):
        make(os.path.join(out, kind, tag, "proc"), kind == "quad", k)
