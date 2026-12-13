# SPDX-License-Identifier: MIT
from math import pi, sin


def build(out, words):
    # Direct HDMA channel 1 writes BG1 scroll twice per line. Use the same
    # offsets in the sprite projection to keep the cars glued to bends.
    bends = bytearray()
    for bend in range(-56, 57):
        offsets = [round(-bend * (max(0, 107 - y) / 107) ** 2) for y in range(128)]
        bends += (
            bytes([96, 0, 0, 255]) + words(offsets[:127]) + bytes([1]) + words(offsets[-1:]) + bytes([0])
        )
    assert len(bends) == 262 * 113
    (out / "bends.bin").write_bytes(bends)
    cells = (0, 4, 8, 12, 64, 68, 72, 76)
    (out / "heights.bin").write_bytes(bytes(cells[min(7, (d + 4) // 8)] for d in range(128)))
    depths = [max(1, round(147 * 56 / (56 + i) - 25)) for i in range(256)]
    # One sector is 768 steps of 256 distance units. All three start and
    # finish straight, with quicker transitions later in the race.
    curves = []
    for sector in range(3):
        for i in range(768):
            t = i / 768
            curve = sin(2 * pi * t * (2 + sector)) * 0.72 + sin(2 * pi * t * (5 + sector)) * 0.28
            curves.append(56 + round(56 * curve * min(1, i / 65, (767 - i) / 65)))
    (out / "tables.bin").write_bytes(bytes(depths + curves))
