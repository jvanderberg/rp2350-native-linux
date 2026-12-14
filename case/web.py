#!/usr/bin/env python3
"""Build out/viewer.html: a self-contained (static) 3D viewer of both boxes.

For the live version that updates as the .scad files change, run server.py.

Exports every named piece of scene.scad as a binary STL (in parallel), then
embeds them in one HTML page (three.js from a CDN): orbit / pan / zoom, each
part on or off, per-part and global transparency, explode, edges, views.

Usage: python3 web.py            (needs openscad on PATH)
"""
import base64
import concurrent.futures as cf
import json
import pathlib
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "out"
STL = OUT / "web"

# id, label, group, colour, opacity, explode direction (scene: z up, screens face +y), printed?
PARTS = [
    ("compute:body",        "Body",              "Compute", "#d9d6cf", 1.0, (0, 0, 0), True),
    ("compute:door",        "Side door",         "Compute", "#cfccc4", 1.0, (-1.2, 0, 0), True),
    ("compute:front",       "Front panel",       "Compute", "#3a3e44", 1.0, (0, 1, 0), True),
    ("compute:rear",        "Rear panel",        "Compute", "#3a3e44", 1.0, (0, -1, 0), True),
    ("compute:pico",        "Pico LiPo 2 XL W",  "Compute", "#2e7d32", 1.0, (0.4, 0, 0), False),
    ("compute:hub",         "USB-C hub (Acer)",  "Compute", "#388e3c", 1.0, (0.4, 0, 0), False),
    ("compute:hub_zone",    "Hub parts zone",    "Compute", "#c8a165", 0.35, (0.4, 0, 0), False),
    ("compute:battery",     "Battery area",      "Compute", "#1565c0", 0.35, (0.4, 0, 0), False),
    ("compute:front_ports", "Front ports",       "Compute", "#a8acb2", 1.0, (0, 1, 0), False),
    ("compute:rear_ports",  "Rear ports",        "Compute", "#a8acb2", 1.0, (0, -1, 0), False),
    ("monitor:bezel",       "Bezel",             "Monitor", "#e8e2d2", 1.0, (0, 1.6, 0), True),
    ("monitor:lcd",         "5\" LCD",           "Monitor", "#111214", 1.0, (0, 1.2, 0), False),
    ("monitor:lcd_view",    "LCD active area",   "Monitor", "#2c5d8f", 1.0, (0, 1.2, 0), False),
    ("monitor:carrier",     "LCD carrier",       "Monitor", "#8d8b86", 1.0, (0, 0.8, 0), True),
    ("monitor:driver",      "Driver board",      "Monitor", "#2e7d32", 1.0, (0, 0.4, 0), False),
    ("monitor:cabinet",     "Cabinet",           "Monitor", "#e8e2d2", 1.0, (0, -0.4, 0), True),
    ("monitor:keypad",      "Keypad board",      "Monitor", "#388e3c", 1.0, (0, -0.1, 0), False),
    ("monitor:caps",        "Button caps",       "Monitor", "#55585e", 1.0, (0, -1.0, 0), True),
    # with monitor.scad power_in = "usb_boost", add back:
    #   ("monitor:boost", "12 V boost", "Monitor", "#1565c0", 1.0, (0, -0.2, 0), False),
    #   ("monitor:ports", "USB-C power", "Monitor", "#a8acb2", 1.0, (0, -0.4, 0), False),
    ("monitor:base",        "Pedestal",          "Monitor", "#d4cdbb", 1.0, (0, 0, -0.8), True),
]


def export(pid):
    out = STL / (pid.replace(":", "-") + ".stl")
    subprocess.run(
        ["openscad", "--backend=manifold", "-q", "--export-format", "binstl",
         "-D", f'item="{pid}"', "-o", str(out), str(HERE / "scene.scad")],
        check=True)
    return pid, out


def main():
    STL.mkdir(parents=True, exist_ok=True)
    with cf.ThreadPoolExecutor(max_workers=6) as ex:
        files = dict(ex.map(export, [p[0] for p in PARTS]))
    parts = []
    for pid, label, group, colour, opacity, explode, printed in PARTS:
        data = files[pid].read_bytes()
        parts.append({
            "id": pid, "label": label, "group": group, "color": colour,
            "opacity": opacity, "explode": explode, "printed": printed,
            "stl": base64.b64encode(data).decode("ascii"),
        })
        print(f"  {pid:22s} {len(data) / 1024:7.0f} KiB")
    html = (HERE / "viewer.html").read_text()
    html = html.replace("/*PARTS_JSON*/null", json.dumps(parts))
    (OUT / "viewer.html").write_text(html)
    print(f"wrote {OUT / 'viewer.html'} ({(OUT / 'viewer.html').stat().st_size / 1e6:.1f} MB)")


if __name__ == "__main__":
    main()
