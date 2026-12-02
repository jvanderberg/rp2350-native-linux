#!/usr/bin/env python3
"""sigtest.py PROGRAM...: start pulse in a pty, wait for its first frame,
send it SIGTERM; print its exit status, whether it left the alternate
screen with the cursor shown, and whether the tty is back in canonical
mode with echo."""
import os, pty, select, signal, sys, termios, time
pid, fd = pty.fork()
if pid == 0:
    os.execvp(sys.argv[1], sys.argv[1:])
out = b""
while not out:
    if select.select([fd], [], [], 30)[0]:
        out += os.read(fd, 65536)
time.sleep(0.3)
os.kill(pid, signal.SIGTERM)
end = time.time() + 5
while time.time() < end:
    if select.select([fd], [], [], 0.1)[0]:
        try:
            d = os.read(fd, 65536)
        except OSError:
            break
        if not d:
            break
        out += d
lflag = termios.tcgetattr(fd)[3]
_, st = os.waitpid(pid, 0)
print("exit %d, restored screen %s, canonical+echo %s" % (
    os.waitstatus_to_exitcode(st), out.endswith(b"\x1b[0m\x1b[?25h\x1b[?1049l"),
    bool(lflag & termios.ICANON) and bool(lflag & termios.ECHO)))
