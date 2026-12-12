"""Relax global-address literals to ADDW from r9 in a small static Thumb image."""
from pathlib import Path
import re
import struct
import subprocess
import sys


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def prepare(source, dest):
    # Reserve exactly four bytes at each literal load. Relaxation then leaves
    # branches, IT blocks, PC-relative offsets and debug addresses unchanged.
    asm = Path(source).read_text()
    asm = re.sub(r'(?m)^(\s*ldr)(\s+\w+,\s*\.L)', r'\1.w\2', asm)
    Path(dest).write_text(asm)


def pack(elf, objdump, objcopy):
    def dump(option):
        return subprocess.check_output([objdump, option, elf], text=True)

    def extract(name):
        out = name + '.bin'
        subprocess.run([objcopy, '-O', 'binary', '-j', '.' + name, elf, out], check=True)
        return bytearray(Path(out).read_bytes())

    text = extract('text')
    data = extract('data')
    literals = set()
    fixes = []
    section = None
    for line in dump('-r').splitlines():
        if line.startswith('RELOCATION RECORDS FOR'):
            section = line.split('[')[1].split(']')[0]
        elif re.match(r'^[0-9a-fA-F]+\s', line):
            offset, kind, target = line.split()
            off = int(offset, 16)
            require(kind == 'R_ARM_ABS32' and target in ('.bss', '.data'), line)
            require(off % 4 == 0, line)
            if section == '.text':
                literals.add(off)
            else:
                require(section == '.data' and off + 4 <= len(data), line)
                require(struct.unpack_from('<I', data, off)[0] < 4096, line)
                fixes.append(off)

    used = set()
    for line in dump('-d').splitlines():
        match = re.match(r'\s*([0-9a-f]+):\s+(f8df|f85f)\s+([0-9a-f]{4})\s+ldr\.w\s', line)
        if not match:
            continue
        addr, op, arg = (int(v, 16) for v in match.groups())
        pos = addr - 0x11c00000
        pool = ((pos + 4) & ~3) + (1 if op == 0xf8df else -1) * (arg & 4095)
        if pool not in literals:
            continue
        reg = arg >> 12
        imm = struct.unpack_from('<I', text, pool)[0]
        require(reg not in (9, 13, 15) and imm < 4096, line)
        # ADDW Rd,r9,#i:imm3:imm8, without changing flags.
        struct.pack_into('<HH', text, pos, 0xf209 | ((imm >> 11) << 10),
                         ((imm >> 8 & 7) << 12) | (reg << 8) | (imm & 255))
        used.add(pool)
    require(used == literals, f'unhandled global literals {literals - used}')
    Path('user.bin').write_bytes(text)
    Path('fixups.bin').write_bytes(b''.join(struct.pack('<I', off) for off in fixes))
    print(f'{len(text)} bytes shared, {len(data)} initialized, '
          f'{len(used)} global literals, {len(fixes)} private pointer fixups')


if __name__ == '__main__':
    if sys.argv[1] == 'prepare':
        prepare(*sys.argv[2:])
    else:
        pack(*sys.argv[1:])
