#!/usr/bin/env python3
"""drive.py: run pulse (C or Rust) in a pty through a scripted session and
record what it draws.

  drive.py [--size COLSxROWS] [--switch CMD] [--step SECS] [--pipe]
           [--steps A:B] OUT -- PROGRAM...

--steps A:B runs only STEPS[A:B] (then q): the board is too slow to fit
them all between two samples.

PROGRAM runs in a new pty (it may be `ssh -tt board ...`). With --pipe
it runs with pipes for stdin and stdout instead (stderr discarded), its
size from $COLUMNS and $LINES, and the resize steps are skipped: for
armrun, which has no terminal ioctls. The timeline
counts from T0, pulse's first frame (after its first two samples):

  T0+0.1   CMD renames fixture b to cur. CMD is started with the session
           and must wait for a line on stdin before it renames (`read x
           && mv ...`), so a slow start (ssh to the board, a shell there)
           is not on the clock; drive.py writes the line and waits for it
  then     '-' '-': interval 2 s, then 5 s (the sample at T0+1 s then
           schedules the next at T0+6 s, after the script ends)
  T0+0.7   wait for that sample's frame, snapshot "start", then each
           step below and a snapshot after it

Each wait lasts until output has been quiet for STEP seconds (default
0.07): on the board a sample of the fixture tree takes about 0.8 s, so
the T0+1 s sample's frame comes at about T0+1.9 s.

Writes OUT.raw (every byte pulse wrote) and OUT.txt (the snapshots: the
text, then each row's colour runs). The exit status is the last line.
"""
import os, pty, select, signal, struct, sys, time, fcntl, termios, subprocess

STEPS = [
    ("j", b"j"), ("j", b"j"), ("k", b"k"),
    ("pgdn", b"\x1b[6~"), ("pgup", b"\x1b[5~"),
    ("down", b"\x1b[B"), ("up", b"\x1b[A"), ("downO", b"\x1bOB"),
    ("s:mem", b"s"), ("s:pid", b"s"), ("s:name", b"s"), ("r", b"r"),
    ("s:cpu", b"s"), ("r", b"r"),
    ("+", b"+"), ("+", b"+"), ("+", b"+"), ("=", b"="), ("_", b"_"),
    ("resize 120x40", (120, 40)), ("resize 60x15", (60, 15)),
    ("resize 80x24", (80, 24)), ("G", b"G"),
    ("q", b"q"),
]


class Screen:
    def __init__(self, cols, rows):
        self.resize(cols, rows)
        self.r = self.c = 0
        self.fg, self.bg, self.bold = -1, -1, 0
        self.pend = b""

    def resize(self, cols, rows):
        self.cols, self.rows = cols, rows
        self.clear()

    def clear(self):
        self.cells = [[(" ", -1, -1, 0) for _ in range(self.cols)] for _ in range(self.rows)]

    def feed(self, data):
        data = self.pend + data
        self.pend = b""
        i = 0
        n = len(data)
        while i < n:
            b = data[i]
            if b == 0x1B:
                if i + 1 >= n:
                    self.pend = data[i:]
                    return
                if data[i + 1] != 0x5B:  # not CSI
                    i += 2
                    continue
                j = i + 2
                while j < n and not (0x40 <= data[j] <= 0x7E):
                    j += 1
                if j >= n:
                    self.pend = data[i:]
                    return
                self.csi(data[i + 2:j].decode(), chr(data[j]))
                i = j + 1
                continue
            if b < 0x20:
                i += 1
                continue
            k = 1 if b < 0x80 else 2 if b < 0xE0 else 3 if b < 0xF0 else 4
            if i + k > n:
                self.pend = data[i:]
                return
            ch = data[i:i + k].decode("utf-8", "replace")
            if 0 <= self.r < self.rows and 0 <= self.c < self.cols:
                self.cells[self.r][self.c] = (ch, self.fg, self.bg, self.bold)
            self.c += 1
            i += k

    def csi(self, p, f):
        if f == "H":
            a = (p.split(";") + ["1", "1"])[:2]
            self.r, self.c = int(a[0] or 1) - 1, int(a[1] or 1) - 1
        elif f == "J" and p == "2":
            self.clear()
        elif f == "m":
            a = [int(x) if x else 0 for x in p.split(";")] if p else [0]
            k = 0
            while k < len(a):
                x = a[k]
                if x == 0:
                    self.fg, self.bg, self.bold = -1, -1, 0
                elif x == 1:
                    self.bold = 1
                elif x == 22:
                    self.bold = 0
                elif x in (38, 48) and k + 2 < len(a) and a[k + 1] == 5:
                    if x == 38:
                        self.fg = a[k + 2]
                    else:
                        self.bg = a[k + 2]
                    k += 2
                k += 1

    def dump(self, title):
        out = ["=== " + title + " (%dx%d)" % (self.cols, self.rows)]
        out += ["|" + "".join(c[0] for c in row) + "|" for row in self.cells]
        for y, row in enumerate(self.cells):
            runs, prev, start = [], None, 0
            for x, c in enumerate(row + [None]):
                a = c[1:] if c else None
                if a != prev:
                    if prev is not None and prev != (-1, -1, 0):
                        runs.append("%d-%d:%d/%d%s" % (start, x - 1, prev[0], prev[1], "b" if prev[2] else ""))
                    prev, start = a, x
            out.append("%2d %s" % (y + 1, " ".join(runs)))
        return "\n".join(out) + "\n"


def set_size(fd, cols, rows):
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))


def main():
    args = sys.argv[1:]
    cols, rows, switch, step, pipe = 100, 32, None, 0.07, False
    steps = STEPS
    while args and args[0] != "--" and args[0].startswith("--"):
        o = args.pop(0)
        if o == "--size":
            cols, rows = map(int, args.pop(0).split("x"))
        elif o == "--switch":
            switch = args.pop(0)
        elif o == "--step":
            step = float(args.pop(0))
        elif o == "--pipe":
            pipe = True
        elif o == "--steps":
            a, b = args.pop(0).split(":")
            steps = STEPS[int(a or 0):int(b) if b else len(STEPS)]
            if steps[-1][0] != "q":
                steps.append(("q", b"q"))
    out = args.pop(0)
    assert args.pop(0) == "--"
    prog = args

    sw = None
    if switch:
        sw = subprocess.Popen(switch, shell=True, stdin=subprocess.PIPE)
    if pipe:
        env = dict(os.environ, COLUMNS=str(cols), LINES=str(rows), TERM="xterm-256color")
        child = subprocess.Popen(prog, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 stderr=subprocess.DEVNULL, env=env)
        fd, wfd = child.stdout.fileno(), child.stdin.fileno()
    else:
        pid, fd = pty.fork()
        if pid == 0:
            os.environ["TERM"] = "xterm-256color"
            set_size(0, cols, rows)  # before exec, so ssh -tt sends it
            os.execvp(prog[0], prog)
        set_size(fd, cols, rows)
        wfd = fd
    scr = Screen(cols, rows)
    raw = bytearray()
    snaps = []

    def pump(until):
        while True:
            t = until - time.monotonic()
            if t <= 0:
                return True
            r, _, _ = select.select([fd], [], [], t)
            if r:
                try:
                    d = os.read(fd, 65536)
                except OSError:
                    return False
                if not d:
                    return False
                raw.extend(d)
                scr.feed(d)

    def settle(mx, new=True):
        """Read until output has been quiet for STEP seconds (after some
        new output, if new), or for mx seconds in all."""
        end = time.monotonic() + mx
        n = len(raw)
        while time.monotonic() < end:
            got = len(raw)
            if not pump(min(end, time.monotonic() + step)):
                return False
            if len(raw) == got and (got > n or not new):
                return True
        return True

    # T0: the first frame (pulse's first two samples are done)
    deadline = time.monotonic() + 60
    while not raw and time.monotonic() < deadline:
        pump(time.monotonic() + 0.05)
    t0 = time.monotonic()
    settle(2, new=False)
    if sw:
        sw.stdin.write(b"go\n")
        sw.stdin.close()
        sw.wait()
        if time.monotonic() - t0 > 0.7:
            print("warning: the fixture switch ended at T0+%.2f s" % (time.monotonic() - t0), file=sys.stderr)
    os.write(wfd, b"-")
    pump(time.monotonic() + 0.05)
    os.write(wfd, b"-")
    # the third sample (pulse's timer, T0+1 s), the first to see b
    pump(t0 + 0.7)
    settle(3)
    snaps.append(scr.dump("start"))
    alive = True
    for name, act in steps:
        if isinstance(act, tuple):
            if pipe:
                continue
            set_size(fd, *act)
            scr.resize(*act)
        else:
            os.write(wfd, act)
        ts = time.monotonic()
        alive = settle(0.6)
        if os.environ.get("DRIVE_DEBUG"):
            print("%-14s %.2f s, T0+%.2f" % (name, time.monotonic() - ts, time.monotonic() - t0), file=sys.stderr)
        snaps.append(scr.dump(name))
        if not alive:
            break
    last_step = time.monotonic() - t0
    end = time.monotonic() + 5
    while alive and time.monotonic() < end:
        alive = pump(time.monotonic() + 0.1)
    if pipe:
        status = child.wait()
    else:
        st = 0
        try:
            _, st = os.waitpid(pid, 0)
        except ChildProcessError:
            pass
        status = os.waitstatus_to_exitcode(st)
    if last_step > 5.9:
        print("warning: the session ran past T0+6 s, the next sample (%.1f s)" % last_step, file=sys.stderr)
    with open(out + ".raw", "wb") as f:
        f.write(raw)
    with open(out + ".txt", "w") as f:
        f.write("".join(snaps))
        f.write("exit status %d\n" % status)
    print("%s: %d bytes, %d snapshots, exit %d" % (out, len(raw), len(snaps), status))


main()
