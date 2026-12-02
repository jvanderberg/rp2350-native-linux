#!/usr/bin/env python3
"""mkobj.py OUT.o: a hand-made ELF32 ARM relocatable object (no assembler).

Spike for the Rust-subset compiler plan: does the board's tcc link an
object written by our own ELF writer? The object holds what a direct
Thumb-2 backend would emit:

  .text    main (Thumb, bit 0 set): puts(msg); return fnp(c_helper(6), *counter_p)
           rs_add(a, b): a + b, called back from C and through fnp (blx)
  .rodata  msg
  .data    counter = 0, counter_p = &counter, fnp = rs_add (R_ARM_ABS32)
  .rel.text, .rel.data  R_ARM_THM_MOVW_ABS_NC / MOVT_ABS / THM_CALL / ABS32
  .ARM.attributes        v7-M, Thumb-2, no FP (the ATRANS contract)
  $t / $d mapping symbols

c_helper(x) in C returns rs_add(x * 7, 0), so the call goes both ways.
Expected: prints the message and exits with 42.
"""
import struct
import sys

R_ARM_ABS32 = 2
R_ARM_THM_CALL = 10
R_ARM_THM_MOVW_ABS_NC = 47
R_ARM_THM_MOVT_ABS = 48


def t32(hw1, hw2):
    return struct.pack("<HH", hw1, hw2)


def t16(hw):
    return struct.pack("<H", hw)


BL_REL = t32(0xF7FF, 0xFFFE)  # bl . with the REL addend -4, as gas writes it

# main
text = b""
text += t16(0xB510)                 # 0: push {r4, lr}
text += t32(0xF240, 0x0000)         # 2: movw r0, #:lower16:msg
text += t32(0xF2C0, 0x0000)         # 6: movt r0, #:upper16:msg
text += BL_REL                      # 10: bl puts
text += t16(0x2006)                 # 14: movs r0, #6
text += BL_REL                      # 16: bl c_helper
text += t32(0xF240, 0x0004 | 1 << 8)  # 20: movw r1, #:lower16:counter_p (addend 4 in imm)
text += t32(0xF2C0, 0x0004 | 1 << 8)  # 24: movt r1, #:upper16:counter_p (REL: same addend)
text += t16(0x6809)                 # 28: ldr r1, [r1]   (r1 = counter_p)
text += t16(0x6809)                 # 30: ldr r1, [r1]   (r1 = counter = 0)
text += t32(0xF240, 0x0008 | 2 << 8)  # 32: movw r2, #:lower16:fnp (.data + 8)
text += t32(0xF2C0, 0x0008 | 2 << 8)  # 36: movt r2, #:upper16:fnp
text += t16(0x6812)                 # 40: ldr r2, [r2]   (r2 = &rs_add, Thumb bit set?)
text += t16(0x4790)                 # 42: blx r2         rs_add(r0, r1): a vtable-style call
text += t16(0xBD10)                 # 44: pop {r4, pc}
text += t16(0xBF00)                 # 46: nop (align)
rs_add_off = len(text)              # 36
text += t16(0x1840)                 # adds r0, r0, r1
text += t16(0x4770)                 # bx lr

rodata = b"hello from a hand-made Thumb-2 object\0"
rodata += b"\0" * (-len(rodata) % 4)
data = struct.pack("<III", 0, 0, 0)  # counter, counter_p, fnp (relocated)

# strings
strtab = b"\0"
def sname(n):
    global strtab
    off = len(strtab)
    strtab += n.encode() + b"\0"
    return off

# symbols: (name, value, size, info, shndx)
STB_LOCAL, STB_GLOBAL = 0, 1
STT_NOTYPE, STT_OBJECT, STT_FUNC, STT_SECTION = 0, 1, 2, 3
def info(b, t):
    return b << 4 | t

syms = [(0, 0, 0, 0, 0)]
syms.append((0, 0, 0, info(STB_LOCAL, STT_SECTION), 1))       # 1 .text
syms.append((0, 0, 0, info(STB_LOCAL, STT_SECTION), 2))       # 2 .rodata
syms.append((0, 0, 0, info(STB_LOCAL, STT_SECTION), 3))       # 3 .data
syms.append((sname("$t"), 0, 0, info(STB_LOCAL, STT_NOTYPE), 1))  # 4
syms.append((sname("$d"), 0, 0, info(STB_LOCAL, STT_NOTYPE), 2))  # 5
syms.append((sname("$d"), 0, 0, info(STB_LOCAL, STT_NOTYPE), 3))  # 6
first_global = len(syms)
syms.append((sname("main"), 0 | 1, 46, info(STB_GLOBAL, STT_FUNC), 1))     # 7
syms.append((sname("rs_add"), rs_add_off | 1, 4, info(STB_GLOBAL, STT_FUNC), 1))  # 8
syms.append((sname("puts"), 0, 0, info(STB_GLOBAL, STT_NOTYPE), 0))        # 9
syms.append((sname("c_helper"), 0, 0, info(STB_GLOBAL, STT_NOTYPE), 0))    # 10
syms.append((sname("counter"), 0, 4, info(STB_GLOBAL, STT_OBJECT), 3))     # 11
syms.append((sname("counter_p"), 4, 4, info(STB_GLOBAL, STT_OBJECT), 3))   # 12
symtab = b"".join(struct.pack("<IIIBBH", n, v, s, i, 0, x) for n, v, s, i, x in syms)

def rel(off, sym, typ):
    return struct.pack("<II", off, sym << 8 | typ)

rel_text = (rel(2, 2, R_ARM_THM_MOVW_ABS_NC) + rel(6, 2, R_ARM_THM_MOVT_ABS)
            + rel(10, 9, R_ARM_THM_CALL) + rel(16, 10, R_ARM_THM_CALL)
            + rel(20, 3, R_ARM_THM_MOVW_ABS_NC) + rel(24, 3, R_ARM_THM_MOVT_ABS)
            + rel(32, 3, R_ARM_THM_MOVW_ABS_NC) + rel(36, 3, R_ARM_THM_MOVT_ABS))
rel_data = (rel(4, 3, R_ARM_ABS32)  # counter_p = .data + 0 (addend in place: 0)
            + rel(8, 8, R_ARM_ABS32))  # fnp = rs_add: must keep the Thumb bit

# .ARM.attributes: Tag_CPU_name "7-M", Tag_CPU_arch v7 (10), profile 'M',
# ARM_ISA_use 0, THUMB_ISA_use 2 (Thumb-2), FP none (not emitted), ABI_VFP_args 0
sub = b"\x05" + b"7-M\0" + bytes([6, 10, 7, ord("M"), 8, 0, 9, 2])
file_attr = b"\x01" + struct.pack("<I", 5 + len(sub)) + sub
vendor = b"aeabi\0" + file_attr
attrs = b"A" + struct.pack("<I", 4 + len(vendor)) + vendor

shstrtab = b"\0"
def shname(n):
    global shstrtab
    off = len(shstrtab)
    shstrtab += n.encode() + b"\0"
    return off

SHT_PROGBITS, SHT_SYMTAB, SHT_STRTAB, SHT_REL = 1, 2, 3, 9
SHT_ARM_ATTRIBUTES = 0x70000003
SHF_WRITE, SHF_ALLOC, SHF_EXEC = 1, 2, 4

# (name, type, flags, data, link, info, align, entsize)
secs = [
    (".text", SHT_PROGBITS, SHF_ALLOC | SHF_EXEC, text, 0, 0, 4, 0),
    (".rodata", SHT_PROGBITS, SHF_ALLOC, rodata, 0, 0, 4, 0),
    (".data", SHT_PROGBITS, SHF_ALLOC | SHF_WRITE, data, 0, 0, 4, 0),
    (".rel.text", SHT_REL, 0, rel_text, 6, 1, 4, 8),
    (".rel.data", SHT_REL, 0, rel_data, 6, 3, 4, 8),
    (".symtab", SHT_SYMTAB, 0, symtab, 7, first_global, 4, 16),
    (".strtab", SHT_STRTAB, 0, strtab, 0, 0, 1, 0),
    (".ARM.attributes", SHT_ARM_ATTRIBUTES, 0, attrs, 0, 0, 1, 0),
    (".shstrtab", SHT_STRTAB, 0, None, 0, 0, 1, 0),
]
names = [shname(s[0]) for s in secs]
secs[-1] = secs[-1][:3] + (shstrtab,) + secs[-1][4:]

body = b""
offs = []
pos = 52
for s in secs:
    pad = -pos % max(s[6], 1)
    body += b"\0" * pad
    pos += pad
    offs.append(pos)
    body += s[3]
    pos += len(s[3])
pad = -pos % 4
body += b"\0" * pad
shoff = pos + pad

shdrs = struct.pack("<10I", *([0] * 10))
for i, s in enumerate(secs):
    shdrs += struct.pack("<10I", names[i], s[1], s[2], 0, offs[i], len(s[3]),
                         s[4], s[5], s[6], s[7])

ehdr = struct.pack("<16sHHIIIIIHHHHHH",
                   b"\x7fELF\x01\x01\x01" + b"\0" * 9,
                   1, 40, 1, 0, 0, shoff, 0x05000000,  # ET_REL, EM_ARM, EABI5
                   52, 0, 0, 40, len(secs) + 1, len(secs))
with open(sys.argv[1], "wb") as f:
    f.write(ehdr + body + shdrs)
