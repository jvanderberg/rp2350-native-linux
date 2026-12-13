# SPDX-License-Identifier: MIT
"""Pixel art, planar tiles and perspective tables for Coral Rush."""

import sys
from math import sin
from pathlib import Path
from random import Random
from struct import pack

from PIL import Image, ImageDraw

out = Path(sys.argv[1])
rng = Random(86)


def words(values):
    return b"".join(pack("<H", n & 65535) for n in values)


def planar(im, planes=4):
    for y in range(0, im.height, 8):
        for x in range(0, im.width, 8):
            tile = bytearray(planes * 8)
            for j in range(8):
                for i in range(8):
                    c = im.getpixel((x + i, y + j))
                    for b in range(planes):
                        tile[16 * (b // 2) + 2 * j + b % 2] |= ((c >> b) & 1) << (7 - i)
            yield bytes(tile)


def rgb(s):
    return sum((int(s[i : i + 2], 16) >> 3) << (5 * (i // 2)) for i in (0, 2, 4))


def colors(s):
    return [rgb(c) for c in s.split()]


# A small block typeface. Each row is a five-bit mask.
glyphs = {
    "A": "0e11111f111111",
    "B": "1e11111e11111e",
    "C": "0f10101010100f",
    "D": "1e11111111111e",
    "E": "1f10101e10101f",
    "F": "1f10101e101010",
    "G": "0f10101311110f",
    "H": "1111111f111111",
    "I": "1f04040404041f",
    "J": "0702020212120c",
    "K": "11121418141211",
    "L": "1010101010101f",
    "M": "111b1515111111",
    "N": "11191915131311",
    "O": "0e11111111110e",
    "P": "1e11111e101010",
    "Q": "0e11111115120d",
    "R": "1e11111e141211",
    "S": "0f10100e01011e",
    "T": "1f040404040404",
    "U": "1111111111110e",
    "V": "11111111110a04",
    "W": "1111111515150a",
    "X": "11110a040a1111",
    "Y": "11110a04040404",
    "Z": "1f01020408101f",
    "0": "0e11131519110e",
    "1": "040c040404040e",
    "2": "1e01010e10101f",
    "3": "1e01010e01011e",
    "4": "02060a121f0202",
    "5": "1f10101e01011e",
    "6": "0e10101e11110e",
    "7": "1f010204080808",
    "8": "0e11110e11110e",
    "9": "0e11110f01010e",
    ":": "00040400040400",
    "!": "04040404040004",
    "/": "01010204081010",
    "+": "0004041f040400",
    "-": "0000001f000000",
    ">": "00100804081000",
    ".": "00000000000606",
    "<": "00010204020100",
}


def pixels(ch):
    for y, row in enumerate(bytes.fromhex(glyphs[ch])):
        for x in range(5):
            if row & (16 >> x):
                yield x, y


def color_table(palette):
    return [rgb(bytes(palette[i : i + 3]).hex()) for i in range(0, len(palette), 3)]


def cover():
    # Mode 3 uses a full 256-colour picture. The flashing start prompt
    # has its own four reserved colours at the end of CGRAM.
    pic = Image.open("artwork/title.png").convert("RGB").quantize(252)
    palette = color_table(pic.getpalette()[:756]) + colors("080818 241931 ff9c25 ffffff")
    d = ImageDraw.Draw(pic)
    for dx, dy, border, c in [(0, 2, 2, 252), (0, 0, 1, 253), (0, 0, 0, 255)]:
        for i, ch in enumerate("PRESS START"):
            if ch == " ":
                continue
            for x, y in pixels(ch):
                a = 64 + i * 12 + 2 * x + dx - y // 3
                b = 195 + y * 2 + dy
                d.rectangle(
                    (a - border, b - border, a + 1 + border, b + 1 + border),
                    254 if c == 255 and y > 4 else c,
                )
    raw = b"".join(planar(pic, 8))
    assert len(raw) == 57344 and len(palette) == 256
    (out / "title.bin").write_bytes(raw + words(range(896)) + words(palette))


# HUD art. The digits use two rows of 16x16 italic numerals with a dark
# keyline. Small text floats above the view instead of blanking the sky.
ui = colors("""
000000 080c24 86c6ff ffffff   000000 100d22 ff8121 ffff64
000000 100d22 ce1828 ff5238   000000 101633 285182 42fcff
000000 11172c 546885 fffde1   000000 121026 dc5032 ffcc36
000000 13152a 1faccc a8ffff   000000 070921 f8ac11 ffffff
""")
font = Image.new("L", (128 * 8, 8))
d = ImageDraw.Draw(font)
for ch in glyphs:
    for border, c in ((1, 1), (0, 3)):
        for x, y in pixels(ch):
            xx = 8 * ord(ch) + x + 1
            d.rectangle((xx - border, y - border, xx + border, y + border), c)
for i in (1, 2, 3):
    d.polygon([(8 * i, 6), (8 * i + 2, 1), (8 * i + 7, 1), (8 * i + 5, 6)], i)
for i in range(4, 8):
    d.rectangle((i * 8, 2, i * 8 + 7, 6), 1)
    d.rectangle((i * 8, 3, i * 8 + 7, 5), 2)
    if i > 4:
        d.rectangle((i * 8, 3, i * 8 + (i - 4) * 8 // 3 - 1, 5), 3)
for y in range(0, 8, 2):
    for x in range(0, 8, 2):
        d.rectangle((64 + x, y, 65 + x, y + 1), 3 if (x + y) % 4 else 1)
for i in range(1, 5):
    d.rectangle((64 + i * 8, 1, 70 + i * 8, 6), 2)
    d.rectangle((64 + i * 8, 1, 64 + i * 8 + i, 6), 3)
# The upper row of each numeral starts at 128 + 2*n, the lower at +20.
digits = Image.new("L", (160, 16))
d = ImageDraw.Draw(digits)
for i in range(10):
    for border in (1, 0):
        for x, y in pixels(str(i)):
            left = i * 16 + 1 + x * 2 + (6 - y) // 2
            top = 1 + 2 * y
            d.rectangle(
                (left - border, top - border, left + 2 + border, top + 1 + border),
                1 if border else 3 if y < 5 else 2,
            )
(out / "ui.bin").write_bytes(b"".join(planar(font, 2)) + b"".join(planar(digits, 2)))


def causeway(stage):
    # Groups of four rolling colours represent curb blocks, dashes
    # and patches of asphalt. The outer tiles have a separate palette.
    road = Image.new("L", (256, 128))
    edge = set()
    bank = Image.new("L", (256, 128), 10)
    d = ImageDraw.Draw(bank)
    if stage == 2:
        # Quay, water and broken columns of reflected light.
        for x in range(0, 256, 7):
            glint = rng.choice((11, 12, 13, 14))
            for y in range(120):
                if rng.random() < 0.48 - y / 270:
                    x0 = x + rng.randint(-3, 3)
                    d.line((x0, y, x0 + rng.randint(0, 4), y), glint)
    else:
        # Perspective-scaled clusters of leaves. Lit crowns face the sea.
        for y in range(-5, 125, 3):
            for x in range(-8, 265, 4 + y // 16):
                w0 = rng.randint(3, 7) + y // 10
                t = y + rng.randint(-3, 4)
                for j, c in enumerate((1, 2, 3, 4)):
                    r = w0 - j
                    if r > 0:
                        d.ellipse((x - r, t + j, x + r, t + j + r + 1), c)
                for _ in range(w0 * 2):
                    a, b = x + rng.randint(-w0, w0), t + rng.randint(0, w0)
                    d.line((a, b, a + 1 + y // 48, b - 1), rng.choice((2, 3, 4, 10, 11)))
                if rng.random() < 0.27:
                    for _ in range(w0 // 2):
                        a, b = x + rng.randint(-4, 4), t + rng.randint(1, 4)
                        d.point((a, b), rng.choice((12, 13, 14)))
        if not stage:
            for y in range(18):
                for x in range(256):
                    if y < 5 + 3 * sin(x / 7) + 3 * sin(x / 23) + rng.randrange(3):
                        bank.putpixel((x, y), rng.choice((6, 7, 11)))
    for y in range(128):
        w = 9 + int(0.96 * y)
        phase = int(1180 / (y + 18)) % 4
        for x in range(256):
            r = abs(x - 128)
            tile = x // 8, y // 8
            outer = abs(tile[0] * 8 + 4 - 128) >= 20 + tile[1] * 8
            if outer:
                edge.add(tile)
                gap = r - (24 + int(1.02 * y))
                c = 15
                if gap >= 0:
                    # A bevelled beam and its dark shadow.
                    rail = 4 + y // 8
                    level = gap * 7 // rail
                    c = (5, 6, 7, 7, 8, 9, 5)[level] if level < 7 else bank.getpixel((x, y))
                    if phase == 1 and level == 4:
                        c = 14
                elif gap > -4 and rng.randrange(3):
                    c = 9
            elif r > w:
                c = 15 if rng.randrange(9) else 14
            elif r >= w - max(1, y // 16):
                c = 1 + phase
            elif r >= w - max(2, y // 12):
                c = 14
            elif r >= w - max(3, y // 10):
                c = 13
            elif abs(r - w // 3) <= y // 58:
                c = 5 + phase
            else:
                c = 9 + phase if rng.randrange(3) else 9 + (phase + 1) % 4
                # Longitudinal tyre marks and aggregate follow perspective.
                u = int(r * 120 / w)
                if u in (16, 27, 56, 69, 91, 101) and rng.randrange(3) == 0 or rng.randrange(100) == 0:
                    c = 14
            road.putpixel((x, y), c)
    return road, edge


# Tailored ramps keep the road, reflective stripe and shoulders distinct
# after the board reduces 15-bit colour to RGB332.
surface = ["555b76 4a5269 333952 549525", "594e5d 524356 352e46 867435", "353c63 303757 171d35 263867"]
edges = [
    "000000 0a4830 106438 2d8426 5caa27 172535 e5fcff 9eb2c3 586d86 253951 93ce3a 1c9d85 ffef65 ff6637 ffa842 549525",
    "000000 19282a 2d411f 495922 79722b 271928 fff1bf dfac76 845f5b 432e33 aa9129 915e27 ffd942 ec7625 f3b03c 867435",
    "000000 15294a 15204a 27356d 182146 060919 8acaff 5175b9 234274 334369 15152c 283775 5473a1 4c55b2 ffa956 263867",
]


def stage_data(stage, objects):
    pic = Image.open("artwork/routes.png").crop((0, 96 * stage, 320, 96 * stage + 96))
    sky = color_table(pic.getpalette()[192 * stage : 192 * (stage + 1)])
    attrs = []
    for y in range(0, 96, 8):
        for x in range(0, 320, 8):
            lo, hi = pic.crop((x, y, x + 8, y + 8)).getextrema()
            assert lo // 16 == hi // 16 and lo % 16
            attrs.append((lo // 16 % 4 + 3) << 10)
    road, edge = causeway(stage)
    # 1 empty + 512 road + 480 panorama, all resident in VRAM together.
    tiles = bytes(32) + b"".join(planar(road)) + b"".join(planar(pic))
    assert len(tiles) == 993 * 32
    (out / f"view{stage}.bin").write_bytes(tiles)
    layer = (
        [0] * 384
        + [i + 1 | (7 if (i % 32, i // 32) in edge else 2) << 10 for i in range(512)]
        + [0] * 128
    )
    # BG2 is two adjacent 32x32 screens. The camera travels 64 pixels.
    for page in range(2):
        for y in range(32):
            for x in range(page * 32, page * 32 + 32):
                i = y * 40 + x
                layer.append(513 + i | attrs[i] if y < 12 and x < 40 else 0)
    (out / f"map{stage}.bin").write_bytes(words(layer))
    pal = ui + [0] * 16 + sky + colors(edges[stage]) + objects
    assert len(pal) == 256
    (out / f"pal{stage}.bin").write_bytes(words(pal))
    stripe = []
    asphalt, shade, rubber, border = colors(surface[stage])
    for i in range(4):
        stripe += [0] + [rgb("f33626" if (j + i) % 4 < 2 else "fff5dd") for j in range(4)]
        stripe += [rgb("fffbe6") if (j + i) % 4 < 2 else asphalt for j in range(4)]
        stripe += [shade if (j + i) % 4 < 2 else asphalt for j in range(4)]
        stripe += [rgb("fffcda"), rubber, border]
    return words(stripe)


if __name__ == "__main__":
    import projection
    import sprites

    cover()
    road = bytearray()
    for stage in range(3):
        sheet, palette = sprites.build(stage)
        (out / f"cars{stage}.bin").write_bytes(b"".join(planar(sheet)))
        road += stage_data(stage, colors(palette))
    (out / "road.bin").write_bytes(road)
    projection.build(out, words)
