#!/usr/bin/env python3
"""Exercise check-atrans.py on a built, unstripped hybrid-test and bad variants."""
from pathlib import Path
import runpy
import struct
import sys
import tempfile

checker = runpy.run_path(str(Path(__file__).resolve().parents[1] / "check-atrans.py"))
binary = Path(sys.argv[1])
errors, summary = checker["check"](binary)
if errors or not summary.startswith("v4 r9:"):
    sys.exit(f"unexpected hybrid ELF: {summary} {errors}")

image = binary.read_bytes()
headers = checker["elf_info"](binary)["phs"]
index, = [i for i, ph in enumerate(headers) if ph[0] == 1 and ph[6] == 0x10000006]
slot = struct.unpack_from("<I", image, 28)[0] + 32 * index
cases = {
    "address": (slot + 8, 0x11008000),
    "initialized": (slot + 16, 1),
    "size": (slot + 20, 8192),
    "permissions": (slot + 24, 0x10000007),
    "entry": (24, 0x11004001),
}
with tempfile.TemporaryDirectory() as tmp:
    for name, (offset, value) in cases.items():
        data = bytearray(image)
        struct.pack_into("<I", data, offset, value)
        path = Path(tmp) / name
        path.write_bytes(data)
        errors, _ = checker["check"](path)
        if "invalid v4 private slot or entry" not in errors:
            sys.exit(f"missing diagnostic for {name}: {errors}")
print("hybrid ELF check passed")
