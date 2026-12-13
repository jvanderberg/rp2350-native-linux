# SPDX-License-Identifier: MIT
"""Original Mode 1 object sheets, one per landscape."""

from math import cos, sin
from random import Random

from PIL import Image, ImageDraw


def coupe(turn):
    # The roof, mirrors and rear axle have different offsets when the
    # nose yaws away. Flip this view for the opposite lock on the PPU.
    im = Image.new("L", (64, 32))
    d = ImageDraw.Draw(im)
    box, poly, line = d.rectangle, d.polygon, d.line
    h, r = (5, -2) if turn else (0, 0)
    d.ellipse((0, 24, 63, 31), 1)
    for x in (6 + r, 47 + r):
        d.rounded_rectangle((x, 16, x + 10, 30), 2, 1)
        line((x + 2, 25, x + 2, 28, x + 7, 28), 2)
        line((x + 9, 23, x + 9, 28), 9)
    if turn:
        d.ellipse((54, 14, 63, 27), 1)
        d.ellipse((58, 17, 61, 24), 14, 9)
        poly([(49, 9), (60, 11), (63, 15), (59, 16), (55, 26), (45, 21)], 5)
        line((56, 12, 61, 13, 62, 15), 7)
    poly(
        [
            (4 + r, 23),
            (5 + r, 15),
            (12 + r, 11),
            (20 + h, 2),
            (25 + h, 1),
            (39 + h, 1),
            (44 + h, 2),
            (52, 11),
            (58 + r, 14),
            (60 + r, 23),
            (55 + r, 27),
            (10 + r, 27),
        ],
        1,
    )
    poly(
        [
            (6 + r, 16),
            (13 + r, 11),
            (21 + h, 3),
            (27 + h, 2),
            (40 + h, 2),
            (44 + h, 3),
            (52, 12),
            (58 + r, 15),
            (57 + r, 21),
            (7 + r, 21),
        ],
        5,
    )
    # Rear screen and louvres. The reflected sky breaks along two facets.
    poly([(14 + r, 12), (22 + h, 4), (43 + h, 4), (50, 12)], 1)
    poly([(17 + r, 11), (23 + h, 5), (42 + h, 5), (47, 11)], 9)
    poly([(23 + h, 5), (37 + h, 5), (28 + h, 7), (20 + h, 8)], 10)
    line((23 + h, 5, 31 + h, 5), 11)
    line((18, 10, 46, 10), 2)
    line((20 + h, 3, 44 + h, 3), 6)
    line((23 + h, 2, 38 + h, 2), 7)
    line((24 + h, 2, 28 + h, 2), 8)
    for x in (3 + h, 54 + h):
        box((x, 8, x + 5, 10), 1)
        line((x + 1, 8, x + 4, 8), 7)
        line((x + 1, 9, x + 4, 9), 5)
    # Rear bodywork, side scoops and wing.
    for side in (1, -1):

        def p(x, y, side=side):
            return (x if side == 1 else 63 - x) + r, y

        poly([p(4, 17), p(9, 13), p(18, 12), p(22, 17), p(10, 20)], 6)
        line([p(5, 16), p(10, 14), p(17, 14)], 7)
        line([p(8, 15), p(15, 15)], 8)
        line([p(5, 20), p(6, 24), p(10, 26), p(18, 26)], 4)
        line([p(6, 22), p(9, 24), p(18, 24)], 6)
        line([p(9, 23), p(23, 23)], 7)
        line([p(11, 16), p(13, 12), p(14, 12), p(13, 16)], 1)
        line([p(16, 13), p(21, 10)], 3)
        for y in (12, 14):
            line([p(21, y), p(31, y)], 2)
    box((4 + r, 10, 59 + r, 11), 1)
    line((5 + r, 9, 58 + r, 9), 6)
    line((6 + r, 9, 32 + r, 9), 7)
    line((7 + r, 10, 57 + r, 10), 3)
    for x in (4 + r, 58 + r):
        box((x, 8, x + 1, 12), 3)
        line((x, 8, x + 1, 8), 7)
    box((6 + r, 17, 57 + r, 22), 3)
    box((7 + r, 17, 56 + r, 21), 1)
    line((10 + r, 16, 53 + r, 16), 5)
    line((9 + r, 22, 54 + r, 22), 5)
    for x in (9 + r, 15 + r, 44 + r, 50 + r):
        d.rounded_rectangle((x, 17, x + 4, 20), 1, 12, 4)
        line((x + 1, 18, x + 3, 18), 13)
        line((x + 1, 19, x + 2, 19), 5)
    for x in (22 + r, 36 + r):
        for y in (18, 20):
            line((x, y, x + 5, y), 9)
    box((30 + r, 18, 33 + r, 19), 13)
    box((23 + r, 23, 40 + r, 27), 2)
    box((26 + r, 22, 37 + r, 26), 1)
    box((27 + r, 23, 36 + r, 25), 8)
    for x in (28, 30, 33, 35):
        line((x + r, 24, x + r, 25), 9)
    for x in (11 + r, 17 + r, 42 + r, 48 + r):
        box((x, 25, x + 4, 27), 14)
        line((x + 1, 26, x + 3, 26), 1)
        line((x, 27, x + 4, 27), 9)
    for x in (21, 24, 39, 42):
        line((x + r, 26, x + r, 28), 1)
    return im


def tree(stage):
    im = Image.new("L", (32, 64))
    d = ImageDraw.Draw(im)
    rng = Random(23)
    d.ellipse((2, 59, 31, 63), 1)
    if stage == 0:
        # Wind-blown coconut palm with a rim-lit crown.
        d.polygon([(8, 60), (14, 33), (14, 11), (17, 11), (19, 34), (16, 61)], 2)
        d.line((16, 22, 17, 36, 14, 59), 4, 2)
        for y in range(22, 60, 4):
            x = 17 - max(0, (y - 36) // 7)
            d.line((x - 3, y, x, y - 1), 3)
            d.point((x, y), 5)
        for side in (1, -1):
            for rise, fall, width in [(13, 5, 11), (6, 10, 16), (-1, 17, 13), (6, 25, 6)]:
                for j in range(width):
                    t = j / width
                    x = 15 + side * j
                    y = round(13 - rise * sin(t * 2.6) + fall * t * t)
                    d.line((x, y, x + side, y + 2 + rng.randrange(5)), rng.choice((6, 7, 7, 8)))
                    d.line((x, y, x, y + 1), 9 if j % 3 else 8)
                    if j % 4 == 2:
                        d.point((x, y), 10)
    elif stage == 1:
        d.rectangle((14, 27, 17, 61), 2)
        for y in range(4, 57, 5):
            w = int(y / 4) + 1
            d.polygon([(15, y - 4), (16 + w, y + 6), (14 - w, y + 6)], 6)
            for x in range(-w, w):
                top = y - 3 + round(8 * abs(x) / w)
                d.line(
                    (15 + x, top, 15 + x, top + rng.randrange(3, 7)),
                    rng.choice((7, 8, 9) if x < 0 else (6, 7)),
                )
                if x < 0:
                    d.point((15 + x, top), 10)
    else:
        d.rectangle((8, 55, 16, 61), 2)
        d.line((11, 59, 11, 9, 17, 3, 30, 3), 3, 3)
        d.line((12, 54, 12, 10, 18, 4, 29, 4), 5)
        d.rectangle((19, 5, 30, 6), 12)
        d.line((20, 5, 29, 5), 15)
        d.rectangle((2, 14, 10, 33), 7)
        for j in (17, 23, 29):
            d.line((5, j - 2, 8, j, 5, j + 2), 15, 2)
    return im


def build(stage):
    sheet = Image.new("L", (128, 256))
    car = coupe(False)
    sheet.paste(car, (0, 0))
    sheet.paste(coupe(True), (64, 0))
    prop = tree(stage)
    for i, w in enumerate((9, 12, 16, 19, 23, 27, 30, 32)):
        x, y = i % 4 * 32, i // 4 * 32
        rival = car.resize((w, w // 2), Image.Resampling.NEAREST)
        d = ImageDraw.Draw(rival)
        for a in (w // 5, w - w // 5 - 1):
            d.line((a - w // 12, w * 9 // 32, a + w // 12, w * 9 // 32), 13)
        d.line((w // 3, w // 10, 2 * w // 3, w // 10), 11)
        d.line((1, w // 2 - 1, w - 2, w // 2 - 1), 1)
        sheet.paste(rival, (x + (32 - w) // 2, 64 + y - w // 2))
        cell = Image.new("L", (32, 64))
        cell.paste(prop.resize((w, w * 2), Image.Resampling.NEAREST), ((32 - w) // 2, 64 - w * 2))
        sheet.paste(cell.crop((0, 32, 32, 64)), (x, 128 + y))
        if i >= 4:
            sheet.paste(cell.crop((0, 0, 32, 32)), (x, 192))
    for i in range(4):
        x = 32 * i + 16
        d = ImageDraw.Draw(sheet)
        r = 5 + 2 * i
        d.rectangle((x - 1, 244 - i * 3, x + 1, 255), 2)
        d.rectangle((x - r, 242 - i * 5, x + r, 247 - i), 1, 13)
        for k in range(-1, 1 + i // 2):
            d.line(
                (x - r // 2 + k, 243 - i * 5, x + r // 2 + k, 245 - i * 3, x - r // 2 + k, 246 - i), 13
            )
        # Two sizes of exhaust jet and two frames of tyre smoke.
        if i < 2:
            for a in (x - 3, x + 3):
                d.polygon([(a - 3, 99), (a + 3, 99), (a, 113 + 5 * i)], 10)
                d.polygon([(a - 2, 99), (a + 2, 99), (a, 110 + 3 * i)], 11)
                d.polygon([(a - 1, 99), (a + 1, 99), (a, 106 + 3 * i)], 8)
        else:
            for j in range(9):
                a = x + round(9 * sin(j * 2 + i))
                b = 109 + round(9 * cos(j * 2 + i))
                d.ellipse((a - 4, b - 4, a + 3, b + 3), (9, 14, 8)[j % 3])
    palettes = []
    for paint in [
        "730d23 b51027 f51b24 ff4832 ff9871",
        "0b2853 00639c 05a3dc 41dfff 96ffff",
        "8d3410 db7014 ffb30f ffd136 fffaaa",
        "452579 7530b6 b25aff de81ff ffbfff",
    ]:
        palettes.append(
            "000000 080919 1f2136 " + paint + " ffffea 344973 2087c8 8eefff f52418 ffad25 a6b5ce ffffff"
        )
    palettes.append(
        [
            "000000 14272c 38212a 763f24 ae6731 fdc473 073835 0b5d37 188b34 72ba24 cbee4b 263458 ef4434 ffd834 c7945a ffffff",
            "000000 171b2a 41251a 844532 b76e45 fed797 0d252c 193f36 355737 637625 d6b92d 332749 ec4324 ffdb52 c6956f ffffff",
            "000000 09091d 191836 393756 565b84 749acc 1e1135 d51b64 ed3373 ffd22a e6f238 214388 ffb833 fff266 c9fafc ffffff",
        ][stage]
    )
    palettes.append(
        "000000 080919 272434 79091b d91b21 ff3926 ff673e ffbe84 fffdf0 324169 348ec5 8befff ffff84 ffffff e6f3ff ffffff"
    )
    return sheet, " ".join(palettes + ["000000 " * 32])
