#!/usr/bin/env python3
"""After the final link of an offset program (offset-gcc, -Wl,--emit-relocs):
find every place that holds an absolute address of the text (function
pointers in data, literal-pool words in the code), write them into a table
section the kernel's loader reads (sh_type SHT_OFFSET_REL), and drop the
relocation sections.

The text is linked at 0x11C00000 and the loader puts it anywhere, so every
word that holds a text address gets the text's displacement added: in the
text once, when it is loaded, and in each process's data at exec. Data
addresses need nothing: they are offsets (the data window's addresses).

It also copies the absolute windows the rewriter listed in .offset_abs
(offset-rewrite.py): text ranges where a register holds an absolute address,
which the kernel rebases when it moves a process stopped inside one.

Table (little-endian u32): magic 'OFS2', nsites, text start, text end,
nwindows, then `nsites` site addresses (link-time vaddrs, in the text or the
data segment), then `nwindows` x (start, end, register mask), sorted.

Refused: MOVW/MOVT or relative relocations between the text and the data
(-mword-relocations keeps gcc to words; hand-written assembly may not).

Usage: offset-postlink.py ELF [--keep-relocs]
"""
import os
import struct
import subprocess
import sys

SHT_REL, SHT_RELA, SHT_OFFSET_REL = 9, 4, 0x6F465301
SHF_ALLOC = 2
R_ARM_ABS32, R_ARM_REL32, R_ARM_TARGET1, R_ARM_PREL31 = 2, 3, 38, 42
MOVWT = {43, 44, 45, 46, 47, 48, 49, 50}
TEXT_LO, TEXT_HI = 0x11C00000, 0x12000000
OBJCOPY = os.environ.get("OFFSET_OBJCOPY", "arm-atrans-linux-musleabi-objcopy")


def die(msg):
    print("offset-postlink: " + msg, file=sys.stderr)
    sys.exit(1)


def sections(b):
    e_shoff, = struct.unpack_from("<I", b, 0x20)
    e_shentsize, e_shnum, e_shstrndx = struct.unpack_from("<HHH", b, 0x2E)
    out = []
    for i in range(e_shnum):
        out.append(list(struct.unpack_from("<10I", b, e_shoff + i * e_shentsize)))
    names = out[e_shstrndx]
    for s in out:
        n = b[names[4] + s[0]:b.index(b"\0", names[4] + s[0])].decode()
        s.append(n)
    return out, e_shstrndx


def segments(b):
    e_phoff, = struct.unpack_from("<I", b, 0x1C)
    e_phentsize, e_phnum = struct.unpack_from("<HH", b, 0x2A)
    return [struct.unpack_from("<8I", b, e_phoff + i * e_phentsize) for i in range(e_phnum)]


def main():
    path = sys.argv[1]
    b = open(path, "rb").read()
    if b[:4] != b"\x7fELF" or b[4] != 1:
        die(path + ": not an ELF32 file")
    secs, shstrndx = sections(b)
    if any(s[1] == SHT_OFFSET_REL for s in secs):
        return                              # done already
    segs = [p for p in segments(b) if p[0] == 1]
    text = [p for p in segs if TEXT_LO <= p[2] < TEXT_HI]
    if not text:
        die(path + ": no text segment at 0x11C00000")
    tlo = min(p[2] for p in text)
    thi = max(p[2] + p[5] for p in text)

    def file_off(va):
        for p in segs:
            if p[2] <= va < p[2] + p[4]:
                return p[1] + va - p[2]
        return None

    def in_text(va):
        return tlo <= va <= thi            # (end inclusive: end symbols)

    sites, errs = [], []
    for s in secs:
        if s[1] not in (SHT_REL, SHT_RELA):
            continue
        tgt = secs[s[7]]                    # sh_info: the section relocated
        if not (tgt[2] & SHF_ALLOC):
            continue
        symtab = secs[s[6]]
        ent = 8 if s[1] == SHT_REL else 12
        for k in range(s[5] // ent):
            r_off, r_info = struct.unpack_from("<II", b, s[4] + k * ent)
            typ, symi = r_info & 0xFF, r_info >> 8
            sym_val, = struct.unpack_from("<I", b, symtab[4] + symi * 16 + 4)
            if typ in (R_ARM_ABS32, R_ARM_TARGET1):
                fo = file_off(r_off)
                if fo is None:
                    continue                # in bss: nothing stored
                v, = struct.unpack_from("<I", b, fo)
                if in_text(v & ~1):
                    sites.append(r_off)
            elif typ in MOVWT:
                if in_text(sym_val & ~1):
                    errs.append(f"{tgt[-1]}+{r_off:#x}: MOVW/MOVT of a text address (type {typ})")
            elif typ in (R_ARM_REL32, R_ARM_PREL31):
                if in_text(r_off) != in_text(sym_val & ~1) and sym_val:
                    errs.append(f"{tgt[-1]}+{r_off:#x}: relative relocation between text and data")
    if errs:
        for e in errs[:20]:
            print("offset-postlink: " + path + ": " + e, file=sys.stderr)
        sys.exit(1)
    sites = sorted(set(sites))
    wins = []
    for s in secs:
        if s[-1] == ".offset_abs":
            for k in range(s[5] // 12):
                a, e, m = struct.unpack_from("<III", b, s[4] + k * 12)
                if a and e > a:
                    if not (in_text(a) and in_text(e)):
                        die(f"{path}: absolute window {a:#x}-{e:#x} outside the text")
                    wins.append((a, e, m))
    wins.sort()
    # drop the relocation sections, then append the table
    if "--keep-relocs" not in sys.argv:
        subprocess.run([OBJCOPY, "--remove-section=.rel.*", "--remove-section=.rela.*",
                        "--remove-section=.offset_abs", path], check=True)
        b = open(path, "rb").read()
        secs, shstrndx = sections(b)
    table = struct.pack("<4sIIII", b"OFS2", len(sites), tlo, thi, len(wins)) + \
        b"".join(struct.pack("<I", x) for x in sites) + b"".join(struct.pack("<III", *w) for w in wins)
    e_shentsize, = struct.unpack_from("<H", b, 0x2E)
    strtab = secs[shstrndx]
    oldstr = b[strtab[4]:strtab[4] + strtab[5]]
    name_off = len(oldstr)
    newstr = oldstr + b".offset.rel\0"
    out = bytearray(b)
    while len(out) % 4:
        out += b"\0"
    t_off = len(out)
    out += table
    s_off = len(out)
    out += newstr
    while len(out) % 4:
        out += b"\0"
    sh_off = len(out)
    for i, s in enumerate(secs):
        f = s[:10]
        if i == shstrndx:
            f[4], f[5] = s_off, len(newstr)
        out += struct.pack("<10I", *f)
    out += struct.pack("<10I", name_off, SHT_OFFSET_REL, 0, 0, t_off, len(table), 0, 0, 4, 4)
    struct.pack_into("<I", out, 0x20, sh_off)
    struct.pack_into("<H", out, 0x30, len(secs) + 1)
    open(path, "wb").write(out)


if __name__ == "__main__":
    main()
