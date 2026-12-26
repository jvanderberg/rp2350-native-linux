#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""
pack-bitmap-fonts.py: build fonts/glass-bitmaps.bin, the packed 1-bit bitmap
font strikes embedded in crystalx (xserver/) for paletted glass displays
(640x480 / 320x200, 4-bit VGA or 2-bit grey, where anti-aliasing isn't used).

Sources (verified by SHA-256 from xorg.freedesktop.org):
  - font-misc-misc-1.1.3   (Public Domain: misc-fixed 5x7 .. 10x20)
  - font-adobe-75dpi-1.0.4 (MIT/X11: Helvetica, Times, Courier 8..24 px)
  - font-adobe-100dpi-1.0.4 (MIT/X11: Helvetica 11 px and 17 px)

Usage:
  tools/pack-bitmap-fonts.py [--cache DIR]
"""

import argparse
import hashlib
import os
import struct
import sys
import tarfile
import tempfile
import urllib.request

BASE_URL = "https://xorg.freedesktop.org/releases/individual/font"
TARBALLS = [
    ("font-misc-misc-1.1.3.tar.xz",
     "79abe361f58bb21ade9f565898e486300ce1cc621d5285bec26e14b6a8618fed"),
    ("font-adobe-75dpi-1.0.4.tar.xz",
     "1281a62dbeded169e495cae1a5b487e1f336f2b4d971d92911c59c103999b911"),
    ("font-adobe-100dpi-1.0.4.tar.xz",
     "b67aff445e056328d53f9732d39884f55dd8d303fc25af3dbba33a8ba35a9ccf"),
]

# Family IDs (must match xserver/src/bitmap_font.rs)
FAM_FIXED = 0
FAM_SANS = 1
FAM_SERIF = 2
FAM_COURIER = 3

FLAG_BOLD = 1
FLAG_FIXED_CELL = 2


def parse_ranges(spec):
    out = set()
    for part in spec.split(","):
        part = part.strip()
        if not part:
            continue
        if part.startswith("U+"):
            part = part[2:]
        if "-" in part:
            a, b = part.split("-", 1)
            out.update(range(int(a, 16), int(b, 16) + 1))
        else:
            out.add(int(part, 16))
    return out


UI_SET = parse_ranges(
    "U+0020-007E,U+00A0-00FF,U+2010-2026,U+2030-203A,U+20AC,U+2122,"
    "U+2190-2199,U+21B5,U+2212,U+2219,U+221A,U+221E,U+2248,U+2260-2265,"
    "U+25A0-25FF,U+2713-2718,U+FFFD"
)
TERM_SET = UI_SET | set(range(0x2500, 0x25A0))

# (tarball_dir, bdf_name, family, bold, fixed_cell, px_override, charset)
STRIKES = [
    # misc-fixed (character cell, Public Domain)
    ("font-misc-misc-1.1.3", "5x7.bdf",   FAM_FIXED, False, True,  7, TERM_SET),
    ("font-misc-misc-1.1.3", "5x8.bdf",   FAM_FIXED, False, True,  8, TERM_SET),
    ("font-misc-misc-1.1.3", "6x9.bdf",   FAM_FIXED, False, True,  9, TERM_SET),
    ("font-misc-misc-1.1.3", "6x10.bdf",  FAM_FIXED, False, True, 10, TERM_SET),
    ("font-misc-misc-1.1.3", "6x12.bdf",  FAM_FIXED, False, True, 12, TERM_SET),
    ("font-misc-misc-1.1.3", "6x13.bdf",  FAM_FIXED, False, True, 13, TERM_SET),
    ("font-misc-misc-1.1.3", "6x13B.bdf", FAM_FIXED, True,  True, 13, TERM_SET),
    ("font-misc-misc-1.1.3", "7x13.bdf",  FAM_FIXED, False, True, 13, TERM_SET),
    ("font-misc-misc-1.1.3", "7x13B.bdf", FAM_FIXED, True,  True, 13, TERM_SET),
    ("font-misc-misc-1.1.3", "7x14.bdf",  FAM_FIXED, False, True, 14, TERM_SET),
    ("font-misc-misc-1.1.3", "7x14B.bdf", FAM_FIXED, True,  True, 14, TERM_SET),
    ("font-misc-misc-1.1.3", "8x13.bdf",  FAM_FIXED, False, True, 13, TERM_SET),
    ("font-misc-misc-1.1.3", "8x13B.bdf", FAM_FIXED, True,  True, 13, TERM_SET),
    ("font-misc-misc-1.1.3", "9x15.bdf",  FAM_FIXED, False, True, 15, TERM_SET),
    ("font-misc-misc-1.1.3", "9x15B.bdf", FAM_FIXED, True,  True, 15, TERM_SET),
    ("font-misc-misc-1.1.3", "9x18.bdf",  FAM_FIXED, False, True, 18, TERM_SET),
    ("font-misc-misc-1.1.3", "9x18B.bdf", FAM_FIXED, True,  True, 18, TERM_SET),
    ("font-misc-misc-1.1.3", "10x20.bdf", FAM_FIXED, False, True, 20, TERM_SET),
    # Adobe Helvetica (proportional sans, MIT/X11)
    ("font-adobe-75dpi-1.0.4",  "helvR08.bdf", FAM_SANS, False, False,  8, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvB08.bdf", FAM_SANS, True,  False,  8, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvR10.bdf", FAM_SANS, False, False, 10, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvB10.bdf", FAM_SANS, True,  False, 10, UI_SET),
    ("font-adobe-100dpi-1.0.4", "helvR08.bdf", FAM_SANS, False, False, 11, UI_SET),
    ("font-adobe-100dpi-1.0.4", "helvB08.bdf", FAM_SANS, True,  False, 11, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvR12.bdf", FAM_SANS, False, False, 12, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvB12.bdf", FAM_SANS, True,  False, 12, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvR14.bdf", FAM_SANS, False, False, 14, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvB14.bdf", FAM_SANS, True,  False, 14, UI_SET),
    ("font-adobe-100dpi-1.0.4", "helvR12.bdf", FAM_SANS, False, False, 17, UI_SET),
    ("font-adobe-100dpi-1.0.4", "helvB12.bdf", FAM_SANS, True,  False, 17, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvR18.bdf", FAM_SANS, False, False, 18, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvB18.bdf", FAM_SANS, True,  False, 18, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvR24.bdf", FAM_SANS, False, False, 24, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "helvB24.bdf", FAM_SANS, True,  False, 24, UI_SET),
    # Adobe Times (proportional serif, MIT/X11)
    ("font-adobe-75dpi-1.0.4",  "timR08.bdf",  FAM_SERIF, False, False,  8, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timB08.bdf",  FAM_SERIF, True,  False,  8, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timR10.bdf",  FAM_SERIF, False, False, 10, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timB10.bdf",  FAM_SERIF, True,  False, 10, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timR12.bdf",  FAM_SERIF, False, False, 12, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timB12.bdf",  FAM_SERIF, True,  False, 12, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timR14.bdf",  FAM_SERIF, False, False, 14, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timB14.bdf",  FAM_SERIF, True,  False, 14, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timR18.bdf",  FAM_SERIF, False, False, 18, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "timB18.bdf",  FAM_SERIF, True,  False, 18, UI_SET),
    # Adobe Courier (monospace serif, MIT/X11)
    ("font-adobe-75dpi-1.0.4",  "courR08.bdf", FAM_COURIER, False, False,  8, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courB08.bdf", FAM_COURIER, True,  False,  8, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courR10.bdf", FAM_COURIER, False, False, 10, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courB10.bdf", FAM_COURIER, True,  False, 10, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courR12.bdf", FAM_COURIER, False, False, 12, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courB12.bdf", FAM_COURIER, True,  False, 12, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courR14.bdf", FAM_COURIER, False, False, 14, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courB14.bdf", FAM_COURIER, True,  False, 14, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courR18.bdf", FAM_COURIER, False, False, 18, UI_SET),
    ("font-adobe-75dpi-1.0.4",  "courB18.bdf", FAM_COURIER, True,  False, 18, UI_SET),
]


def ensure_tarballs(work_dir):
    for name, expected_sha in TARBALLS:
        path = os.path.join(work_dir, name)
        if not os.path.exists(path):
            url = f"{BASE_URL}/{name}"
            print(f"downloading {url}", file=sys.stderr)
            urllib.request.urlretrieve(url, path)
        h = hashlib.sha256(open(path, "rb").read()).hexdigest()
        if h != expected_sha:
            raise SystemExit(f"sha256 mismatch for {name}: got {h}, expected {expected_sha}")
        out_dir = os.path.join(work_dir, name.removesuffix(".tar.xz"))
        if not os.path.isdir(out_dir):
            with tarfile.open(path, "r:xz") as tf:
                tf.extractall(work_dir, filter="data")


def parse_bdf(path):
    asc = desc = px = 0
    glyphs = {}
    in_char = False
    enc = None
    dwidth = 0
    bbx = (0, 0, 0, 0)
    in_bm = False
    rows = []
    with open(path, "r", encoding="latin1") as f:
        for raw in f:
            line = raw.strip()
            if not in_char:
                if line.startswith("PIXEL_SIZE "):
                    px = int(line.split()[1])
                elif line.startswith("FONT_ASCENT "):
                    asc = int(line.split()[1])
                elif line.startswith("FONT_DESCENT "):
                    desc = int(line.split()[1])
                elif line.startswith("STARTCHAR"):
                    in_char = True
                    enc = None
                    dwidth = 0
                    bbx = (0, 0, 0, 0)
                    in_bm = False
                    rows = []
            else:
                if line.startswith("ENCODING "):
                    enc = int(line.split()[1])
                elif line.startswith("DWIDTH "):
                    dwidth = int(line.split()[1])
                elif line.startswith("BBX "):
                    bbx = tuple(int(x) for x in line.split()[1:5])
                elif line == "BITMAP":
                    in_bm = True
                elif line == "ENDCHAR":
                    if enc is not None and 0 <= enc <= 0xFFFF:
                        glyphs[enc] = (dwidth, bbx, rows)
                    in_char = False
                    in_bm = False
                elif in_bm:
                    rows.append(bytes.fromhex(line))
    return px, asc, desc, glyphs


def pack_bits_2d(w, h, get_bit):
    out = bytearray((w * h + 7) // 8)
    idx = 0
    for r in range(h):
        for c in range(w):
            if get_bit(r, c):
                out[idx >> 3] |= 0x80 >> (idx & 7)
            idx += 1
    return bytes(out)


def pack_strike(bdf_path, family, bold, fixed_cell, px_override, charset):
    px, asc, desc, glyphs = parse_bdf(bdf_path)
    assert px == px_override, f"{bdf_path}: expected px={px_override}, got {px}"
    cps = sorted(cp for cp in glyphs if cp in charset)
    assert cps, f"{bdf_path}: no glyphs kept"

    if fixed_cell:
        cell_w = glyphs[ord("M")][0]
        cell_h = asc + desc
        cp_buf = bytearray()
        data_buf = bytearray()
        for cp in cps:
            dw, (bw, bh, bx, by), rows = glyphs[cp]
            assert dw == cell_w, f"{bdf_path} U+{cp:04X}: dwidth {dw} != {cell_w}"
            # Blit glyph BBX into the cell_w x cell_h grid (y=0 is top = asc-1)
            gy = asc - (by + bh)
            grid = [[False] * cell_w for _ in range(cell_h)]
            for r in range(bh):
                row = rows[r]
                yy = gy + r
                if not (0 <= yy < cell_h):
                    continue
                for c in range(bw):
                    if row[c >> 3] & (0x80 >> (c & 7)):
                        xx = bx + c
                        if 0 <= xx < cell_w:
                            grid[yy][xx] = True
            cp_buf.extend(struct.pack("<H", cp))
            data_buf.extend(pack_bits_2d(cell_w, cell_h, lambda r, c: grid[r][c]))
        return {
            "family": family,
            "flags": (FLAG_BOLD if bold else 0) | FLAG_FIXED_CELL,
            "px": px,
            "cell_w": cell_w,
            "ascent": asc,
            "descent": desc,
            "n_glyphs": len(cps),
            "cp_buf": bytes(cp_buf),
            "meta_buf": b"",
            "data_buf": bytes(data_buf),
        }

    cell_w = glyphs[ord("M")][0] if family == FAM_COURIER else 0
    cp_buf = bytearray()
    meta_buf = bytearray()
    data_buf = bytearray()
    for cp in cps:
        dw, (bw, bh, bx, by), rows = glyphs[cp]
        assert -128 <= bx <= 127 and -128 <= by <= 127, f"{bdf_path} U+{cp:04X}: bbx {bx},{by}"
        assert 0 <= bw <= 255 and 0 <= bh <= 255 and 0 <= dw <= 255
        rel_off = len(data_buf)
        assert rel_off <= 0xFFFF, f"{bdf_path}: data overflow {rel_off}"
        packed = pack_bits_2d(
            bw, bh,
            lambda r, c: bool(rows[r][c >> 3] & (0x80 >> (c & 7)))
        )
        cp_buf.extend(struct.pack("<H", cp))
        meta_buf.extend(struct.pack("<HbbBBB", rel_off, bx, by, bw, bh, dw))
        data_buf.extend(packed)

    return {
        "family": family,
        "flags": FLAG_BOLD if bold else 0,
        "px": px,
        "cell_w": cell_w,
        "ascent": asc,
        "descent": desc,
        "n_glyphs": len(cps),
        "cp_buf": bytes(cp_buf),
        "meta_buf": bytes(meta_buf),
        "data_buf": bytes(data_buf),
    }


def write_pack(strikes, out_path):
    header_size = 8 + len(strikes) * 20
    body = bytearray()
    table = bytearray()

    for s in strikes:
        # 2-byte align codepoint table
        if (header_size + len(body)) & 1:
            body.append(0)
        cp_off = header_size + len(body)
        body.extend(s["cp_buf"])

        meta_off = 0
        if s["meta_buf"]:
            if (header_size + len(body)) & 1:
                body.append(0)
            meta_off = header_size + len(body)
            body.extend(s["meta_buf"])

        data_off = header_size + len(body)
        body.extend(s["data_buf"])

        table.extend(struct.pack(
            "<BBBBBBHIII",
            s["family"],
            s["flags"],
            s["px"],
            s["cell_w"],
            s["ascent"],
            s["descent"],
            s["n_glyphs"],
            cp_off,
            meta_off,
            data_off,
        ))

    hdr = struct.pack("<4sBBH", b"CXBF", 1, len(strikes), 0)
    with open(out_path, "wb") as f:
        f.write(hdr)
        f.write(table)
        f.write(body)
    return header_size + len(body)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache", help="directory to cache downloaded X.Org BDF tarballs")
    args = ap.parse_args()

    repo = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    out_bin = os.path.join(repo, "fonts", "glass-bitmaps.bin")
    out_lic = os.path.join(repo, "fonts", "LICENSE-glass-bitmaps")

    tmp = None
    work_dir = args.cache
    if not work_dir:
        tmp = tempfile.TemporaryDirectory()
        work_dir = tmp.name
    os.makedirs(work_dir, exist_ok=True)

    try:
        ensure_tarballs(work_dir)
        packed = []
        for sub, bdf, fam, bold, fixed_cell, px_ov, charset in STRIKES:
            p = os.path.join(work_dir, sub, bdf)
            s = pack_strike(p, fam, bold, fixed_cell, px_ov, charset)
            packed.append(s)

        total = write_pack(packed, out_bin)
        with open(out_lic, "w") as lf:
            lf.write("fonts/glass-bitmaps.bin is built by tools/pack-bitmap-fonts.py from:\n\n")
            lf.write("=== X.Org font-misc-misc-1.1.3 (misc-fixed) ===\n")
            lf.write(open(os.path.join(work_dir, "font-misc-misc-1.1.3", "COPYING")).read())
            lf.write("\n=== X.Org font-adobe-75dpi-1.0.4 & font-adobe-100dpi-1.0.4 ===\n")
            lf.write(open(os.path.join(work_dir, "font-adobe-75dpi-1.0.4", "COPYING")).read())
        print(f"wrote {out_bin}: {len(packed)} strikes, {total} bytes ({total / 1024:.1f} KiB)")
    finally:
        if tmp is not None:
            tmp.cleanup()


if __name__ == "__main__":
    main()
