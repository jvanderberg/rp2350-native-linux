#!/usr/bin/env python3
"""Rewrite Thumb-2 assembly (GCC output or hand-written, unified syntax) for
offset processes (docs/offset-processes.md).

The rule the output keeps: at every instruction boundary only r9 (the base)
and sp hold data addresses. Every other register and every word of memory
holds offsets. So:

  - every load and store whose base is not sp or pc goes through r9:
    ldr r0, [r1, #8]  ->  addw r0, r1, #8 ; ldr r0, [r9, r0]
  - a value read from sp is turned into an offset: mov r0, sp -> sub r0, sp, r9
  - sp written from an offset gets the base added: mov sp, r0 -> add sp, r9, r0
  - where a register has to hold an absolute address for a few instructions
    (ldrex/strex, which have no register-offset form; sp set from an offset,
    since Thumb-2 has no add sp, r9, rX), the window is labelled and listed
    in the non-allocated section .offset_abs as (start, end, register mask):
    the kernel rebases those registers when it moves a process stopped
    inside one (offset-postlink.py copies the list into the loader's table)
  - nothing may write r9
  - explicit IT instructions are dropped: every conditional instruction keeps
    its condition and gas rebuilds the IT blocks (-mimplicit-it=always)
  - tbb tables become tbh tables (the code they jump over grows)

Usage: offset-rewrite.py IN.s OUT.s [--cbz]  (--cbz: also turn cbz/cbnz into
an inverted cbz over a b, for when the code they skip has grown out of range)
Exit 1 with "file:line: message" lines for what can't be rewritten.
"""
import os
import re
import sys

COND = r"(?:eq|ne|cs|hs|cc|lo|mi|pl|vs|vc|hi|ls|ge|lt|gt|le|al)"
REGALIAS = {
    "a1": "r0", "a2": "r1", "a3": "r2", "a4": "r3",
    "v1": "r4", "v2": "r5", "v3": "r6", "v4": "r7", "v5": "r8", "v6": "r9",
    "v7": "r10", "v8": "r11", "sb": "r9", "sl": "r10", "fp": "r11",
    "ip": "r12", "r13": "sp", "r14": "lr", "r15": "pc",
}
REGS = {"r%d" % i for i in range(13)} | {"sp", "lr", "pc"}


def reg(s):
    s = s.strip().lower()
    s = REGALIAS.get(s, s)
    return s if s in REGS else None


def regnum(r):
    return {"sp": 13, "lr": 14, "pc": 15}.get(r, None) if not r.startswith("r") else int(r[1:])


class Fail(Exception):
    pass


def split_operands(s):
    """split on commas not inside [] or {}"""
    out, depth, cur = [], 0, ""
    for ch in s:
        if ch in "[{":
            depth += 1
        elif ch in "]}":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur.strip())
    return out


def reglist(s):
    """{r4-r7, lr} -> ['r4','r5','r6','r7','lr'] in register order"""
    s = s.strip()
    if not (s.startswith("{") and s.endswith("}")):
        raise Fail("bad register list " + s)
    regs = []
    for part in s[1:-1].split(","):
        part = part.strip()
        if not part:
            continue
        if "-" in part:
            a, b = (reg(x) for x in part.split("-"))
            if a is None or b is None:
                raise Fail("bad register range " + part)
            for n in range(regnum(a), regnum(b) + 1):
                regs.append({13: "sp", 14: "lr", 15: "pc"}.get(n, "r%d" % n))
        else:
            r = reg(part)
            if r is None:
                raise Fail("bad register " + part)
            regs.append(r)
    return sorted(set(regs), key=regnum)


def fmt_list(regs):
    return "{" + ", ".join(regs) + "}"


def imm_expr(s):
    """'#8' -> '8'; '#-4' -> '-4'; '#(x+4)' -> '(x+4)'"""
    s = s.strip()
    if not s.startswith("#"):
        raise Fail("bad immediate " + s)
    return s[1:].strip()


def is_zero(e):
    return re.fullmatch(r"[-+]?0+|[-+]?0x0+", e) is not None


def add_imm(cond, rd, rn, e):
    """rd = rn + e (e an expression, maybe negative)"""
    if is_zero(e):
        return [] if rd == rn else [f"mov{cond}\t{rd}, {rn}"]
    if e.startswith("-"):
        return [f"sub{cond}\t{rd}, {rn}, #{e[1:]}"]
    return [f"add{cond}\t{rd}, {rn}, #{e}"]


def sub_imm(cond, rd, rn, e):
    if e.startswith("-"):
        return add_imm(cond, rd, rn, e[1:])
    return add_imm(cond, rd, rn, "-" + e if not is_zero(e) else e)


def pick_temp(avoid):
    for r in ("r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r10", "r11", "r12", "lr"):
        if r not in avoid:
            return r
    raise Fail("no temporary register")


INV = {"eq": "ne", "ne": "eq", "cs": "cc", "hs": "lo", "cc": "cs", "lo": "hs", "mi": "pl",
       "pl": "mi", "vs": "vc", "vc": "vs", "hi": "ls", "ls": "hi", "ge": "lt", "lt": "ge",
       "gt": "le", "le": "gt"}
_skip = [0]


def guard(cond, seq):
    """a sequence with an absolute window, made unconditional: a branch
    around it instead (a window must hold only while the sequence runs)"""
    if not cond or cond == "al":
        return seq
    _skip[0] += 1
    lab = ".Lofs_skip%d" % _skip[0]
    return [f"b{INV[cond]}\t{lab}"] + seq + [f"!L {lab}"]


def absolute(r):
    return "!S " + r


END = "!E"


MEM = re.compile(r"^(?P<op>ldr|str)(?P<sz>exb|exh|ex|sb|sh|b|h|d)?(?P<cond>" + COND + r")?(?P<w>\.w|\.n)?$")
LDM = re.compile(r"^(?P<op>ldm|stm)(?P<mode>ia|fd|db|ea)?(?P<cond>" + COND + r")?(?P<w>\.w|\.n)?$")
PUSHPOP = re.compile(r"^(?P<op>push|pop)(?P<cond>" + COND + r")?(?P<w>\.w|\.n)?$")
PLD = re.compile(r"^pl[di]w?(?P<cond>" + COND + r")?(\.w)?$")
IT = re.compile(r"^it[te]{0,3}$")
# instructions whose first operand is not written
NODEST = re.compile(r"^(?:str|stm|push|cmp|cmn|tst|teq|b|bl|blx|bx|cbz|cbnz|tbb|tbh|svc|nop|dmb|dsb|isb|bkpt|udf|wfi|wfe|sev|it|cps|msr|pld|pli|yield|clrex)", re.I)
# two written registers
TWODEST = re.compile(r"^(?:umull|smull|umlal|smlal|ldrd|ldrex)")


def parse_mem(s):
    """memory operand -> (base, kind, x) with kind one of
    off (x = imm expr or None), pre (x = imm, writeback), post (x = imm),
    reg (x = 'rm' or 'rm, lsl #n'). None for a pc-relative/literal operand."""
    s = s.strip()
    m = re.fullmatch(r"\[([^\]]*)\](!?)(?:\s*,\s*(.+))?", s)
    if not m:
        return None             # label or =literal
    inner, wb, post = m.group(1), m.group(2), m.group(3)
    parts = [p.strip() for p in inner.split(",")]
    base = reg(parts[0])
    if base is None:
        raise Fail("bad base " + parts[0])
    if post is not None:
        if len(parts) != 1:
            raise Fail("bad post-index " + s)
        if not post.startswith("#"):
            raise Fail("register post-index " + s)
        return base, "post", imm_expr(post)
    if len(parts) == 1:
        return base, ("pre" if wb else "off"), None if not wb else "0"
    if parts[1].startswith("#"):
        return base, ("pre" if wb else "off"), imm_expr(",".join(parts[1:]))
    if wb:
        raise Fail("register pre-index with writeback " + s)
    rm = reg(parts[1])
    if rm is None:
        raise Fail("bad index " + s)
    shift = ""
    if len(parts) == 3:
        shift = ", " + parts[2]
    elif len(parts) > 3:
        raise Fail("bad index " + s)
    return base, "reg", rm + shift


def rw_single(op, sz, cond, regs, mem):
    """ldr/str{b,h,sb,sh}: regs = [rt]"""
    rt = regs[0]
    base, kind, x = mem
    m = op + (sz or "")
    if rt == "r9" and op == "ldr":
        raise Fail("load into r9")
    if rt == "sp" or (rt == "pc" and base != "sp"):
        return rw_special(op, m, cond, rt, mem)
    if base in ("sp", "pc"):
        return None
    if op == "ldr":
        if kind == "off":
            if x is None or is_zero(x):
                return [f"{m}{cond}\t{rt}, [r9, {base}]"]
            return add_imm(cond, rt, base, x) + [f"{m}{cond}\t{rt}, [r9, {rt}]"]
        if kind == "pre":
            return add_imm(cond, base, base, x) + [f"{m}{cond}\t{rt}, [r9, {base}]"]
        if kind == "post":
            return [f"{m}{cond}\t{rt}, [r9, {base}]"] + add_imm(cond, base, base, x)
        # reg
        return [f"add{cond}\t{rt}, {base}, {x}", f"{m}{cond}\t{rt}, [r9, {rt}]"]
    # store
    rm = x.split(",")[0].strip() if kind == "reg" else None
    if kind == "off":
        if x is None or is_zero(x):
            return [f"{m}{cond}\t{rt}, [r9, {base}]"]
        if rt != base:
            return add_imm(cond, base, base, x) + [f"{m}{cond}\t{rt}, [r9, {base}]"] + sub_imm(cond, base, base, x)
        t = pick_temp({base, rt})
        return [f"push{cond}\t{{{t}}}"] + add_imm(cond, t, base, x) + \
            [f"{m}{cond}\t{rt}, [r9, {t}]", f"pop{cond}\t{{{t}}}"]
    if kind == "pre":
        return add_imm(cond, base, base, x) + [f"{m}{cond}\t{rt}, [r9, {base}]"]
    if kind == "post":
        return [f"{m}{cond}\t{rt}, [r9, {base}]"] + add_imm(cond, base, base, x)
    if rt != base and rm != base:
        return [f"add{cond}\t{base}, {base}, {x}", f"{m}{cond}\t{rt}, [r9, {base}]",
                f"sub{cond}\t{base}, {base}, {x}"]
    t = pick_temp({base, rt, rm})
    return [f"push{cond}\t{{{t}}}", f"add{cond}\t{t}, {base}, {x}",
            f"{m}{cond}\t{rt}, [r9, {t}]", f"pop{cond}\t{{{t}}}"]


def mem_regs(mem):
    base, kind, x = mem
    r = {base}
    if kind == "reg":
        r.add(reg(x.split(",")[0]))
    return r


def sp_adjusted(mem, by):
    """the same operand after `by` bytes were pushed"""
    base, kind, x = mem
    if base != "sp":
        return mem
    if kind != "off":
        raise Fail("sp-based operand with writeback")
    return base, kind, f"({x or 0})+{by}"


def mem_text(mem):
    base, kind, x = mem
    if kind == "off":
        return f"[{base}]" if x is None else f"[{base}, #{x}]"
    raise Fail("operand form")


def load_into(m, cond, t, mem):
    """t = load (rewritten unless sp-based)"""
    if mem[0] == "sp":
        return [f"{m}{cond}\t{t}, {mem_text(mem)}"]
    return rw_single("ldr", m[3:], cond, [t], mem)


def rw_special(op, m, cond, rt, mem):
    """ldr/str of sp itself, or ldr pc (a jump through a table in data)"""
    if m != op:
        raise Fail(f"{m} with {rt}")
    if op == "str" and rt == "sp":
        # store sp as an offset
        t = pick_temp(mem_regs(mem))
        mem4 = sp_adjusted(mem, 4)
        st = [f"str{cond}\t{t}, {mem_text(mem4)}"] if mem4[0] == "sp" else rw_single("str", "", cond, [t], mem4)
        return [f"push{cond}\t{{{t}}}", f"sub{cond}\t{t}, sp, r9", f"add{cond}\t{t}, {t}, #4"] + st + \
            [f"pop{cond}\t{{{t}}}"]
    if op == "ldr" and rt == "sp":
        # sp = r9 + the offset loaded; two registers saved on the new stack
        av = mem_regs(mem)
        a = pick_temp(av)
        b = pick_temp(av | {a})
        a, b = sorted((a, b), key=regnum)
        seq = [f"push\t{{{a}, {b}}}"] + load_into("ldr", "", a, sp_adjusted(mem, 8)) + \
            [f"add.w\t{a}, {a}, r9", absolute(a), f"sub\t{a}, {a}, #8",
             f"ldr\t{b}, [sp]", f"str\t{b}, [{a}]", f"ldr\t{b}, [sp, #4]", f"str\t{b}, [{a}, #4]",
             f"mov\tsp, {a}", END, f"pop\t{{{a}, {b}}}"]
        return guard(cond, seq)
    if op == "ldr" and rt == "pc":
        t = pick_temp(mem_regs(mem))
        seq = ["sub\tsp, sp, #8", f"str\t{t}, [sp, #4]"] + load_into("ldr", "", t, sp_adjusted(mem, 8)) + \
            [f"str\t{t}, [sp]", f"ldr\t{t}, [sp, #4]", "ldr\tpc, [sp], #8"]
        return guard(cond, seq)
    raise Fail(f"{op} with {rt}")


def rw_dual(op, cond, rt, rt2, mem):
    base, kind, x = mem
    if base in ("sp", "pc"):
        return None
    if "r9" in (rt, rt2) and op == "ldr":
        raise Fail("ldrd into r9")
    if kind == "reg":
        raise Fail("register-offset ldrd/strd")
    x = x if x is not None else "0"
    x4 = f"({x})+4"
    if op == "ldr":
        def one(r, e):
            if is_zero(e):
                return [f"ldr{cond}\t{r}, [r9, {base}]"]
            return add_imm(cond, r, base, e) + [f"ldr{cond}\t{r}, [r9, {r}]"]
        if kind == "off":
            if base == rt2:
                return one(rt, x) + one(rt2, x4)
            return one(rt2, x4) + one(rt, x)
        if kind == "pre":
            return add_imm(cond, base, base, x) + one(rt2, "4") + [f"ldr{cond}\t{rt}, [r9, {base}]"]
        # post
        return one(rt2, "4") + [f"ldr{cond}\t{rt}, [r9, {base}]"] + add_imm(cond, base, base, x)
    # strd
    if kind == "off":
        if base not in (rt, rt2):
            return add_imm(cond, base, base, x) + [f"str{cond}\t{rt}, [r9, {base}]"] + \
                add_imm(cond, base, base, "4") + [f"str{cond}\t{rt2}, [r9, {base}]"] + \
                sub_imm(cond, base, base, x4)
        t = pick_temp({base, rt, rt2})
        return [f"push{cond}\t{{{t}}}"] + add_imm(cond, t, base, x) + \
            [f"str{cond}\t{rt}, [r9, {t}]"] + add_imm(cond, t, t, "4") + \
            [f"str{cond}\t{rt2}, [r9, {t}]", f"pop{cond}\t{{{t}}}"]
    if kind == "pre":
        return add_imm(cond, base, base, x) + [f"str{cond}\t{rt}, [r9, {base}]"] + \
            add_imm(cond, base, base, "4") + [f"str{cond}\t{rt2}, [r9, {base}]"] + \
            sub_imm(cond, base, base, "4")
    # post
    return [f"str{cond}\t{rt}, [r9, {base}]"] + add_imm(cond, base, base, "4") + \
        [f"str{cond}\t{rt2}, [r9, {base}]"] + add_imm(cond, base, base, f"({x})-4")


def rw_excl(op, sz, cond, ops):
    """ldrex rt, [rn{, #imm}] / strex rd, rt, [rn{, #imm}]: the base holds the
    absolute address for one instruction (see the driver's fixup)."""
    if op == "ldr":
        rt, mem = reg(ops[0]), parse_mem(ops[1])
        others = {rt}
    else:
        rd, rt, mem = reg(ops[0]), reg(ops[1]), parse_mem(ops[2])
        others = {rd, rt}
    base, kind, x = mem
    if base in ("sp", "pc"):
        return None
    if kind != "off":
        raise Fail("ldrex/strex addressing")
    off = "" if x is None or is_zero(x) else f", #{x}"
    m = op + sz
    a = [f"add.w\t{base}, {base}, r9", absolute(base)]
    if op == "ldr":
        if rt == "r9":
            raise Fail("ldrex into r9")
        ins = f"{m}\t{rt}, [{base}{off}]"
        if rt == base:
            return guard(cond, a + [ins, END])
        return guard(cond, a + [ins, f"sub.w\t{base}, {base}, r9", END])
    if base in others:
        raise Fail("strex with its base as a source or status")
    return guard(cond, a + [f"{m}\t{rd}, {rt}, [{base}{off}]", f"sub.w\t{base}, {base}, r9", END])


def rw_ldm(op, mode, cond, ops):
    b = ops[0].strip()
    wb = b.endswith("!")
    base = reg(b.rstrip("!").strip())
    if base is None:
        raise Fail("bad ldm/stm base")
    regs = reglist(ops[1])
    if base == "sp":
        if op == "ldm" and "r9" in regs:
            return rw_pop(cond, regs, wb_sp=True) if wb else None
        return None
    if base == "pc":
        raise Fail("ldm/stm on pc")
    down = mode in ("db", "ea")
    if op == "stm" and mode == "fd":
        down = True
    if op == "ldm" and mode == "fd":
        down = False
    if op == "stm" and mode == "ea":
        down = False
    n = len(regs)
    if "pc" in regs or "sp" in regs:
        raise Fail("ldm/stm with pc or sp")
    start = -4 * n if down else 0    # offset of the lowest register
    out = []
    if op == "ldm":
        last = None
        for i, r in enumerate(regs):
            off = start + 4 * i
            if r == "r9":
                continue
            if r == base:
                last = off
                continue
            if off == 0:
                out.append(f"ldr{cond}\t{r}, [r9, {base}]")
            else:
                out += add_imm(cond, r, base, str(off))
                out.append(f"ldr{cond}\t{r}, [r9, {r}]")
        if wb:
            if last is not None:
                raise Fail("ldm with writeback loads its base")
            out += add_imm(cond, base, base, str(-4 * n if down else 4 * n))
        elif last is not None:
            out += add_imm(cond, base, base, str(last))
            out.append(f"ldr{cond}\t{base}, [r9, {base}]")
        return out
    # stm: walk the base up through the registers, then put it where it goes
    if base in regs and regs[0] != base:
        raise Fail("stm storing its base (not the lowest register)")
    pos = 0
    for i, r in enumerate(regs):
        off = start + 4 * i
        out += add_imm(cond, base, base, str(off - pos))
        pos = off
        out.append(f"str{cond}\t{r}, [r9, {base}]")
    final = (-4 * n if down else 4 * n) if wb else 0
    out += add_imm(cond, base, base, str(final - pos))
    return out


def rw_pop(cond, regs, wb_sp=True):
    """pop {.., r9, ..}: skip the r9 slot"""
    out, run = [], []
    for r in regs:
        if r == "r9":
            if run:
                out.append(f"pop{cond}\t{fmt_list(run)}")
                run = []
            out.append(f"add{cond}\tsp, sp, #4")
        else:
            run.append(r)
    if run:
        out.append(f"pop{cond}\t{fmt_list(run)}")
    return out


def writes(mn, ops):
    """registers an ordinary (non-memory) instruction writes"""
    if NODEST.match(mn) or not ops:
        return set()
    w = {reg(ops[0])} if reg(ops[0]) else set()
    if TWODEST.match(mn) and len(ops) > 1 and reg(ops[1]):
        w.add(reg(ops[1]))
    return w


def sp_from(cond, r):
    """sp = r9 + r. Thumb-2 has no add sp, r9, rX, so r holds the absolute
    address between the add.w and the sub.w (a window in .offset_abs)."""
    return guard(cond, [f"add.w\t{r}, {r}, r9", absolute(r), f"mov\tsp, {r}", f"sub.w\t{r}, {r}, r9", END])


def rw_other(mn, ops):
    """non-memory instruction: sp read as a value becomes an offset, sp
    written from an offset gets the base added"""
    lo = mn.lower()
    if "r9" in writes(lo, ops):
        raise Fail("writes r9")
    regs_ops = [reg(o) for o in ops]
    if "sp" not in regs_ops:
        return None
    m = re.fullmatch(r"(mov|add|sub)(s|w)?(" + COND + r")?(\.w|\.n)?", lo)
    if not m:
        raise Fail("sp used by " + mn)
    op, flag, cond = m.group(1), m.group(2) == "s", m.group(3) or ""
    if op == "mov":
        rd, rs = regs_ops[0], regs_ops[1]
        if rd == "sp" and rs == "sp":
            return None
        if flag:
            raise Fail("movs with sp")
        if rd == "sp":
            if rs == "r9" or rs is None:
                raise Fail("sp from " + ops[1])
            return sp_from(cond, rs)
        return [f"sub{cond}\t{rd}, sp, r9"]
    if len(ops) == 2:
        ops = [ops[0]] + ops            # op rd, x  ->  op rd, rd, x
    rd, rn = reg(ops[0]), reg(ops[1])
    rest = ", ".join(ops[2:])
    rm = reg(ops[2]) if not ops[2].startswith("#") else None
    imm = imm_expr(ops[2]) if ops[2].startswith("#") else None
    if rd == "sp":
        if rn == "sp" and rm != "sp":
            return None                 # sp +- imm or size: stays absolute
        if flag:
            raise Fail("flag-setting write to sp")
        if imm is None or rn in (None, "r9"):
            raise Fail("sp from " + ", ".join(ops[1:]))
        e = imm if op == "add" else ("-" + imm if not imm.startswith("-") else imm[1:])
        return add_imm(cond, rn, rn, e) + sp_from(cond, rn) + sub_imm(cond, rn, rn, e)
    if flag:
        raise Fail("flag-setting add/sub reading sp")
    if rn != "sp":
        if op == "add" and rm == "sp" and len(ops) == 3:
            rn, rm, rest = "sp", rn, ops[1]     # add rd, rx, sp == add rd, sp, rx
        else:
            raise Fail("sp used by " + mn)
    if imm is not None:
        return [f"sub{cond}\t{rd}, sp, r9"] + (add_imm(cond, rd, rd, imm) if op == "add" else sub_imm(cond, rd, rd, imm))
    if rm is None or rm in ("sp", "pc"):
        raise Fail("sp used by " + mn)
    if rm != rd:
        return [f"sub{cond}\t{rd}, sp, r9", f"{op}{cond}\t{rd}, {rd}, {rest}"]
    t = pick_temp({rd, rm})
    return [f"push{cond}\t{{{t}}}", f"sub{cond}\t{t}, sp, r9", f"add{cond}\t{t}, {t}, #4",
            f"{op}{cond}\t{rd}, {t}, {rest}", f"pop{cond}\t{{{t}}}"]


def strip_comment(line):
    out, q = "", False
    for ch in line:
        if ch == '"':
            q = not q
        if ch == "@" and not q:
            break
        out += ch
    return out


def split_statements(line):
    out, cur, q = [], "", False
    for ch in line:
        if ch == '"':
            q = not q
        if ch == ";" and not q:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    out.append(cur)
    return out


_win = [0]


def emit(res):
    """instructions, with the markers turned into labels and .offset_abs
    entries: (first pc inside, first pc past, register mask)"""
    out, mask = [], 0
    for r in res:
        if r.startswith("!S "):
            _win[0] += 1
            mask = 0
            for x in r[3:].split(","):
                mask |= 1 << regnum(reg(x))
            out.append(".Lofs_w%d_s:" % _win[0])
        elif r == END:
            n = _win[0]
            out += [".Lofs_w%d_e:" % n, "\t.pushsection .offset_abs,\"\",%progbits",
                    "\t.word .Lofs_w%d_s, .Lofs_w%d_e, %#x" % (n, n, mask), "\t.popsection"]
        elif r.startswith("!L "):
            out.append(r[3:] + ":")
        else:
            out.append("\t" + r)
    return out


DATA_DIRECTIVES = {".word", ".short", ".hword", ".2byte", ".4byte", ".8byte", ".byte", ".ascii",
                   ".asciz", ".string", ".double", ".float", ".single", ".quad", ".long",
                   ".space", ".zero", ".skip", ".inst"}
LABEL_RE = re.compile(r"^\s*([A-Za-z_.$0-9][\w.$]*):\s*(.*)$")


def data_labels(lines):
    """Labels of data: what follows them (past other labels and alignment)
    is a data directive. GCC puts constants it can't load PC-relatively in
    one instruction (doubles, for ldrd) in the text's literal pools and
    reaches them with adr: their addresses are absolute text addresses.
    Returns (names, numeric) with numeric: number -> [(line, is_data)]."""
    names, numeric, pending = set(), {}, []
    for ln, raw in enumerate(lines):
        st = strip_comment(raw.rstrip("\n")).strip()
        m = LABEL_RE.match(st)
        while m:
            pending.append((m.group(1), ln))
            st = m.group(2).strip()
            m = LABEL_RE.match(st)
        if not st:
            continue
        d = st.split()[0].lower()
        if d in (".align", ".p2align", ".balign"):
            continue
        is_data = d in DATA_DIRECTIVES
        for name, l in pending:
            if name.isdigit():
                numeric.setdefault(name, []).append((l, is_data))
            elif is_data:
                names.add(name)
        pending = []
    return names, numeric


def is_data_label(op, ln, names, numeric):
    op = op.strip()
    m = re.fullmatch(r"([A-Za-z_.$0-9][\w.$]*)\s*[-+].*", op)
    if m:
        op = m.group(1)                 # .L2+8: the label's
    m = re.fullmatch(r"(\d+)([fb])", op)
    if m:
        defs = numeric.get(m.group(1), [])
        if m.group(2) == "f":
            after = [d for l, d in defs if l >= ln]
            return bool(after) and after[0]
        before = [d for l, d in defs if l < ln]
        return bool(before) and before[-1]
    return op in names


def flatten(lines):
    """the source as a flat list of items, each a dict with kind:
    raw (a line kept as it is: blank, comment, or a directive line),
    label, sdir (a directive after a label on an instruction line),
    mline (a macro body statement with arguments), insn"""
    items = []
    arm_mode = False
    in_macro = 0
    macros = set()
    itn = 0
    for ln, raw in enumerate(lines, 1):
        line = raw.rstrip("\n")
        s = line.strip()
        if not s or s.startswith("#") or s.startswith("@") or s.startswith("//"):
            items.append({"kind": "raw", "text": line, "ln": ln})
            continue
        if s.startswith(".") and not re.match(r"^[A-Za-z_.$0-9][\w.$]*:", s):
            d = s.split()[0].lower()
            if d in (".arm", ".code") and (d == ".arm" or s.split()[1:2] == ["32"]):
                arm_mode = True
            if d in (".thumb", ".thumb_func") or (d == ".code" and s.split()[1:2] == ["16"]):
                arm_mode = False
            if d in (".macro", ".rept", ".irp", ".irpc"):
                in_macro += 1
                if d == ".macro" and len(s.split()) > 1:
                    macros.add(s.split()[1].split(",")[0].lower())
            if d == ".endm" or d == ".endr":
                in_macro -= 1
            items.append({"kind": "raw", "text": line, "ln": ln, "dir": d})
            continue
        for st in split_statements(strip_comment(line)):
            if in_macro and "\\" in st:
                items.append({"kind": "mline", "text": st.strip(), "ln": ln})
                continue
            m = re.match(r"^\s*([A-Za-z_.$0-9][\w.$]*:)\s*(.*)$", st)
            while m:
                items.append({"kind": "label", "text": m.group(1), "ln": ln})
                st = m.group(2)
                m = re.match(r"^\s*([A-Za-z_.$0-9][\w.$]*:)\s*(.*)$", st)
            st = st.strip()
            if not st:
                continue
            if st.startswith("."):
                items.append({"kind": "sdir", "text": "\t" + st, "ln": ln})
                continue
            parts = st.split(None, 1)
            mn = parts[0]
            ops = split_operands(parts[1]) if len(parts) > 1 else []
            init = itn > 0
            itn = len(mn) - 1 if IT.match(mn.lower()) else max(itn - 1, 0)
            items.append({"kind": "insn", "text": st, "ln": ln, "mn": mn, "lo": mn.lower(),
                          "ops": ops, "arm": arm_mode, "macro": in_macro > 0,
                          "mcall": mn.lower() in macros, "init": init})
    return items


def rewrite(lines, fname, cbz=False, absmode=True):
    errs = []
    dnames, dnumeric = data_labels(lines)
    items = flatten(lines)
    # pass 1: each instruction's r9-relative rewrite. hard: no register may
    # be absolute (and live) across it; barrier: hard, or a branch
    for it in items:
        if it["kind"] == "mline":
            try:
                macro_line(it["text"])
            except Fail as e:
                errs.append(f"{fname}:{it['ln']}: {e}: {it['text']}")
        if it["kind"] != "insn":
            continue
        it["res"] = None
        it["barrier"] = it["hard"] = False
        ln, st2, mn, ops, lo = it["ln"], it["text"], it["mn"], it["ops"], it["lo"]
        if it["mcall"]:
            it["barrier"] = it["hard"] = True   # its body was checked line by line
            continue
        if it["macro"] or it["arm"]:
            it["barrier"] = it["hard"] = True   # rewritten on its own, but no runs
        ma = re.fullmatch(r"adr(" + COND + r")?(\.w|\.n)?", lo)
        if ma and not it["macro"] and len(ops) == 2 and is_data_label(ops[1], ln - 1, dnames, dnumeric):
            rd = reg(ops[0])
            if rd in (None, "sp", "pc", "r9"):
                errs.append(f"{fname}:{ln}: adr into {ops[0]}: {st2}")
                it["barrier"] = it["hard"] = True
                continue
            it["tadr"] = (rd, ma.group(1) or "")
            continue
        try:
            if it["arm"]:
                raise Fail("ARM-mode code")
            res = rw_insn(lo, mn, ops, cbz, lambda: None)
        except Fail as e:
            errs.append(f"{fname}:{ln}: {e}: {st2}")
            it["barrier"] = it["hard"] = True
            continue
        it["res"] = res
        if res == "tbb" or isinstance(res, tuple):
            it["barrier"] = it["hard"] = True
        elif isinstance(res, list) and any(r.startswith("!") for r in res):
            it["barrier"] = it["hard"] = True
        elif is_branch(it):
            it["barrier"] = True
    if errs:
        return [], errs
    if not absmode:
        return emit_all(items, {}, set(), absmode)[0], errs
    if os.environ.get("OFS_ALLOC") == "block":
        pre, plain = {}, set()
        allocate(items, pre, plain)
        out, origin = emit_all(items, pre, plain, absmode)
        bad = verify(out, origin)
        if bad:
            errs.append(f"{fname}: ofs_decode can't find {len(bad)} absolute registers (block)")
        return out, errs
    forced = set()          # (register, item index): relative there
    for rnd in range(12):
        pre, plain = {}, set()
        nodes_at = allocate_cfg(items, pre, plain, forced)
        out, origin = emit_all(items, pre, plain, absmode)
        bad = verify(out, origin)
        if not bad:
            _st["rounds"] += rnd
            return out, errs
        new = set()
        for X, k in bad:
            new |= nodes_at.get(X, {}).get(k, set())
        if os.environ.get("OFS_DEBUG"):
            print(f"{fname}: round {rnd}: {len(bad)} misses, {len(new - forced)} new: "
                  f"{sorted(bad)[:8]}", file=sys.stderr)
        if not new - forced:
            break
        forced |= new
    # give up on runs across branches here: the basic-block allocator
    _st["fallback"] += 1
    print(f"{fname}: absolute registers: falling back to basic blocks", file=sys.stderr)
    pre, plain = {}, set()
    allocate(items, pre, plain)
    out, origin = emit_all(items, pre, plain, absmode)
    if verify(out, origin):
        errs.append(f"{fname}: ofs_decode can't find absolute registers")
    return out, errs


def emit_all(items, pre, plain, absmode):
    """pass 3: the output lines, and for each the index of the item it
    came from"""
    out, origin = [], []

    def put(lines, k):
        out.extend(lines)
        origin.extend([k] * len(lines))

    pending_tbb = False
    lab_n = 0
    for i, it in enumerate(items):
        put(pre.get(i, []), i)
        k = it["kind"]
        if k == "raw":
            d = it.get("dir")
            if d is not None:
                if pending_tbb and d == ".byte":
                    put([it["text"].replace(".byte", ".2byte", 1)], i)
                    continue
                if pending_tbb:
                    pending_tbb = False
            put([it["text"]], i)
            continue
        if k == "mline":
            # a macro body line with arguments: can't be parsed until
            # expanded, so only what can't touch memory except through
            # sp (or push/pop) and doesn't name sp or r9 goes through
            st = it["text"]
            put(["\t" + st if not st.endswith(":") else st], i)
            continue
        if k in ("label", "sdir"):
            put([it["text"]], i)
            continue
        st2, ops, lo = it["text"], it["ops"], it["lo"]
        if "tadr" in it:
            # the address of a constant in the text: absolute while the
            # accesses through it are (allocate), then an offset
            put(["\t" + st2], i)
            rd, cond = it["tadr"]
            if cond or not absmode:
                put([f"\trsb{cond}\t{rd}, r9, {rd}"], i)
            continue
        if i in plain:
            put(["\t" + st2], i)
            continue
        res = it.get("res")
        a = access(it) if absmode and isinstance(res, list) else None
        if a is not None:
            t = tmp_load(it, a)
            if t is not None and tmp_cost(a) < old_cost1(a):
                put(["\t" + x for x in t], i)
                _st["tmp"] += 1
                continue
        if res == "tbb":
            pending_tbb = True
            reg_idx = ops[0].strip()[1:-1].split(",")[1].strip()
            put([f"\ttbh\t[pc, {reg_idx}, lsl #1]"], i)
            continue
        if isinstance(res, tuple) and res[0] == "cbz":
            lab_n += 1
            inv = "cbnz" if lo.startswith("cbz") else "cbz"
            put([f"\t{inv}\t{ops[0]}, .Lofs_cbz{lab_n}", f"\tb.w\t{ops[1]}", f".Lofs_cbz{lab_n}:"], i)
            continue
        if res is None:
            put(["\t" + st2], i)
        else:
            put(emit(res), i)
    put(pre.get(len(items), []), len(items))
    return out, origin


# ---- absolute registers ------------------------------------------------
#
# Where it is smaller, a base register is made absolute in place and the
# compiler's own loads and stores through it are kept:
#     add   rB, r9          (16-bit)
#     ...                   (accesses through rB unchanged, anything else
#                            that doesn't name rB, other registers' runs)
#     sub.w rB, rB, r9      (left out when rB is dead, or overwritten)
# A run lies inside one basic block: no register is absolute (and live) at
# a label or a branch. These runs are not listed in .offset_abs. The kernel
# finds them by decoding forward from a stopped task's pc until a branch
# (rp2350-atrans.c, ofs_decode): in this code a load or store whose base is
# not sp, pc or r9 is only ever made through an absolute register, a
# sub.w rX, rX, r9 only ever turns one back, and an add rX, r9 only ever
# makes a relative one absolute, so the first of those it meets for a
# register says which that register holds. (The one other absolute value:
# the address of a constant in the text's literal pool, from adr; the
# kernel leaves values inside the text block alone, and the conversion to
# an offset, when one is needed, is an rsb, which the decoder ignores.)

LISTOP = re.compile(r"\{[^}]*\}")
REGTOK = re.compile(r"\b[A-Za-z][A-Za-z0-9]*\b")


def regs_in(ops):
    """every register an operand list names"""
    out = set()
    for o in ops:
        for lst in LISTOP.findall(o):
            try:
                out.update(reglist(lst))
            except Fail:
                pass
        o = LISTOP.sub("", o)
        for t in REGTOK.findall(o):
            r = reg(t)
            if r:
                out.add(r)
    return out


def access(itm):
    """a load/store/ldm/stm through a base register, or None:
    (kind, op, sz, base, rts, mem, cond) with kind single, dual or multi"""
    lo, ops = itm["lo"], itm["ops"]
    m = MEM.match(lo)
    if m:
        if m.group("sz") in ("ex", "exb", "exh"):
            return None
        op, sz = m.group("op"), m.group("sz") or ""
        try:
            if sz == "d":
                if len(ops) >= 2 and reg(ops[1]) is None:
                    rt = reg(ops[0])
                    if rt is None:
                        return None
                    rts = [rt, "r%d" % (regnum(rt) + 1)]
                    memtext = ",".join(ops[1:])
                else:
                    rts = [reg(ops[0]), reg(ops[1])]
                    memtext = ",".join(ops[2:])
                kind = "dual"
            else:
                if len(ops) < 2:
                    return None
                rts = [reg(ops[0])]
                memtext = ",".join(ops[1:])
                kind = "single"
            if None in rts:
                return None
            mem = parse_mem(memtext)
        except Fail:
            return None
        if mem is None:
            return None
        return (kind, op, sz, mem[0], rts, mem, m.group("cond") or "")
    m = LDM.match(lo)
    if m:
        b = ops[0].strip()
        base = reg(b.rstrip("!").strip())
        if base is None or len(ops) < 2:
            return None
        try:
            regs = reglist(ops[1])
        except Fail:
            return None
        return ("multi", m.group("op"), "", base, regs, (base, "pre" if b.endswith("!") else "off", None),
                m.group("cond") or "")
    return None


def small(op, sz, rt, mem):
    """would gas give this access a 16-bit encoding"""
    base, kind, x = mem
    if kind not in ("off", "reg") or regnum(rt) > 7 or regnum(base) > 7:
        return False
    if kind == "reg":
        return "," not in x and regnum(reg(x)) <= 7
    if x is None:
        return sz in ("", "b", "h")
    try:
        v = int(x, 0)
    except ValueError:
        return False
    if sz == "":
        return 0 <= v <= 124 and v % 4 == 0
    if sz == "b":
        return 0 <= v <= 31
    if sz == "h":
        return 0 <= v <= 62 and v % 2 == 0
    return False


def eligible(itm, a, B):
    """can this access be made through B while B is absolute: 'ok', 'last'
    (it loads into B: B is relative after it) or None"""
    kind, op, sz, base, rts, mem, cond = a
    if base != B or B in ("sp", "pc", "r9"):
        return None
    if any(r in ("sp", "pc", "r9") for r in rts):
        return None
    if kind == "single" and mem[1] == "reg":
        rm = reg(mem[2].split(",")[0])
        if rm in (B, "sp", "pc", "r9"):
            return None
    if kind == "dual" and mem[1] == "reg":
        return None
    if B in rts:
        if op in ("str", "stm") or mem[1] in ("pre", "post") or cond or itm["init"]:
            return None
        return "last"
    return "ok"


def tmp_load(itm, a):
    """a load outside any run, through its own destination made absolute:
        add.w rt, rB, r9 ; <the load with rt as its base>
    (rt is overwritten, rB stays an offset): the lines, or None when that
    isn't smaller than the r9-relative form"""
    kind, op, sz, base, rts, mem, cond = a
    if op not in ("ldr", "ldm") or cond or itm["init"] or base in ("sp", "pc", "r9") or base in rts:
        return None
    if any(r in ("sp", "pc", "r9") for r in rts) or mem[1] != "off":
        return None
    lo = re.sub(r"\.[wn]$", "", itm["lo"])
    if kind == "single":
        if mem[2] is None or is_zero(mem[2]):
            return None
        t = rts[0]
        if not small(op, sz, t, (t, "off", mem[2])):
            return None
        return [f"add.w\t{t}, {base}, r9", f"{lo}\t{t}, [{t}, #{mem[2]}]"]
    if kind == "dual":
        t = rts[0]
        off = "" if mem[2] is None or is_zero(mem[2]) else f", #{mem[2]}"
        return [f"add.w\t{t}, {base}, r9", f"{lo}\t{rts[0]}, {rts[1]}, [{t}{off}]"]
    if kind == "multi" and len(rts) > 1:
        t = rts[0]
        return [f"add.w\t{t}, {base}, r9", f"{lo}\t{t}, {fmt_list(rts)}"]
    return None


def tmp_cost(a):
    kind, op, sz, base, rts, mem, cond = a
    if kind == "single":
        return 6
    if kind == "multi":
        return 4 + (2 if all(regnum(r) <= 7 for r in rts) else 4)
    return 8


def old_cost(a, itm=None):
    """bytes the rewrite of the access outside a run takes (estimate)"""
    c = old_cost1(a)
    if itm is not None and tmp_load(itm, a):
        c = min(c, tmp_cost(a))
    return c


def old_cost1(a):
    kind, op, sz, base, rts, mem, cond = a
    zero = mem[1] == "off" and (mem[2] is None or is_zero(mem[2]))
    if kind == "single":
        if op == "ldr":
            return 4 if zero else 8
        return 4 if zero else 12
    if kind == "dual":
        return 16
    return 8 * len(rts)


def new_cost(a):
    kind, op, sz, base, rts, mem, cond = a
    if kind == "single":
        return 2 if small(op, sz, rts[0], mem) else 4
    if kind == "multi":
        lo = all(regnum(r) <= 7 for r in rts + [base])
        if lo and (mem[1] == "pre" and base not in rts or op == "ldm" and mem[1] == "off" and base in rts):
            return 2
        return 4
    return 4


BRANCHY = re.compile(r"^(?:b|bl|blx|bx|cbz|cbnz|tbb|tbh|svc|bkpt|udf)(?:" + COND + r")?(?:\.w|\.n)?$")


def is_branch(itm):
    lo, ops = itm["lo"], itm["ops"]
    if BRANCHY.match(lo):
        return True
    regs = regs_in(ops)
    if "pc" not in regs:
        return False
    if re.match(r"^(pop|ldm)", lo):
        return True
    if ops and reg(ops[0]) == "pc":
        return True                     # mov/add/ldr pc
    return False                        # pc read: a literal, adr
    

PURE2 = re.compile(r"^(?:mov|mvn|movw|neg|uxtb|uxth|sxtb|sxth|clz|rev|rev16|revsh|rbit|adr)s?(?:\.w|\.n)?$")
PURE3 = re.compile(r"^(?:add|addw|sub|subw|rsb|and|orr|eor|bic|orn|lsl|lsr|asr|ror|mul|mla|mls|adc|sbc|"
                   r"ubfx|sbfx|udiv|sdiv|uxtab|uxtah|sxtab|sxtah)s?(?:\.w|\.n)?$")


def kills(itm, X):
    """does this (unconditional) instruction write X without reading it"""
    if itm["kind"] != "insn" or itm["init"]:
        return False
    lo, ops = itm["lo"], itm["ops"]
    if re.search(COND + r"(\.w|\.n)?$", lo) and not PURE3.match(lo) and not PURE2.match(lo) and \
            not MEM.match(lo) and not LDM.match(lo) and not PUSHPOP.match(lo):
        return False
    a = access(itm)
    if a is not None:
        kind, op, sz, base, rts, mem, cond = a
        if cond:
            return False
        if op in ("ldr", "ldm") and X in rts and X not in mem_regs(mem):
            return True
        return False
    m = PUSHPOP.match(lo)
    if m:
        if m.group("cond") or m.group("op") != "pop":
            return False
        try:
            return X in reglist(ops[0])
        except Fail:
            return False
    m = MEM.match(lo)
    if m:
        return not m.group("cond") and m.group("op") == "ldr" and len(ops) == 2 and reg(ops[0]) == X and \
            not ops[1].strip().startswith("[")
    if not ops or reg(ops[0]) != X or X in regs_in(ops[1:]):
        if lo.startswith(("umull", "smull")) and len(ops) == 4 and reg(ops[1]) == X and \
                X not in regs_in([ops[0]] + ops[2:]):
            return True
        return False
    if PURE2.match(lo) and (len(ops) == 2 or len(ops) == 3 and
                            re.match(r"(lsl|lsr|asr|ror)\b", ops[2].strip().lower())):
        return True
    if PURE3.match(lo) and len(ops) >= 3:
        return True
    if lo.startswith(("umull", "smull")) and len(ops) == 4:
        return True
    return False


def dead_after(items, j, B):
    """is B written before it is read, from items[j] on (straight-line
    code, calls and returns; anything uncertain says no)"""
    n = 0
    while j < len(items) and n < 40:
        itm = items[j]
        j += 1
        if itm["kind"] == "raw":
            d = itm.get("dir")
            if d is None or d.startswith(".cfi") or d == ".loc":
                continue
            return False
        if itm["kind"] != "insn" or itm["mcall"] or itm["macro"]:
            return False
        n += 1
        lo, ops = itm["lo"], itm["ops"]
        if itm["init"]:
            if B in regs_in(ops) or is_branch(itm):
                return False
            continue
        if lo in ("bx", "bx.n") and ops and reg(ops[0]) == "lr":
            return B in ("r2", "r3", "r12")
        if re.fullmatch(r"pop(\.w|\.n)?", lo) or re.fullmatch(r"ldm(ia|fd)?(\.w)?", lo) and ops and \
                reg(ops[0].rstrip("!").strip()) == "sp":
            try:
                lst = reglist(ops[-1])
            except Fail:
                return False
            if B in lst:
                return True
            if "pc" in lst:
                return B in ("r2", "r3", "r12")
            continue
        if re.fullmatch(r"blx?(\.w|\.n)?", lo):
            if B in ("r0", "r1", "r2", "r3") or B in regs_in(ops):
                return False
            if B in ("r12", "lr"):
                return True
            continue
        if is_branch(itm) or re.fullmatch(r"it[te]{0,3}", lo):
            return False
        if kills(itm, B):
            return True
        if B in regs_in(ops):
            return False
    return False


# OFS_NEG (experiment): r10 holds -r9 too, so a run ends with a 16-bit add
NEG = bool(os.environ.get("OFS_NEG"))
GAP = 24        # most instructions between two events of a run (ofs_decode reads 64)


def allocate(items, pre, plain):
    """choose the runs: fills pre (index -> lines before it) and plain
    (indexes of accesses kept as the compiler wrote them)"""
    i = 0
    n = len(items)
    while i < n:
        # a basic block: items[i:j], ended by items[j] (a barrier) or the end
        j = i
        while j < n:
            it = items[j]
            if it["kind"] in ("label", "sdir", "mline"):
                break
            if it["kind"] == "raw":
                d = it.get("dir")
                if d is not None and not d.startswith(".cfi") and d != ".loc":
                    break
            if it["kind"] == "insn" and it["barrier"]:
                break
            j += 1
        block(items, i, j, pre, plain)
        i = j + 1


def size_of(it):
    """instructions the item becomes (r9-relative)"""
    if it["kind"] != "insn":
        return 0
    r = it.get("res")
    return len(r) if isinstance(r, list) else 1


def block(items, i, j, pre, plain):
    regs = ["r%d" % k for k in range(13) if k != 9] + ["lr"]
    for X in regs:
        state = None        # None, or [start, gain, accesses, text]
        gap = 0
        for k in range(i, j + 1):
            it = items[k] if k < len(items) else None
            if k == j:
                # the end of the block
                if state:
                    restore = not dead_after(items, j, X)
                    t = items[j] if j < len(items) else None
                    why = "end:none" if t is None else ("end:label" if t["kind"] == "label" else
                                                         "end:" + re.sub(r"(\.w|\.n)$", "", t["lo"]) if t["kind"] == "insn" and is_branch(t) else
                                                         "end:other")
                    close(state, k, restore, X, pre, plain, why)
                    state = None
                break
            if it["kind"] != "insn":
                continue
            if "tadr" in it:
                rd, cond = it["tadr"]
                if rd != X:
                    gap += 1
                    continue
                if state:
                    close(state, k, bool(cond), X, pre, plain)
                    state = None
                if not cond:
                    state = [k, 0, [], True]
                    gap = 0
                continue
            a = access(it)
            e = eligible(it, a, X) if a else None
            if e:
                if state is None:
                    state = [k, -2, [], False]
                if not state[3]:
                    state[1] += old_cost(a, it) - new_cost(a)
                state[2].append(k)
                gap = 0
                if e == "last":
                    close(state, k + 1, False, X, pre, plain)
                    state = None
                continue
            if state is None:
                continue
            gap += size_of(it)
            if kills(it, X):
                close(state, k, False, X, pre, plain)
                state = None
            elif X in regs_in(it["ops"]) or (it.get("init") and is_branch(it)):
                close(state, k, True, X, pre, plain, "use:" + it["lo"])
                state = None
            elif gap > GAP:
                close(state, k, True, X, pre, plain, "gap")
                state = None
            elif isinstance(it.get("res"), list) and X in res_regs(it["res"]):
                close(state, k, True, X, pre, plain)     # a temporary of the rewrite
                state = None


def res_regs(res):
    out = set()
    for r in res:
        p = r.split(None, 1)
        if len(p) > 1:
            out |= regs_in(split_operands(p[1]))
    return out


def close(state, k, restore, X, pre, plain, why="?"):
    """end a run before items[k]"""
    start, gain, accs, text = state
    if text:
        # an adr of a literal-pool constant: the value stays absolute up
        # to here, then becomes an offset if it is still wanted
        for a in accs:
            plain.add(a)
        if restore:
            pre.setdefault(k, []).append(f"\trsb\t{X}, r9, {X}")
        return
    if gain - ((2 if NEG else 4) if restore else 0) <= 0:
        return
    for a in accs:
        plain.add(a)
    pre.setdefault(start, []).append(f"\tadd\t{X}, r9")
    if restore:
        pre.setdefault(k, []).insert(0, f"\tadd\t{X}, r10" if NEG else f"\tsub.w\t{X}, {X}, r9")
    _st["groups"] += 1
    _st["accs"] += len(accs)
    _st["restores"] += restore
    if restore:
        w = why if not why.startswith("use:") else "use:" + re.sub(r"(\.w|\.n)$", "", why[4:])
        _why[w] += 1


_st = {"groups": 0, "accs": 0, "restores": 0, "tmp": 0, "rounds": 0, "fallback": 0}
_why = __import__("collections").Counter()


# ---- absolute registers across branches ----------------------------------
#
# The allocator above keeps a run inside a basic block. allocate_cfg lets
# a register stay absolute across labels and branches: for each register,
# every point where it matters gets a state (relative or absolute), chosen
# for the fewest bytes by a minimum cut:
#   - a load or store through X: its r9-relative size if relative, its own
#     if absolute
#   - add X, r9 (2 bytes) where X goes from relative to absolute,
#     sub.w X, X, r9 (4, or nothing if X is dead) where it goes back
#   - a branch and its label: the same state
#   - X relative wherever it is used other than as a base, at calls,
#     returns, labels reached other than by branches (function entries,
#     tables), and anything the rewriter doesn't follow
# The kernel finds the absolute registers by walking forward from a
# stopped task's pc (ofs_decode), now following branches. verify() runs
# the same walk on the output from every point where a register is
# absolute and live; where it can't find one the register is made
# relative there and the allocation done again.

TRACKED = ["r%d" % i for i in range(13) if i != 9] + ["lr"]
ALLMASK = sum(1 << regnum(r) for r in TRACKED)
INF = 1 << 30
TRANSPARENT = re.compile(r"^\.(cfi_\w+|loc|p2align|align|balign|thumb_func|type|global|globl|hidden|weak|"
                         r"size|fnstart|fnend|save|pad|setfp|cantunwind|movsp|vsave|syntax|thumb|file|"
                         r"ident|eabi_attribute|arch|fpu|cpu|local|protected|internal|arch_extension)$")
DEBUG_LABEL = re.compile(r"^\.L(VL|VU|BB|BE|FB|FE|CFI|text|etext|LST|ASF|frame|ecie|scie|SFDE|EFDE|"
                         r"debug|line|ASM|LLST|LLRL|RL|LVUS)")
TOKEN = re.compile(r"[A-Za-z_.$][\w.$]*|\d+[bf]\b")


def stop_use(it):
    """registers read where control leaves the code for good: a return
    reads the result and the registers it must keep for the caller, a
    tail call the arguments too; anything else everything"""
    lo, ops = re.sub(r"\.(w|n)$", "", it["lo"]), it["ops"]
    ret = bits(["r0", "r1", "r4", "r5", "r6", "r7", "r8", "r10", "r11", "lr"])
    if re.fullmatch(r"bx(" + COND + r")?", lo) and ops and reg(ops[0]) == "lr":
        return ret
    if re.fullmatch(r"b(" + COND + r")?", lo):
        return ret | bits(["r2", "r3"])
    m = PUSHPOP.match(lo) or LDM.match(lo)
    if m and m.group("op") in ("pop", "ldm") and (m.group("op") == "pop" or reg(ops[0].rstrip("!").strip()) == "sp"):
        try:
            lst = reglist(ops[-1])
        except Fail:
            return ALLMASK
        if "pc" in lst:
            return ret & ~bits(lst)
    mm = MEM.match(lo)
    if mm and mm.group("op") == "ldr" and ops and reg(ops[0]) == "pc" and len(ops) > 1 and \
            ops[1].replace(" ", "").startswith("[sp]"):
        return ret
    return ALLMASK


def bits(regs):
    m = 0
    for r in regs:
        n = regnum(r)
        if n is not None:
            m |= 1 << n
    return m


def control(it):
    """an instruction's control flow: (kind, target) with kind seq, b, bc
    (conditional), call, stop (no fall-through), cstop (a conditional
    return or the like), hard"""
    if it.get("hard"):
        return "hard", None
    lo, ops = re.sub(r"\.(w|n)$", "", it["lo"]), it["ops"]
    m = re.fullmatch(r"(b|bl|blx|bx|cbz|cbnz|tbb|tbh|svc|bkpt|udf)(" + COND + r")?", lo)
    if m:
        op, cond = m.group(1), m.group(2) or ""
        c = (cond and cond != "al") or it["init"]
        if op == "b":
            return ("bc" if c else "b"), (ops[0].strip() if ops else None)
        if op in ("cbz", "cbnz"):
            return "bc", (ops[1].strip() if len(ops) > 1 else None)
        if op in ("bl", "blx", "svc"):
            return "call", None
        return ("cstop" if c else "stop"), None
    if is_branch(it):
        c = it["init"]
        for rx in (MEM, LDM, PUSHPOP):
            mm = rx.match(lo)
            if mm and mm.group("cond"):
                c = True
        return ("cstop" if c else "stop"), None
    return "seq", None


def cfg(items):
    """labels, control flow and liveness. Returns a dict:
    ctl[k] (kind, target index or None), entry (indexes of labels that
    can be reached other than by a branch here), sig (labels that matter),
    live[k] (registers live before item k: a bit mask)"""
    n = len(items)
    names, nums = {}, {}
    for k, it in enumerate(items):
        if it["kind"] == "label":
            nm = it["text"][:-1]
            if nm.isdigit():
                nums.setdefault(nm, []).append(k)
            else:
                names[nm] = k

    def resolve(tok, k):
        m = re.fullmatch(r"(\d+)([bf])", tok or "")
        if m:
            lst = nums.get(m.group(1), [])
            c = [x for x in lst if (x < k if m.group(2) == "b" else x > k)]
            return (c[-1] if m.group(2) == "b" else c[0]) if c else None
        return names.get(tok)

    ctl = [None] * n
    branched, taken = set(), set()
    for k, it in enumerate(items):
        refs = []
        if it["kind"] == "insn":
            kind, tgt = control(it)
            t = None
            if kind in ("b", "bc"):
                t = resolve(tgt, k)
                if t is None:
                    kind = "stop" if kind == "b" else "cstop"
                else:
                    branched.add(t)
                    refs = [x for x in it["ops"][:-1]]
            else:
                refs = it["ops"]
            ctl[k] = (kind, t)
            refs = " ".join(refs)
        elif it["kind"] in ("raw", "sdir", "mline"):
            refs = strip_comment(it["text"])
        else:
            continue
        for tok in TOKEN.findall(refs):
            m = re.fullmatch(r"(\d+)([bf])", tok)
            if m:
                taken.update(nums.get(m.group(1), []))
            elif tok in names:
                taken.add(names[tok])
    entry = set()
    sig = set()
    for k, it in enumerate(items):
        if it["kind"] != "label":
            continue
        nm = it["text"][:-1]
        local = nm.startswith(".L") or nm.isdigit()
        if not local or (k in taken and not DEBUG_LABEL.match(nm)):
            entry.add(k)
            sig.add(k)
        elif k in branched:
            sig.add(k)
    # use/def and successors
    use, dfn, succ = [0] * n, [0] * n, [None] * n
    for k, it in enumerate(items):
        kind = it["kind"]
        if kind == "label":
            succ[k] = (k + 1,)
            continue
        if kind == "raw":
            d = it.get("dir")
            succ[k] = (k + 1,)
            if d is not None and not TRANSPARENT.match(d):
                use[k] = ALLMASK
            continue
        if kind != "insn":
            succ[k] = (k + 1,)
            use[k] = ALLMASK
            continue
        c, t = ctl[k]
        if c in ("stop", "cstop"):
            use[k] = stop_use(it)
        elif c == "hard":
            use[k] = ALLMASK
        elif c == "call":
            use[k] = bits(["r0", "r1", "r2", "r3"]) | bits(regs_in(it["ops"]))
            dfn[k] = bits(["r0", "r1", "r2", "r3", "r12", "lr"])
            if it["lo"].startswith("svc"):
                use[k] = ALLMASK
                dfn[k] = 1
        else:
            regs = regs_in(it["ops"])
            if "tadr" in it:
                d = set() if it["tadr"][1] else {it["tadr"][0]}
            else:
                d = {r for r in regs if r in TRACKED and kills(it, r)}
            use[k] = bits(regs - d)
            dfn[k] = bits(d)
            r = it.get("res")
            if isinstance(r, list):
                use[k] |= bits(res_regs(r) - regs) & ~dfn[k]
        if c == "stop":
            succ[k] = ()
        elif c == "b":
            succ[k] = (t,)
        elif c == "bc":
            succ[k] = (k + 1, t)
        else:
            succ[k] = (k + 1,)
    live = [0] * (n + 1)
    pred = [[] for _ in range(n + 1)]
    for k in range(n):
        for s2 in succ[k]:
            pred[s2].append(k)
    work = list(range(n))
    inq = [True] * n
    while work:
        k = work.pop()
        inq[k] = False
        out = 0
        for s2 in succ[k]:
            out |= live[s2]
        v = use[k] | (out & ~dfn[k])
        if v != live[k]:
            live[k] = v
            for p2 in pred[k]:
                if not inq[p2]:
                    inq[p2] = True
                    work.append(p2)
    return {"ctl": ctl, "entry": entry, "sig": sig, "live": live}


class Cut:
    """a minimum s-t cut (Dinic): node in S = relative, in T = absolute"""

    def __init__(self):
        self.adj = []           # node -> list of edge ids
        self.to, self.cap = [], []

    def node(self):
        self.adj.append([])
        return len(self.adj) - 1

    def edge(self, u, v, c):
        if c <= 0 or u == v:
            return
        self.adj[u].append(len(self.to))
        self.to.append(v)
        self.cap.append(c)
        self.adj[v].append(len(self.to))
        self.to.append(u)
        self.cap.append(0)

    def solve(self, s, t):
        to, cap, adj = self.to, self.cap, self.adj
        n = len(adj)
        while True:
            level = [-1] * n
            level[s] = 0
            q = [s]
            for u in q:
                for e in adj[u]:
                    if cap[e] > 0 and level[to[e]] < 0:
                        level[to[e]] = level[u] + 1
                        q.append(to[e])
            if level[t] < 0:
                break
            it = [0] * n
            while True:
                # an augmenting path, iteratively
                path, u = [], s
                while u != t:
                    while it[u] < len(adj[u]):
                        e = adj[u][it[u]]
                        if cap[e] > 0 and level[to[e]] == level[u] + 1:
                            break
                        it[u] += 1
                    else:
                        if not path:
                            u = None
                            break
                        level[u] = -1
                        e = path.pop()
                        u = to[e ^ 1]
                        it[u] += 1
                        continue
                    path.append(e)
                    u = to[e]
                if u is None:
                    break
                f = min(cap[e] for e in path)
                for e in path:
                    cap[e] -= f
                    cap[e ^ 1] += f
        # absolute: what can still reach t (the smallest such set)
        absn = [False] * n
        absn[t] = True
        q = [t]
        for v in q:
            for e in adj[v]:
                u = to[e]
                if not absn[u] and cap[e ^ 1] > 0:
                    absn[u] = True
                    q.append(u)
        return absn


def allocate_cfg(items, pre, plain, forced):
    """choose where each register is absolute (see above): fills pre and
    plain like allocate. Returns, per register, item index -> the nodes
    that decide its state there (for verify's corrections)"""
    info = cfg(items)
    ctl, entry, sig, live = info["ctl"], info["entry"], info["sig"], info["live"]
    n = len(items)
    # label groups: significant labels with nothing that matters between
    group = {}
    k = 0
    while k < n:
        if k in sig:
            j, last = k, k
            while j < n:
                it = items[j]
                if it["kind"] == "label":
                    if j in sig:
                        last = j
                    j += 1
                    continue
                if it["kind"] == "raw" and (it.get("dir") is None or TRANSPARENT.match(it["dir"])):
                    j += 1
                    continue
                break
            for x in range(k, last + 1):
                group[x] = (k, last)
            k = last + 1
        else:
            k += 1
    # loop depth: items between a backward branch and its target. Costs
    # are bytes weighted a little more inside loops, so where the bytes are
    # the same an add or sub.w goes outside the loop
    depth = [0] * (n + 2)
    for k in range(n):
        c = ctl[k]
        if c and c[0] in ("b", "bc") and c[1] is not None and c[1] <= k:
            depth[c[1]] += 1
            depth[k + 1] -= 1
    for k in range(1, n + 1):
        depth[k] += depth[k - 1]

    def w(k):
        return 16 + 2 * min(depth[min(k, n)], 3)

    cand = set()
    for it in items:
        if it["kind"] == "insn" and not it.get("hard"):
            a = access(it)
            if a and a[3] in TRACKED:
                cand.add(a[3])
            if "tadr" in it and not it["tadr"][1]:
                cand.add(it["tadr"][0])
    nodes_at = {}
    for X in TRACKED:
        if X not in cand:
            continue
        xb = 1 << regnum(X)
        g = Cut()
        S, T = g.node(), g.node()
        at = {}                 # item index -> nodes
        acc = {}                # access item -> node
        trans = []              # (u, v, add_at, sub_at, live)
        lab = {}                # group start -> node
        home = {}               # node -> the item it belongs to
        cur, cur_pos = None, 0

        def new(rel_cost=0, abs_cost=0):
            v = g.node()
            g.edge(v, T, rel_cost)
            g.edge(S, v, abs_cost)
            return v

        def link(v, v_idx):
            if cur is None:
                return
            lv = bool(live[cur_pos] & xb)
            trans.append((cur, v, v_idx, cur_pos, lv))
            g.edge(cur, v, 2 * w(v_idx))
            g.edge(v, cur, 4 * w(cur_pos) if lv else 0)

        def label_node(k2):
            k0 = group[k2][0]
            if k0 not in lab:
                gl = range(group[k2][0], group[k2][1] + 1)
                lab[k0] = new(0, INF if any(x in entry or (X, x) in forced for x in gl) else 0)
                home[lab[k0]] = k0
            return lab[k0]

        pending = []            # stretch items waiting for the next node
        for k in range(n):
            it = items[k]
            kind = it["kind"]
            if kind == "label":
                if k not in group:
                    continue
                if group[k][0] != k:
                    continue
                v = label_node(k)
                link(v, k)
                for p2 in pending:
                    at[p2] = (cur, v) if cur is not None else (v,)
                pending = []
                cur, cur_pos = v, group[k][1] + 1
                at[k] = (v,)
                continue
            if kind == "raw" and (it.get("dir") is None or TRANSPARENT.match(it["dir"])):
                continue
            if kind != "insn":
                v = new(0, INF)
                link(v, k)
                for p2 in pending:
                    at[p2] = (cur, v) if cur is not None else (v,)
                pending = []
                cur, cur_pos = v, k + 1
                at[k] = (v,)
                continue
            c, t = ctl[k]
            ops = it["ops"]
            regs = regs_in(ops)
            res = it.get("res")
            temp = isinstance(res, list) and X in res_regs(res) and X not in regs
            if (X, k) in forced:
                fr = True
            else:
                fr = False
            if "tadr" in it and it["tadr"][0] == X:
                v = new(0, INF if it["tadr"][1] or fr else 0)
                after = v if it["tadr"][1] else new(INF, 0)
            elif c in ("stop", "cstop", "hard", "call"):
                v = new(0, INF)
                after = None if c == "stop" else v
            elif c in ("b", "bc"):
                v = new(0, INF if X in regs or fr else 0)
                tl = label_node(t) if t in group else None
                if tl is None:
                    g.edge(S, v, INF)
                else:
                    g.edge(v, tl, INF)
                    g.edge(tl, v, INF)
                after = None if c == "b" else v
            else:
                a = access(it)
                e = eligible(it, a, X) if a else None
                if e and not temp:
                    oc, nc = old_cost(a, it) * w(k), new_cost(a) * w(k)
                    m = min(oc, nc)
                    v = new(oc - m, (nc - m) if not fr else INF)
                    acc[k] = v
                    after = new(0, INF) if e == "last" else v
                elif X in regs or temp:
                    if kills(it, X) and not temp:
                        v = new(0, INF if fr else 0)
                        after = new(0, INF)
                    else:
                        v = new(0, INF)
                        after = v
                else:
                    if (X, k) in forced:
                        v = new(0, INF)
                        after = v
                    else:
                        pending.append(k)
                        continue
            link(v, k)
            for p2 in pending:
                at[p2] = (cur, v) if cur is not None else (v,)
            pending = []
            at[k] = (v,)
            home.setdefault(v, k)
            cur, cur_pos = after, k + 1
        absn = g.solve(S, T)
        # corrections: a point decides by its own node, a point between
        # two by the later one (the add goes just before it)
        nodes_at[X] = {k2: {(X, home.get(vs[-1], k2))} for k2, vs in at.items()}
        for k2, v in acc.items():
            if absn[v]:
                plain.add(k2)
                _st["accs"] += 1
        for u, v, add_at, sub_at, lv in trans:
            if not absn[u] and absn[v]:
                pre.setdefault(add_at, []).append(f"\tadd\t{X}, r9")
                _st["groups"] += 1
            elif absn[u] and not absn[v] and lv:
                pre.setdefault(sub_at, []).insert(0, f"\tsub.w\t{X}, {X}, r9")
                _st["restores"] += 1
    return nodes_at


# ---- what ofs_decode sees ----------------------------------------------------
# The kernel's walk (rp2350-atrans.c), on the output text. Keep the two
# the same: the limits, the order (fall through first; a conditional
# branch's target pushed, last pushed first), the visited table.

DEC_BUDGET = 512        # instructions decoded (not counting it and nop)
DEC_STACK = 16          # pending branch targets
DEC_SEEN = 32           # (pc, registers explored) entries


def out_program(out, origin):
    """the output as a list of entries for the walk, the label -> entry
    index map, and per entry its item index"""
    P, labels = [], {}
    win = False
    insec = 0
    for line, k in zip(out, origin):
        st = strip_comment(line).strip()
        if not st:
            continue
        for s1 in split_statements(st):
            s1 = s1.strip()
            d = s1.split()[0].lower() if s1.startswith(".") else None
            if d == ".pushsection":
                insec += 1
                continue
            if d == ".popsection":
                insec -= 1
                continue
            if insec:
                continue
            m = LABEL_RE.match(s1)
            while m:
                nm = m.group(1)
                labels.setdefault(nm, len(P))
                if re.fullmatch(r"\.Lofs_w\d+_s", nm):
                    win = True
                elif re.fullmatch(r"\.Lofs_w\d+_e", nm):
                    win = False
                s1 = m.group(2).strip()
                m = LABEL_RE.match(s1)
            if not s1:
                continue
            if s1.startswith("."):
                if not TRANSPARENT.match(s1.split()[0].lower()):
                    P.append({"hard": True, "k": k, "win": win})
                continue
            parts = s1.split(None, 1)
            mn = parts[0]
            ops = split_operands(parts[1]) if len(parts) > 1 else []
            P.append({"hard": False, "mn": mn, "lo": mn.lower(), "ops": ops, "init": False,
                      "kind": "insn", "k": k, "win": win, "text": s1})
    return P, labels


def dec_info(e, labels):
    """(abs register or None, rel register or None, control, target,
    counted) for one output instruction"""
    lo, ops = e["lo"], e["ops"]
    lo2 = re.sub(r"\.(w|n)$", "", lo)
    ab = rel = None
    ctlk, tgt = "seq", None
    if lo2 in ("nop", ) or IT.match(lo2):
        return None, None, "seq", None, False
    m = re.fullmatch(r"(b|bl|blx|bx|cbz|cbnz|tbb|tbh|svc|bkpt|udf)(" + COND + r")?", lo2)
    if m:
        op, cond = m.group(1), m.group(2) or ""
        if op == "b":
            t = ops[0].strip() if ops else ""
            return None, None, ("bc" if cond and cond != "al" else "b"), labels.get(t, -1), True
        if op in ("cbz", "cbnz"):
            return None, None, "bc", labels.get(ops[1].strip() if len(ops) > 1 else "", -1), True
        return None, None, "stop", None, True
    if PLD.match(lo2):
        return None, None, "seq", None, True
    if is_branch(e):
        return None, None, "stop", None, True
    a = access(e)
    if a is not None:
        if a[3] not in ("sp", "pc", "r9"):
            ab = a[3]
    else:
        mm = MEM.match(lo2)
        if mm and mm.group("sz") in ("ex", "exb", "exh"):
            mem = None
            for x in range(1, len(ops)):
                try:
                    mem = parse_mem(",".join(ops[x:]))
                except Fail:
                    mem = None
                if mem:
                    break
            if mem and mem[0] not in ("sp", "pc", "r9"):
                ab = mem[0]
    r = [reg(o) for o in ops]
    if lo2 == "adr" or lo2 in ("add", "addw") and len(r) == 3 and r[1] == "pc" and ops[2].strip().startswith("#"):
        rel = r[0]
    elif lo2 == "add" and len(ops) == 2 and r[1] == "r9" and r[0] not in (None, "sp", "pc"):
        rel = r[0]
    elif lo2 == "add" and len(ops) == 3 and r[2] == "r9" and r[0] not in (None, "sp", "pc"):
        rel = r[0]
    elif lo2 == "sub" and len(ops) == 3 and r[2] == "r9" and r[0] == r[1] and r[0] not in (None, "sp", "pc"):
        ab = r[0]
    return ab, rel, ctlk, tgt, True


def dec_walk(P, D, start, want):
    """ofs_decode from entry start: the absolute registers it finds, or
    None where the walk can't tell (a branch out of this file, data)"""
    stack = [(start, ALLMASK)]
    seen = {}
    found = 0
    budget = DEC_BUDGET

    def visit(p, op):
        if p in seen:
            o2 = op & ~seen[p]
            seen[p] |= op
            return o2
        if len(seen) < DEC_SEEN:
            seen[p] = op
        return op

    while stack:
        p, op = stack.pop()
        op = visit(p, op & ~found)
        while op:
            if p >= len(P) or p < 0 or P[p]["hard"]:
                return None
            ab, rel, c, t, cnt = D[p]
            if cnt:
                budget -= 1
                if budget < 0:
                    return found
            if ab is not None:
                b = 1 << regnum(ab)
                if op & b:
                    found |= b
                    if want & ~found == 0:
                        return found
            if ab is not None:
                op &= ~(1 << regnum(ab))
            if rel is not None:
                op &= ~(1 << regnum(rel))
            op &= ~found
            if c == "stop":
                break
            if c == "b":
                if t < 0:
                    return None
                p = t
                op = visit(p, op)
                continue
            if c == "bc":
                if t < 0:
                    return None
                if len(stack) >= DEC_STACK:
                    return found
                stack.append((t, op))
            p += 1
    return found


def verify(out, origin):
    """from every point where some register is absolute and live (and not
    inside a window), does ofs_decode find it? The misses, as (register,
    item index) pairs"""
    P, labels = out_program(out, origin)
    n = len(P)
    D = [None if e["hard"] else dec_info(e, labels) for e in P]
    # absolute data registers before each entry (forward), live registers
    # (backward)
    succ = []
    use, dfn = [0] * n, [0] * n
    gen, kill = [0] * n, [0] * n
    for i, e in enumerate(P):
        if e["hard"]:
            succ.append((i + 1,) if i + 1 < n else ())
            use[i] = ALLMASK
            kill[i] = ALLMASK
            continue
        ab, rel, c, t, cnt = D[i]
        lo2 = re.sub(r"\.(w|n)$", "", e["lo"])
        call = re.fullmatch(r"(bl|blx|svc)(" + COND + r")?", lo2) is not None
        if call:
            s2 = (i + 1,) if i + 1 < n else ()
        elif c == "stop":
            s2 = ()
        elif c == "b":
            s2 = (t,) if t >= 0 else ()
        elif c == "bc":
            s2 = ((i + 1,) if i + 1 < n else ()) + ((t,) if t >= 0 else ())
        else:
            s2 = (i + 1,) if i + 1 < n else ()
        succ.append(s2)
        regs = regs_in(e["ops"])
        if call and lo2.startswith("svc"):
            use[i] = ALLMASK
            dfn[i] = kill[i] = 1
        elif call:
            use[i] = bits(["r0", "r1", "r2", "r3"]) | bits(regs)
            dfn[i] = bits(["r0", "r1", "r2", "r3", "r12", "lr"])
            kill[i] = dfn[i]
        elif c == "stop" or (c in ("b", "bc") and t < 0):
            use[i] = stop_use(e)
        else:
            d = {r for r in regs if r in TRACKED and kills(e, r)}
            use[i] = bits(regs - d)
            dfn[i] = bits(d)
            kill[i] = dfn[i]
            a = access(e)
            if a is not None and a[1] in ("ldr", "ldm") and not a[6]:
                kill[i] |= bits(a[4])       # a load into its own base too
            mx = MEM.match(lo2)
            if mx and mx.group("op") == "ldr" and mx.group("sz") in ("ex", "exb", "exh") and \
                    not mx.group("cond") and e["ops"] and reg(e["ops"][0]):
                kill[i] |= bits([reg(e["ops"][0])])
            if rel is not None:
                kill[i] |= 1 << regnum(rel)
            if ab is not None and lo2 == "sub":
                kill[i] |= 1 << regnum(ab)
            if lo2 == "add" and rel is not None and len(e["ops"]) == 2 or \
                    lo2 == "add" and rel is not None and reg(e["ops"][1]) == rel:
                gen[i] = 1 << regnum(rel)
    pred = [[] for _ in range(n)]
    for i in range(n):
        for s2 in succ[i]:
            pred[s2].append(i)
    live = [0] * (n + 1)
    work, inq = list(range(n)), [True] * n
    while work:
        i = work.pop()
        inq[i] = False
        o = 0
        for s2 in succ[i]:
            o |= live[s2]
        v = use[i] | (o & ~dfn[i])
        if v != live[i]:
            live[i] = v
            for p2 in pred[i]:
                if not inq[p2]:
                    inq[p2] = True
                    work.append(p2)
    absin = [0] * n
    work, inq = list(range(n - 1, -1, -1)), [True] * n
    while work:
        i = work.pop()
        inq[i] = False
        o = (absin[i] & ~kill[i]) | gen[i]
        for s2 in succ[i]:
            if absin[s2] | o != absin[s2]:
                absin[s2] |= o
                if not inq[s2]:
                    inq[s2] = True
                    work.append(s2)
    bad = []
    for i in range(n):
        want = absin[i] & live[i]
        if not want or P[i]["win"] or P[i]["hard"]:
            continue
        f = dec_walk(P, D, i, want)
        miss = want & ~(f or 0)
        if miss:
            for X in TRACKED:
                if miss & (1 << regnum(X)):
                    bad.append((X, P[i]["k"]))
    return bad


def macro_line(st):
    if st.endswith(":") or st.startswith("."):
        return
    mn = st.split(None, 1)[0].lower()
    rest = st[len(mn):]
    if re.match(r"^(ldr|str|ldm|stm|ld|st)", mn):
        if re.search(r"\[\s*sp\b", rest) or re.match(r"^(ldm|stm)\w*\s+sp", mn + " " + rest.strip()):
            return
        raise Fail("memory access in a macro body")
    if re.match(r"^(push|pop)", mn):
        if re.search(r"\b(r9|sb|v6)\b", rest):
            raise Fail("r9 in a macro body")
        return
    if re.search(r"\b(sp|r9|sb|v6|r13)\b", rest):
        raise Fail("sp or r9 in a macro body")


def rw_insn(lo, mn, ops, cbz, _):
    if IT.match(lo):
        return []                                   # gas rebuilds IT blocks
    if PLD.match(lo):
        return []                                   # prefetch: dropped
    if lo in ("tbb", "tbb.w") and ops and ops[0].replace(" ", "").lower().startswith("[pc,"):
        return "tbb"
    if cbz and lo in ("cbz", "cbnz"):
        return ("cbz",)
    m = MEM.match(lo)
    if m:
        op, sz, cond = m.group("op"), m.group("sz") or "", m.group("cond") or ""
        if sz in ("ex", "exb", "exh"):
            return rw_excl(op, sz, cond, ops)
        if sz == "d":
            if len(ops) >= 2 and reg(ops[1]) is None:
                # ldrd r0, [..] (pre-UAL, gcc's): r0 and r1
                rt = reg(ops[0])
                rt2 = "r%d" % (regnum(rt) + 1)
                memtext = ",".join(ops[1:])
            else:
                rt, rt2 = reg(ops[0]), reg(ops[1])
                memtext = ",".join(ops[2:])
            mem = parse_mem(memtext)
            if mem is None:
                if memtext.strip().startswith("["):
                    raise Fail("unparsed memory operand")
                return None                         # literal
            return rw_dual(op, cond, rt, rt2, mem)
        if len(ops) < 2:
            raise Fail("bad load/store")
        mem = parse_mem(",".join(ops[1:]))
        if mem is None:
            if ",".join(ops[1:]).strip().startswith("["):
                raise Fail("unparsed memory operand")
            if op == "ldr" and reg(ops[0]) == "r9":
                raise Fail("load into r9")
            return None                             # literal / pc-relative
        if reg(ops[0]) is None:
            raise Fail("bad transfer register")
        return rw_single(op, sz, cond, [reg(ops[0])], mem)
    m = LDM.match(lo)
    if m:
        return rw_ldm(m.group("op"), m.group("mode") or "ia", m.group("cond") or "", ops)
    m = PUSHPOP.match(lo)
    if m:
        regs = reglist(ops[0])
        if m.group("op") == "pop" and "r9" in regs:
            return rw_pop(m.group("cond") or "", regs)
        return None
    if re.match(r"^(vldr|vstr|vldm|vstm|vpush|vpop|ldc|stc|mrc|mcr|ldrt|strt|ldaex|stlex|lda|stl)", lo):
        raise Fail("unsupported instruction")
    return rw_other(mn, ops)


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    cbz = "--cbz" in sys.argv
    src, dst = args
    with open(src, errors="surrogateescape") as f:
        lines = f.readlines()
    if any(ln.strip() == "@ offset-verbatim" for ln in lines):
        # hand-written offset code (offset/lib/*.S): its own windows
        with open(dst, "w", errors="surrogateescape") as f:
            f.write("".join(lines))
        return
    out, errs = rewrite(lines, src, cbz, absmode="--noabs" not in sys.argv)
    if os.environ.get("OFS_STATS"):
        with open(os.environ["OFS_STATS"], "a") as f:
            f.write("%s %d %d %d %s\n" % (src, _st["groups"], _st["accs"], _st["restores"],
                                           ",".join("%s=%d" % kv for kv in _why.items())))
    if errs:
        for e in errs:
            print(e, file=sys.stderr)
        sys.exit(1)
    with open(dst, "w", errors="surrogateescape") as f:
        f.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
