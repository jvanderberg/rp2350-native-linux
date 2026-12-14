#!/usr/bin/env python3
"""Live design server for the enclosure models.

    python3 server.py [--port 8765]

Open http://localhost:8765. The server watches the .scad files; when one
changes it re-exports only the parts that depend on it, pushes them to every
open viewer (the camera stays where it is), then re-runs the collision checks.

Control the viewer from the command line with ctl.py (camera, focus, show /
hide, x-ray, explode, highlight, captions, screenshots). Standard library
only; needs openscad on PATH.
"""
import argparse
import concurrent.futures as cf
import hashlib
import importlib
import json
import pathlib
import queue
import re
import subprocess
import sys
import threading
import time
import urllib.parse
import uuid
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "out"
STL = OUT / "web"
sys.path.insert(0, str(HERE))
import web  # noqa: E402  (PARTS list and export settings)

POOL = cf.ThreadPoolExecutor(max_workers=6)
LOCK = threading.Lock()

# ---- state -------------------------------------------------------------------
versions = {}        # part id -> hash of its STL
part_errors = {}     # part id -> error text
status = {"state": "starting", "time": time.time(), "log": "", "checks": {}}
client_state = {}    # last state a viewer reported (camera, visible parts, ...)
snapshots = {}       # request id -> threading.Event, data
clients = []         # one queue per open /events stream


def broadcast(event, data):
    msg = f"event: {event}\ndata: {json.dumps(data)}\n\n".encode()
    with LOCK:
        for q in list(clients):
            q.put(msg)


def parts_meta():
    return [{
        "id": p[0], "label": p[1], "group": p[2], "color": p[3], "opacity": p[4],
        "explode": p[5], "printed": p[6], "version": versions.get(p[0]),
        "error": part_errors.get(p[0]),
    } for p in web.PARTS]


def set_status(state, log="", **extra):
    status.update(state=state, time=time.time(), log=log, **extra)
    broadcast("status", status)


# ---- building ------------------------------------------------------------------
def deps(pid):
    """Source files a part depends on."""
    fam = pid.split(":")[0]
    own = {"compute": ["compute.scad"], "monitor": ["monitor.scad"]}.get(fam, [])
    return set(own + ["lib.scad", "scene.scad"])


def interesting(stderr):
    return "\n".join(l for l in stderr.splitlines() if re.search(r"WARNING|ERROR|error", l))


def export(pid):
    STL.mkdir(parents=True, exist_ok=True)
    out = STL / (pid.replace(":", "-") + ".stl")
    tmp = out.with_suffix(".tmp.stl")
    r = subprocess.run(
        ["openscad", "--backend=manifold", "-q", "--export-format", "binstl",
         "-D", f'item="{pid}"', "-o", str(tmp), str(HERE / "scene.scad")],
        capture_output=True, text=True)
    msgs = interesting(r.stderr)
    if r.returncode != 0 or not tmp.exists() or tmp.stat().st_size < 100:
        tmp.unlink(missing_ok=True)
        return pid, None, msgs or f"openscad exited {r.returncode}"
    tmp.replace(out)
    return pid, hashlib.sha1(out.read_bytes()).hexdigest()[:12], msgs


def build(changed=None):
    """Re-export parts depending on any file in `changed` (None = all)."""
    ids = [p[0] for p in web.PARTS if changed is None or deps(p[0]) & changed]
    if not ids:
        return
    set_status("building", f"{len(ids)} parts" + (f" ({', '.join(sorted(changed))})" if changed else ""))
    t0 = time.time()
    updated, by_msg = [], {}       # message -> parts that printed it
    for pid, ver, msgs in POOL.map(export, ids):
        if ver is None:
            part_errors[pid] = msgs
            by_msg.setdefault("FAILED\n" + msgs, []).append(pid)
            continue
        part_errors.pop(pid, None)
        if msgs:
            by_msg.setdefault(msgs, []).append(pid)
        if versions.get(pid) != ver:
            versions[pid] = ver
            updated.append(pid)
    logs = [f"[{', '.join(p)}]\n{m}" for m, p in by_msg.items()]
    broadcast("parts", {"parts": parts_meta(), "updated": updated})
    state = "error" if any(p in part_errors for p in ids) else ("warning" if logs else "ok")
    set_status(state, "\n\n".join(logs), seconds=round(time.time() - t0, 1), updated=updated)
    fams = {i.split(":")[0] for i in ids}
    threading.Thread(target=run_checks, args=(sorted(f + ".scad" for f in fams),), daemon=True).start()


# ---- collision checks ----------------------------------------------------------
def echo_var(f, define, var):
    out = OUT / f"echo-{uuid.uuid4().hex}.echo"
    subprocess.run(["openscad", "-o", str(out), "-D", define, str(HERE / f)], capture_output=True)
    txt = out.read_text() if out.exists() else ""
    out.unlink(missing_ok=True)
    m = re.search(rf'^ECHO: {var} = "?([^"\n]*)"?$', txt, re.M)
    return m.group(1) if m else None


def check_one(f, i):
    out = OUT / f"check-{uuid.uuid4().hex}.stl"
    r = subprocess.run(["openscad", "--backend=manifold", "-D", f"check={i}", "-o", str(out), str(HERE / f)],
                       capture_output=True, text=True)
    out.unlink(missing_ok=True)
    return None if "empty" in (r.stdout + r.stderr).lower() else echo_var(f, f"echo_name={i}", "COMP_NAME")


def run_checks(files):
    for f in files:
        n = echo_var(f, "echo_count=true", "COMP_COUNT")
        if not n:
            continue
        hits = [h for h in POOL.map(lambda i: check_one(f, i), range(int(n))) if h]
        status["checks"][f] = hits
    broadcast("status", status)


# ---- file watcher --------------------------------------------------------------
def watch():
    def snap():
        return {p.name: p.stat().st_mtime for p in HERE.iterdir()
                if p.suffix in (".scad", ".html") or p.name == "web.py"}
    last = snap()
    while True:
        time.sleep(0.4)
        try:
            now = snap()
        except FileNotFoundError:
            continue
        changed = {k for k in now if last.get(k) != now[k]} | (set(last) - set(now))
        if not changed:
            continue
        time.sleep(0.3)          # let an editor finish writing
        last = snap()
        if "web.py" in changed:
            importlib.reload(web)
            build(None)
        elif changed & {"viewer.html"}:
            broadcast("reload", {})
        scad = {c for c in changed if c.endswith(".scad")}
        if scad and "web.py" not in changed:
            build(scad)


# ---- HTTP ----------------------------------------------------------------------
class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def send(self, code, body, ctype="application/json", extra=None):
        if isinstance(body, (dict, list)):
            body = json.dumps(body).encode()
        elif isinstance(body, str):
            body = body.encode()
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"{}")

    def do_GET(self):
        path = self.path.split("?")[0]
        if path in ("/", "/index.html"):
            return self.send(200, (HERE / "viewer.html").read_text(), "text/html; charset=utf-8")
        if path == "/api/parts":
            return self.send(200, parts_meta())
        if path == "/api/status":
            return self.send(200, status)
        if path == "/api/state":
            return self.send(200, client_state)
        if path.startswith("/stl/"):
            f = STL / (urllib.parse.unquote(path[5:]).replace(":", "-") + ".stl")
            if f.exists():
                return self.send(200, f.read_bytes(), "model/stl")
            return self.send(404, {"error": "no such part"})
        if path == "/events":
            return self.events()
        self.send(404, {"error": "not found"})

    def events(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        q = queue.Queue()
        with LOCK:
            clients.append(q)
        try:
            self.wfile.write(f"event: status\ndata: {json.dumps(status)}\n\n".encode())
            self.wfile.flush()
            while True:
                try:
                    msg = q.get(timeout=15)
                except queue.Empty:
                    msg = b": ping\n\n"
                self.wfile.write(msg)
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            pass
        finally:
            with LOCK:
                clients.remove(q)

    def do_POST(self):
        path = self.path.split("?")[0]
        try:
            data = self.body()
        except json.JSONDecodeError as e:
            return self.send(400, {"error": f"bad JSON: {e}"})
        if path == "/api/view":
            broadcast("view", data)
            return self.send(200, {"ok": True, "viewers": len(clients)})
        if path == "/api/rebuild":
            threading.Thread(target=build, daemon=True).start()
            return self.send(200, {"ok": True})
        if path == "/api/state":           # viewer reports what it shows
            client_state.clear()
            client_state.update(data)
            return self.send(200, {"ok": True})
        if path == "/api/snapshot":        # ask a viewer for a screenshot
            if not clients:
                return self.send(503, {"error": "no viewer open"})
            rid = uuid.uuid4().hex
            ev = threading.Event()
            snapshots[rid] = {"event": ev, "png": None}
            broadcast("snapshot", {"id": rid, "view": data.get("view")})
            if not ev.wait(data.get("timeout", 15)):
                snapshots.pop(rid, None)
                return self.send(504, {"error": "viewer did not answer"})
            png = snapshots.pop(rid)["png"]
            out = pathlib.Path(data.get("path") or OUT / "snap.png")
            out.write_bytes(png)
            return self.send(200, {"ok": True, "path": str(out)})
        if path == "/api/snapshot-data":
            import base64
            s = snapshots.get(data.get("id"))
            if s:
                s["png"] = base64.b64decode(data["png"].split(",", 1)[1])
                s["event"].set()
            return self.send(200, {"ok": True})
        self.send(404, {"error": "not found"})


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8765)
    args = ap.parse_args()
    OUT.mkdir(exist_ok=True)
    # serve whatever STLs exist right away, then rebuild everything
    for p in web.PARTS:
        f = STL / (p[0].replace(":", "-") + ".stl")
        if f.exists():
            versions[p[0]] = hashlib.sha1(f.read_bytes()).hexdigest()[:12]
    threading.Thread(target=build, daemon=True).start()
    threading.Thread(target=watch, daemon=True).start()
    srv = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    srv.daemon_threads = True
    print(f"enclosure viewer: http://localhost:{args.port}", flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    main()
