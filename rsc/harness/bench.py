#!/usr/bin/env python3
"""bench.py DIR NAME...: bench.sh's report from a run directory.

Per program and compiler (rsc, rustc -Oz, tcc): the text of the program's
own object file, the instructions executed in its own functions (those the
object defines, found by name in the executable's symbol table) and in all,
and whether the output matches rustc's. Writes DIR/report.md and prints it.
NM (default arm-none-eabi-nm, or llvm-nm) reads the symbols.
"""
import os
import shutil
import subprocess
import sys

NM = os.environ.get("NM") or shutil.which("arm-none-eabi-nm") or shutil.which("llvm-nm") or "nm"


def nm(path):
    """(name, address, size, type) of the defined symbols with a size."""
    out = subprocess.run([NM, "-S", "--defined-only", path], capture_output=True, text=True).stdout
    syms = []
    for line in out.splitlines():
        p = line.split(None, 3)
        if len(p) == 4:
            syms.append((p[3], int(p[0], 16), int(p[1], 16), p[2]))
    return syms


def text_bytes(obj):
    """The object's code: its functions' sizes."""
    return sum(s for _, _, s, t in nm(obj) if t in "tT")


def hist(path):
    h = {}
    with open(path) as f:
        for line in f:
            pc, n = line.split()
            h[int(pc, 16)] = h.get(int(pc, 16), 0) + int(n)
    return h


def measure(d, comp, name):
    obj, exe = os.path.join(d, comp, name + ".o"), os.path.join(d, comp, name)
    if not (os.path.exists(obj) and os.path.exists(exe + ".hist")):
        return None
    own = {n for n, _, s, t in nm(obj) if t in "tT"}
    ranges = sorted((a & ~1, a + s, n) for n, a, s, t in nm(exe) if t in "tT" and n in own)
    h = hist(exe + ".hist")
    total = sum(h.values())
    per = {}
    for pc, n in h.items():
        for lo, hi, fn in ranges:
            if lo <= pc < hi:
                per[fn] = per.get(fn, 0) + n
                break
    out = open(exe + ".stdout").read() if os.path.exists(exe + ".stdout") else ""
    status = open(exe + ".status").read().strip() if os.path.exists(exe + ".status") else "?"
    return {"text": text_bytes(obj), "own": sum(per.values()), "total": total, "per": per, "out": out, "status": status}


def ratio(a, b):
    return "%.2f" % (a / b) if a and b else "-"


def main():
    d, names = sys.argv[1], sys.argv[2:]
    rows = []
    lines = [
        "| program | text rsc | text rustc -Oz | text tcc | rsc/rustc | insns rsc | insns rustc | insns tcc | rsc/rustc | output |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---|",
    ]
    hot = []
    for n in names:
        m = {c: measure(d, c, n) for c in ("rsc", "rustc", "tcc")}
        r, o, t = m["rsc"], m["rustc"], m["tcc"]
        ok = []
        for c in ("rsc", "tcc"):
            if m[c] and o:
                ok.append(c + (" ok" if m[c]["out"] == o["out"] and m[c]["status"] == o["status"] else " DIFFERS"))
        g = lambda x, k: str(x[k]) if x else "-"
        lines.append("| %s | %s | %s | %s | %s | %s | %s | %s | %s | %s |" % (
            n, g(r, "text"), g(o, "text"), g(t, "text"), ratio(r and r["text"], o and o["text"]),
            g(r, "own"), g(o, "own"), g(t, "own"), ratio(r and r["own"], o and o["own"]), ", ".join(ok)))
        rows.append((n, m))
        for c in ("rsc", "rustc", "tcc"):
            if m[c]:
                top = sorted(m[c]["per"].items(), key=lambda kv: -kv[1])[:4]
                hot.append("- %s %s (all %d): %s" % (n, c, m[c]["total"], ", ".join("%s %d" % kv for kv in top)))
    lines.append("")
    lines.append("text: the bytes of the program's own functions (its object file's); insns: the")
    lines.append("instructions executed in them (qemu-arm -singlestep), not counting libc, std or librsrt.")
    lines.append("")
    lines.append("Hottest own functions (instructions):")
    lines.extend(hot)
    rep = "\n".join(lines) + "\n"
    open(os.path.join(d, "report.md"), "w").write(rep)
    sys.stdout.write(rep)


main()
