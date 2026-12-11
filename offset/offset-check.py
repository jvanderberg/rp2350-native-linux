#!/usr/bin/env python3
"""Check an offset binary's absolute registers against the kernel's walk
(ofs_decode in rp2350-atrans.c, ported here on the instruction bytes).

A forward dataflow over each function (relative at entries and after
calls; add rX, r9 makes X absolute, sub.w rX, rX, r9 or any write makes it
relative; joins at branch targets take the union) and a backward liveness
say which registers are absolute and live before each instruction. Then
from every instruction the walk runs. Reports
  MISS  absolute and live, the walk doesn't find it (a move breaks it)
  FP    the walk finds a register the dataflow says is relative (a move
        would corrupt it)
usage: offset-check.py ELF offset-rewrite.py [objdump]  (in the build container)
"""
import importlib.util
import re
import subprocess
import sys
import collections

spec = importlib.util.spec_from_file_location("rw", sys.argv[2])
rw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rw)
OBJDUMP = sys.argv[3] if len(sys.argv) > 3 else "arm-atrans-linux-musleabi-objdump"

BUDGET, STACK, SEEN, ALL = 512, 16, 32, 0x5dff


def sext(v, bits):
    v &= (1 << bits) - 1
    return v - (1 << bits) if v >> (bits - 1) else v


def walk(H, pc, it0=0):
    """ofs_decode: H maps address -> halfword, it0 the instructions left
    in an IT block at pc. (found, failed)"""
    stack = [(pc, ALL)]
    seen = []
    found = 0
    budget = BUDGET

    def visit(p, op):
        for e in seen:
            if e[0] == p:
                o = op & ~e[1]
                e[1] |= op
                return o
        if len(seen) < SEEN:
            seen.append([p, op])
        return op

    while stack:
        p, op = stack.pop()
        op = visit(p, op & ~found)
        itn, it0 = it0, 0
        while op:
            ia = p
            if p not in H:
                return found, "nocode"
            a = H[p]
            cond = itn > 0
            if itn:
                itn -= 1
            rn = rel = 16
            stop, count, tgt = False, True, None
            if a >= 0xe800:
                if p + 2 not in H:
                    return found, "nocode"
                b = H[p + 2]
                p += 4
                if (a & 0xfe00) == 0xe800:
                    if (a & 0xfff0) == 0xe8d0 and (b & 0xffe0) == 0xf000:
                        stop = True
                    elif not (a & 0x40) and (a & 0x10) and (b & 0x8000):
                        stop = True
                    else:
                        rn = a & 0xf
                elif (a & 0xfe00) == 0xea00:
                    op_, rd = (a >> 5) & 0xf, (b >> 8) & 0xf
                    if not (a & 0x10) and (b & 0x70f0) == 0 and (b & 0xf) == 9:
                        if op_ == 8:
                            rel = rd
                        elif op_ == 13 and rd == (a & 0xf):
                            rn = rd
                elif 0xf000 <= a < 0xf800 and (b & 0x8000):
                    s, j1, j2 = (a >> 10) & 1, (b >> 13) & 1, (b >> 11) & 1
                    if b & 0x4000:
                        stop = True
                    elif b & 0x1000:
                        i1, i2 = int(not (j1 ^ s)), int(not (j2 ^ s))
                        tgt = ia + 4 + sext(s << 24 | i1 << 23 | i2 << 22 | (a & 0x3ff) << 12 | (b & 0x7ff) << 1, 25)
                    elif ((a >> 6) & 0xf) < 14:
                        tgt = ia + 4 + sext(s << 20 | j2 << 19 | j1 << 18 | (a & 0x3f) << 12 | (b & 0x7ff) << 1, 21)
                        cond = True
                    elif a == 0xf3af and b == 0x8000:
                        count = False
                elif (a & 0xfe00) == 0xf800:
                    if (a & 0x10) and (b >> 12) == 15:
                        if ((a >> 5) & 3) == 2:
                            stop = True
                    else:
                        rn = a & 0xf
                elif (a & 0xfbff) in (0xf20f, 0xf2af):
                    rel = (b >> 8) & 0xf
            else:
                p += 2
                if (a & 0xf800) == 0xa000:
                    rel = (a >> 8) & 7
                elif 0x5000 <= a < 0x9000:
                    rn = (a >> 3) & 7
                elif (a & 0xf000) == 0xc000:
                    rn = (a >> 8) & 7
                elif (a & 0xfc00) == 0x4400:
                    op_, rd = (a >> 8) & 3, (a & 7) | ((a >> 4) & 8)
                    if op_ == 3 or (op_ != 1 and rd == 15):
                        stop = True
                    elif op_ == 0 and ((a >> 3) & 0xf) == 9:
                        rel = rd
                elif (a & 0xf000) == 0xd000:
                    if ((a >> 8) & 0xf) >= 14:
                        stop = True
                    else:
                        tgt = ia + 4 + sext((a & 0xff) << 1, 9)
                        cond = True
                elif (a & 0xf800) == 0xe000:
                    tgt = ia + 4 + sext((a & 0x7ff) << 1, 12)
                elif (a & 0xf500) == 0xb100:
                    tgt = ia + 4 + (((a >> 9) & 1) << 6 | ((a >> 3) & 0x1f) << 1)
                    cond = True
                elif (a & 0xff00) in (0xbd00, 0xbe00):
                    stop = True
                elif (a & 0xff00) == 0xbf00:
                    if a & 0xf:
                        m = a & 0xf
                        itn = 4 - ((m & -m).bit_length() - 1)
                        count = False
                    elif a == 0xbf00:
                        count = False
            if count:
                budget -= 1
                if budget < 0:
                    return found, "budget"
            if rn < 16 and op & (1 << rn):
                found |= 1 << rn
            if rn < 16:
                op &= ~(1 << rn)
            if rel < 16:
                op &= ~(1 << rel)
            op &= ~found
            if stop:
                break
            if tgt is not None:
                if not cond:
                    p = tgt
                    op = visit(p, op)
                    continue
                if len(stack) >= STACK:
                    return found, "stack"
                stack.append((tgt, op))
    return found, False


def main():
    dis = subprocess.run([OBJDUMP, "-d", "--no-show-raw-insn" if False else "-d", sys.argv[1]],
                         capture_output=True, text=True).stdout
    H = {}
    ins = []        # (addr, size, mn, ops, func)
    itleft = {}
    itn = 0
    func = None
    entries = set()
    for l in dis.splitlines():
        m = re.match(r"^([0-9a-f]+) <([^>]+)>:", l)
        if m:
            func = m.group(2)
            entries.add(int(m.group(1), 16))
            continue
        m = re.match(r"^\s*([0-9a-f]+):\s+([0-9a-f]{4})(?: ([0-9a-f]{4}))?\s+(\S+)\s*(.*)$", l)
        if m:
            a = int(m.group(1), 16)
            H[a] = int(m.group(2), 16)
            sz = 2
            if m.group(3):
                H[a + 2] = int(m.group(3), 16)
                sz = 4
            mn, ops = m.group(4), m.group(5)
            ops = re.sub(r"\s*@.*$", "", ops)
            itleft[a] = itn
            if re.fullmatch(r"it[te]{0,3}", mn):
                itn = len(mn) - 1
            elif itn:
                itn -= 1
            ins.append((a, sz, mn, ops, func))
            continue
        m = re.match(r"^\s*([0-9a-f]+):\s+([0-9a-f]{8})\s+\.word", l)
        if m:
            a, w = int(m.group(1), 16), int(m.group(2), 16)
            H[a], H[a + 2] = w & 0xffff, w >> 16
    idx = {a: i for i, (a, *_r) in enumerate(ins)}
    import struct, tempfile, os
    tf = tempfile.mktemp()
    subprocess.run([OBJDUMP.replace("objdump", "objcopy"), "--dump-section", ".offset.rel=" + tf,
                    sys.argv[1], tf + ".elf"], check=True)
    os.unlink(tf + ".elf")
    tab = open(tf, "rb").read()
    os.unlink(tf)
    wins = []
    if tab[:4] == b"OFS2":
        _m, nsites, tlo, thi, nwins = struct.unpack_from("<4sIIII", tab, 0)
        off = 20 + 4 * nsites
        for k in range(nwins):
            wins.append(struct.unpack_from("<III", tab, off + 12 * k))
    def in_win(a):
        return any(s0 <= a < e0 for s0, e0, _m in wins)
    n = len(ins)
    items = []
    for a, sz, mn, ops, f in ins:
        if mn.startswith(".") or mn in (".word", ".short"):
            items.append(None)
            continue
        o = rw.split_operands(ops) if ops else []
        items.append({"kind": "insn", "mn": mn, "lo": mn.lower(), "ops": o, "init": False, "text": mn + " " + ops})
    succ, use, dfn, gen, kill = [], [0] * n, [0] * n, [0] * n, [0] * n
    tgen = [0] * n
    for i, it in enumerate(items):
        a = ins[i][0]
        if it is None:
            succ.append(())
            continue
        lo2 = re.sub(r"\.(w|n)$", "", it["lo"])
        o = it["ops"]
        t = None
        mt = re.search(r"\b([0-9a-f]+) <", ins[i][3])
        if mt:
            t = idx.get(int(mt.group(1), 16))
        nxt = (i + 1,) if i + 1 < n else ()
        regs = rw.regs_in(o)
        mcall = re.fullmatch(r"(bl|blx|svc)(" + rw.COND + r")?", lo2)
        mb = re.fullmatch(r"(b|cbz|cbnz)(" + rw.COND + r")?", lo2)
        if mcall:
            succ.append(nxt)
            use[i] = rw.bits(["r0", "r1", "r2", "r3"]) | rw.bits(regs)
            dfn[i] = kill[i] = rw.bits(["r0", "r1", "r2", "r3", "r12", "lr"])
            if lo2.startswith("svc"):
                use[i], dfn[i], kill[i] = ALL, 1, 1
            continue
        if mb:
            c = mb.group(1) != "b" or (mb.group(2) and mb.group(2) != "al")
            tt = (t,) if t is not None else ()
            if not tt:
                use[i] = rw.stop_use(it) | (rw.bits(regs) if mb.group(1) != "b" else 0)
            succ.append((nxt if c else ()) + tt)
            continue
        if rw.is_branch(it) or re.fullmatch(r"(tbb|tbh|bx|udf|bkpt)(" + rw.COND + r")?", lo2):
            use[i] = rw.stop_use(it)
            succ.append(nxt if re.search(rw.COND + r"$", lo2) and lo2 not in ("bx",) and not lo2.startswith("tb") else ())
            if lo2.startswith("tb"):
                use[i] = ALL
            continue
        succ.append(nxt)
        d = {r for r in regs if r in rw.TRACKED and rw.kills(it, r)}
        acc = rw.access(it)
        if acc is not None and acc[1] in ("ldr", "ldm") and not acc[6]:
            d |= set(acc[4])
        use[i] = rw.bits(regs - d)
        dfn[i] = rw.bits(d)
        kill[i] = dfn[i]
        r = [rw.reg(x) for x in o]
        if (lo2 == "adr" or lo2 in ("add", "addw") and len(r) == 3 and r[1] == "pc") and r[0] in rw.TRACKED:
            tgen[i] = 1 << rw.regnum(r[0])
        if lo2 == "add" and ((len(o) == 2 and r[1] == "r9") or (len(o) == 3 and r[2] == "r9")) \
                and r[0] in rw.TRACKED:
            gen[i] = 1 << rw.regnum(r[0])
        if lo2 == "sub" and len(o) == 3 and r[2] == "r9" and r[0] == r[1] and r[0] in rw.TRACKED:
            kill[i] |= 1 << rw.regnum(r[0])
        # any other write of a register
        if o and r[0] in rw.TRACKED and not re.match(r"(str|stm|push|cmp|cmn|tst|teq|b|it)", lo2) \
                and not gen[i] and acc is None and not re.match(r"pop", lo2):
            kill[i] |= 1 << rw.regnum(r[0])
    pred = [[] for _ in range(n)]
    for i in range(n):
        for s in succ[i]:
            pred[s].append(i)
    live = [0] * (n + 1)
    work, inq = list(range(n)), [True] * n
    while work:
        i = work.pop()
        inq[i] = False
        o = 0
        for s in succ[i]:
            o |= live[s]
        v = use[i] | (o & ~dfn[i])
        if v != live[i]:
            live[i] = v
            for p in pred[i]:
                if not inq[p]:
                    inq[p] = True
                    work.append(p)
    absin = [0] * n
    work, inq = list(range(n - 1, -1, -1)), [True] * n
    while work:
        i = work.pop()
        inq[i] = False
        o = (absin[i] & ~kill[i]) | gen[i]
        for s in succ[i]:
            if ins[s][0] in entries:
                continue
            if absin[s] | o != absin[s]:
                absin[s] |= o
                if not inq[s]:
                    inq[s] = True
                    work.append(s)
    mayabs = [0] * n
    work, inq = list(range(n - 1, -1, -1)), [True] * n
    while work:
        i = work.pop()
        inq[i] = False
        o = (mayabs[i] & ~(kill[i] & ~tgen[i])) | gen[i] | tgen[i]
        for s in succ[i]:
            if ins[s][0] in entries:
                continue
            if mayabs[s] | o != mayabs[s]:
                mayabs[s] |= o
                if not inq[s]:
                    inq[s] = True
                    work.append(s)
    rep = collections.Counter()
    shown = collections.Counter()
    fails = collections.Counter()
    for i in range(n):
        if items[i] is None or items[i]["lo"] in ("nop", "nop.w") or in_win(ins[i][0]):
            continue
        found, failed = walk(H, ins[i][0], itleft.get(ins[i][0], 0))
        if failed:
            fails[failed] += 1
        need = absin[i] & live[i]
        miss = need & ~found
        fp = found & ~(absin[i] | mayabs[i])
        for kind, m in (("MISS", miss), ("FP", fp)):
            if m:
                rep[kind] += 1
                if shown[kind] < 6:
                    shown[kind] += 1
                    print(f"{kind} {ins[i][0]:x} <{ins[i][4]}> regs {m:#x}: {ins[i][2]} {ins[i][3]}")
    print(f"{n} instructions, {sum(1 for x in absin if x)} with absolute registers, "
          f"walks cut short {dict(fails)}: {dict(rep)}")


main()
