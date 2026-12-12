"""Make a startup fixup list from GNU ld --emit-relocs and the static GOT."""
from pathlib import Path
import struct
import sys

path = Path(sys.argv[1])
image = bytearray(path.read_bytes())
unpack = lambda fmt, pos: struct.unpack_from("<" + fmt, image, pos)
table, = unpack("I", 32)
stride, count, names = unpack("HHH", 46)
sections = [unpack("10I", table + i * stride) for i in range(count)]
strings = sections[names][4]
by_name = {}
for section in sections:
    pos = strings + section[0]
    by_name[image[pos:image.index(0, pos)].decode()] = section
base = 0x11010000
got = by_name[".got"]
if got[3] != base:
    sys.exit("GOT must be first in the slot")
# GNU ld synthesizes GOT entries without emitting individual relocations.
locations = set()
def record(va, pos):
    value, = unpack("I", pos)
    if base <= value < 0x11400000:
        if not base <= va < 0x11400000 or va % 4:
            sys.exit(f"private address in shared or unaligned word at {va:#x}")
        locations.add(va - base)

for off in range(0, got[5], 4):
    record(base + off, got[4] + off)
for rel in sections:
    if rel[1] != 9:  # SHT_REL
        continue
    target = sections[rel[7]]
    if not target[2] & 2:  # SHF_ALLOC
        continue
    for pos in range(rel[4], rel[4] + rel[5], 8):
        va, info = unpack("II", pos)
        kind = info & 255
        if kind == 2:  # R_ARM_ABS32
            record(va, target[4] + va - target[3])
        elif kind not in (10, 26, 30, 42):  # THM_CALL, GOT_BREL, THM_JUMP24, PREL31
            sys.exit(f"unexpected ARM relocation {kind} at {va:#x}")
fix = by_name[".fixups"]
if not locations or 4 * (len(locations) + 1) > fix[5]:
    sys.exit("invalid slot fixup count")
struct.pack_into("<I" + "I" * len(locations), image, fix[4], len(locations), *sorted(locations))
path.write_bytes(image)
print(f"{path.name}: {len(locations)} private pointer fixups")
