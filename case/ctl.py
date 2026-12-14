#!/usr/bin/env python3
"""Drive the live viewer (server.py) from the command line.

  ctl.py view '<json>'        set the view, e.g.
      '{"preset": "iso-back", "focus": "monitor", "xray": 0.3,
        "highlight": ["monitor:keypad"], "note": "The **keypad** sits here"}'
  ctl.py snap [out.png] ['<json>']   screenshot of what the viewer shows
                                     (optionally after applying a view)
  ctl.py state                what the viewer currently shows (camera, parts)
  ctl.py status               last build and collision-check result
  ctl.py rebuild              re-export every part

View keys (all optional):
  preset    front back left right top bottom iso iso-back iso-left iso-right
  dir       [x, y, z] direction from the target to the camera (scene: z up,
            screens face +y, compute tower at +x)
  focus     selector(s) to frame;  zoom  distance factor (<1 = closer)
  position, target   explicit camera, mm
  show      selector(s) to show, hiding everything else;  add / hide
  showAll   true;   opacity {selector: 0..1};   resetOpacity true
  xray      0..1 (printed parts only);   explode  mm;   edges  bool
  highlight selector(s) to pulse ([] clears);   highlightMs  (0 = until changed)
  note      caption text (**bold**, newlines); "" clears
  duration  camera move, ms
Selectors: all, printed, standins, compute, monitor, a part id
(compute:rear), a prefix (monitor:*), or a part label.
"""
import json
import sys
import urllib.error
import urllib.request

URL = "http://localhost:8765"


def call(path, data=None):
    req = urllib.request.Request(URL + path, method="POST" if data is not None else "GET",
                                 data=json.dumps(data).encode() if data is not None else None)
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:
        sys.exit(f"{path}: {e.code} {e.read().decode(errors='replace')}")
    except urllib.error.URLError as e:
        sys.exit(f"viewer server not reachable at {URL} ({e.reason}); start it with: python3 server.py")


def main(argv):
    if not argv:
        print(__doc__)
        return 1
    cmd, rest = argv[0], argv[1:]
    if cmd == "view":
        print(json.dumps(call("/api/view", json.loads(rest[0]) if rest else {})))
    elif cmd == "snap":
        body = {}
        if rest and not rest[0].lstrip().startswith("{"):
            body["path"] = rest.pop(0)
        if rest:
            body["view"] = json.loads(rest[0])
        print(call("/api/snapshot", body)["path"])
    elif cmd == "state":
        print(json.dumps(call("/api/state"), indent=1))
    elif cmd == "status":
        s = call("/api/status")
        print(json.dumps({k: s[k] for k in ("state", "log", "checks", "updated", "seconds") if k in s}, indent=1))
    elif cmd == "rebuild":
        print(json.dumps(call("/api/rebuild", {})))
    else:
        print(__doc__)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
