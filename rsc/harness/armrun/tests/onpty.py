# onpty.py ARMRUN EXE [kill]: run EXE under armrun with stdin a pty (stdout
# and stderr pipes), print its stdout, then the pty's mode once armrun has
# ended ("after:"), and exit with its status (128+N for a signal). kill:
# send armrun SIGTERM after the program's first line.
import os, signal, subprocess, sys, termios
armrun, exe = sys.argv[1], sys.argv[2]
kill = len(sys.argv) > 3 and sys.argv[3] == "kill"
m, s = os.openpty()
p = subprocess.Popen([armrun, "-t", "60", exe], stdin=s, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
out = b""
if kill:
    out = p.stdout.readline()
    p.send_signal(signal.SIGTERM)
o, e = p.communicate()
sys.stdout.buffer.write(out + o)
sys.stderr.buffer.write(e)
lf = termios.tcgetattr(s)[3]
print("after: canonical %s, echo %s" % (str(bool(lf & termios.ICANON)).lower(), str(bool(lf & termios.ECHO)).lower()))
sys.exit(128 - p.returncode if p.returncode < 0 else p.returncode)
