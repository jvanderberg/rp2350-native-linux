#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""One-command hardware-in-the-loop smoke validation suite for RP2350 native Linux.

Validates an attached board across kernel hygiene, memory footprint, ATRANS
tests, direct device mmap permissions, MicroPython rp2.DMA, ATRANS swap,
persistent /home JFFS2, inetd / SSH / crystalx-web, and HDMI / vt-watch
(with optional USB HDMI capture verification via ffmpeg).

Usage:
  tools/hw-smoke.py [--port /dev/cu.usbmodemnative1] [--ssh root@IP]
                    [--hdmi-capture "Guermok USB3 Video"]
                    [--skip-swap] [--skip-net] [--no-lock]
"""
import argparse
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BOARD_LOCK = ROOT / "tools" / "board-lock.sh"
BOARD_CMD = ROOT / "tools" / "board-cmd.py"

DMESG_BAD = re.compile(
    r"\b(BUG:|Oops:|WARNING:|Call trace:|BusFault|MemManage|HardFault|"
    r"Unable to handle kernel|Internal error:|Kernel panic)\b"
)


class Board:
    def __init__(self, port=None, timeout=90):
        self.port = port
        self.timeout = timeout

    def run(self, cmd, timeout=None, check=True):
        t = timeout or self.timeout
        argv = [sys.executable, str(BOARD_CMD), "--timeout", str(int(t))]
        if self.port:
            argv += ["--port", self.port]
        argv += [cmd]
        r = subprocess.run(argv, check=False, capture_output=True, text=True, timeout=t + 15)
        if check and r.returncode != 0:
            raise RuntimeError(f"cmd failed (rc={r.returncode}): {cmd}\n{r.stdout}\n{r.stderr}")
        return r.returncode, r.stdout, r.stderr


class Results:
    def __init__(self):
        self.passed = 0
        self.failed = 0
        self.skipped = 0

    def ok(self, name, detail=""):
        self.passed += 1
        extra = f"  ({detail})" if detail else ""
        print(f"  PASS  {name}{extra}")

    def fail(self, name, detail=""):
        self.failed += 1
        extra = f"  ({detail})" if detail else ""
        print(f"  FAIL  {name}{extra}")

    def skip(self, name, detail=""):
        self.skipped += 1
        extra = f"  ({detail})" if detail else ""
        print(f"  SKIP  {name}{extra}")

    def check(self, name, cond, detail=""):
        if cond:
            self.ok(name, detail)
        else:
            self.fail(name, detail)
        return bool(cond)


def parse_meminfo(text):
    out = {}
    for line in text.splitlines():
        m = re.match(r"^(\w+):\s+(\d+)\s+kB", line.strip())
        if m:
            out[m.group(1)] = int(m.group(2))
    return out


def check_dmesg(board, res, label):
    _, out, _ = board.run("dmesg")
    bad = [line for line in out.splitlines() if DMESG_BAD.search(line)]
    res.check(label, len(bad) == 0, "; ".join(bad[:3]) if bad else "clean")


def run_ssh_cmd(target, cmd, timeout=30):
    t0 = time.monotonic()
    try:
        r = subprocess.run(
            [
                "ssh",
                "-o", "BatchMode=yes",
                "-o", "ConnectTimeout=15",
                "-o", "StrictHostKeyChecking=no",
                "-o", "UserKnownHostsFile=/dev/null",
                "-o", "LogLevel=ERROR",
                target,
                cmd,
            ],
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        dt_ms = int((time.monotonic() - t0) * 1000)
        return r.returncode, r.stdout.strip(), r.stderr.strip(), dt_ms
    except subprocess.TimeoutExpired:
        dt_ms = int((time.monotonic() - t0) * 1000)
        return 124, "", f"timeout after {timeout}s", dt_ms


def check_hdmi_capture(device, res, label):
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tf:
        out_png = tf.name
    try:
        r = subprocess.run(
            [
                "ffmpeg", "-y",
                "-f", "avfoundation",
                "-framerate", "30",
                "-video_size", "1280x720",
                "-i", f"{device}:none",
                "-vf", "select='gte(n,12)'",
                "-frames:v", "1",
                "-update", "1",
                out_png,
            ],
            capture_output=True,
            text=True,
            timeout=15,
        )
        size = os.path.getsize(out_png) if os.path.exists(out_png) else 0
        # No-signal SMPTE color bars compress to ~4 KiB; real console/glassterm is >6 KiB
        res.check(label, r.returncode == 0 and size > 6000, f"png={size} B")
    finally:
        if os.path.exists(out_png):
            os.unlink(out_png)


def main():
    ap = argparse.ArgumentParser(description="RP2350 native Linux hardware smoke suite")
    ap.add_argument("--port", default=None, help="Serial console port")
    ap.add_argument("--ssh", default=None, help="SSH target (e.g. root@192.168.4.73); auto-detected if omitted")
    ap.add_argument("--hdmi-capture", default=None, help='AVFoundation capture device name (e.g. "Guermok USB3 Video")')
    ap.add_argument("--skip-swap", action="store_true", help="Skip ATRANS swap test")
    ap.add_argument("--skip-net", action="store_true", help="Skip network/SSH/HTTP checks")
    ap.add_argument("--no-lock", action="store_true", help="Do not acquire/release tools/board-lock.sh")
    ap.add_argument("--owner", default="hw-smoke", help="Owner name for board-lock.sh")
    a = ap.parse_args()

    res = Results()
    locked = False
    try:
        if not a.no_lock:
            subprocess.run([str(BOARD_LOCK), "acquire", a.owner, "600"], check=True)
            locked = True

        board = Board(port=a.port)
        # Keep JFFS2 quiet during the smoke run (never HISTFILE=/dev/null: ash renames over it!)
        board.run("unset HISTFILE; HISTFILESIZE=0")

        # 1. Boot & memory snapshot
        _, info, _ = board.run("uname -a; echo ---; cat /proc/meminfo; echo ---; cat /proc/sram 2>/dev/null || true")
        parts = info.split("---\n")
        uname = parts[0].strip() if parts else ""
        print(f"Target: {uname}\n")
        res.check("kernel alive", "Linux" in uname, uname.split()[2] if len(uname.split()) > 2 else "")
        check_dmesg(board, res, "dmesg clean (initial)")

        mem = parse_meminfo(parts[1]) if len(parts) > 1 else {}
        used = mem.get("MemTotal", 0) - mem.get("MemFree", 0)
        res.check(
            "memory snapshot",
            mem.get("MemTotal", 0) >= 8000 and mem.get("MemFree", 0) >= 2000,
            f"used={used} free={mem.get('MemFree',0)} slab={mem.get('Slab',0)} "
            f"kstack={mem.get('KernelStack',0)} mmap={mem.get('MmapCopy',0)} "
            f"atrans={mem.get('ATransBlocks',0)}/{mem.get('ATransText',0)} KiB",
        )

        # 2. ATRANS test suite (17/17 + selftest 35/35); </dev/null keeps ttyRC0's 0x0 winsize off tput
        rc, out, _ = board.run("/usr/libexec/atrans-tests/run-tests.sh </dev/null", timeout=120, check=False)
        m = re.search(r"run-tests:\s+(PASS|FAIL)\s+\((\d+)\s+passed,\s+(\d+)\s+failed\)", out)
        ok_atrans = rc == 0 and m is not None and m.group(1) == "PASS" and int(m.group(3)) == 0
        summary = m.group(0) if m else f"rc={rc}"
        res.check("ATRANS run-tests.sh", ok_atrans, summary)

        # 3. Direct device mmap RO rejection (/dev/pio1 -> EACCES)
        _, has_pio1, _ = board.run("[ -e /dev/pio1 ] && echo yes || echo no")
        if has_pio1.strip() == "yes":
            ro_src = (
                '#include <errno.h>\n#include <fcntl.h>\n#include <stdio.h>\n#include <sys/mman.h>\n'
                'int main(void){int fd=open("/dev/pio1",O_RDWR);'
                'void *p=mmap(0,4096,PROT_READ,MAP_SHARED,fd,0);'
                'printf("rc=%d errno=%d\\n",p==MAP_FAILED?-1:0,errno);return 0;}\n'
            )
            board.run("rm -f /tmp/ro.c /tmp/ro")
            for line in ro_src.splitlines():
                board.run(f"printf '%s\\n' '{line}' >> /tmp/ro.c")
            _, ro_out, _ = board.run("tcc -run /tmp/ro.c 2>&1; rm -f /tmp/ro.c", timeout=30, check=False)
            res.check(
                "/dev/pio1 RO mmap rejected",
                "rc=-1 errno=13" in ro_out,
                ro_out.strip().splitlines()[-1] if ro_out.strip() else "no output",
            )
        else:
            res.skip("/dev/pio1 RO mmap rejected", "/dev/pio1 absent")

        # 4. MicroPython rp2.DMA loopback on /dev/pio1 (typed array("I"))
        if has_pio1.strip() == "yes":
            _, has_mpy, _ = board.run("command -v micropython >/dev/null && echo yes || echo no")
            if has_mpy.strip() == "yes":
                dma_lines = [
                    "import array, rp2",
                    "@rp2.asm_pio()",
                    "def echo():",
                    "    pull()",
                    "    mov(isr, osr)",
                    "    push()",
                    "sm = rp2.StateMachine(4, echo, freq=10_000_000)",
                    "sm.active(1)",
                    "a = array.array('I', range(64))",
                    "b = array.array('I', [0] * 64)",
                    "tx = rp2.DMA(); rx = rp2.DMA()",
                    "rx.config(read=sm, write=b, count=64, ctrl=rx.pack_ctrl(size=2, inc_read=False))",
                    "tx.config(read=a, write=sm, count=64, ctrl=tx.pack_ctrl(size=2, inc_write=False))",
                    "rx.active(1); tx.active(1)",
                    "while rx.active() or tx.active(): pass",
                    "tx.close(); rx.close(); sm.active(0)",
                    "print('OK' if a == b else 'BAD')",
                ]
                board.run("rm -f /tmp/dma_smoke.py")
                for line in dma_lines:
                    board.run(f'printf "%s\\n" "{line}" >> /tmp/dma_smoke.py')
                _, dma_out, _ = board.run("micropython /tmp/dma_smoke.py 2>&1; rm -f /tmp/dma_smoke.py", timeout=30, check=False)
                res.check("MicroPython rp2.DMA array('I')", "OK" in dma_out, dma_out.strip().splitlines()[-1] if dma_out.strip() else "")
            else:
                res.skip("MicroPython rp2.DMA array('I')", "micropython absent")

        # 5. ATRANS swap smoke
        if a.skip_swap:
            res.skip("ATRANS swap", "--skip-swap")
        else:
            _, sw, _ = board.run("cat /proc/atrans-swap 2>/dev/null || true")
            if "swap:" in sw or "MiB" in sw or "KiB" in sw:
                rc, sw_out, _ = board.run("swaptest 2 128 2", timeout=90, check=False)
                res.check("ATRANS swaptest", rc == 0, sw_out.strip().splitlines()[-1] if sw_out.strip() else f"rc={rc}")
            else:
                res.skip("ATRANS swaptest", "no active swap device")

        # 6. Persistent /home JFFS2 write/sync/readback
        nonce = f"smoke-{int(time.time())}"
        _, h_out, _ = board.run(
            f"echo {nonce} > /home/.hw-smoke.tmp && sync && cat /home/.hw-smoke.tmp && rm -f /home/.hw-smoke.tmp && sync"
        )
        res.check("/home JFFS2 write+sync", nonce in h_out, nonce)

        # 7. Network / inetd / crystalx-web / SSH
        if a.skip_net:
            res.skip("network & remote services", "--skip-net")
        else:
            _, ps_out, _ = board.run("ps")
            res.check(
                "inetd or sshd running",
                ("inetd" in ps_out) or ("dropbear" in ps_out),
                "inetd" if "inetd" in ps_out else ("dropbear" if "dropbear" in ps_out else "none"),
            )
            if "inetd" in ps_out:
                _, tel_out, _ = board.run("(sleep 1; echo '') | nc -w 3 127.0.0.1 23 2>/dev/null | tr -cd '\\040-\\176'", timeout=15, check=False)
                res.check("telnetd -i banner (127.0.0.1:23)", "login:" in tel_out, tel_out.strip()[:40])
            _, http_out, _ = board.run("wget -qO- http://127.0.0.1:8080/ 2>/dev/null | head -c 64 || true")
            res.check("crystalx-web HTTP 200", "<!DOCTYPE" in http_out or "<html" in http_out.lower(), f"{len(http_out)} B")

            ssh_target = a.ssh
            if not ssh_target:
                _, ip_out, _ = board.run("ip -4 addr show eth0 2>/dev/null | sed -n 's/.*inet \\([0-9.]*\\).*/\\1/p'")
                ip = ip_out.strip().splitlines()[0] if ip_out.strip() else ""
                if ip:
                    ssh_target = f"root@{ip}"
            if ssh_target:
                rc1, out1, err1, ms1 = run_ssh_cmd(ssh_target, "echo ssh-ok")
                if rc1 == 124:
                    # Retry once (HDMI radiation into 2.4 GHz Wi-Fi can stall an initial SYN)
                    rc1, out1, err1, ms1 = run_ssh_cmd(ssh_target, "echo ssh-ok")
                res.check(f"SSH cold connect ({ssh_target})", rc1 == 0 and out1 == "ssh-ok", f"{ms1} ms" if rc1 == 0 else err1)
                if rc1 == 0:
                    rc2, out2, err2, ms2 = run_ssh_cmd(ssh_target, "echo ssh-ok2")
                    res.check(f"SSH repeat connect ({ssh_target})", rc2 == 0 and out2 == "ssh-ok2", f"{ms2} ms" if rc2 == 0 else err2)
            else:
                res.skip("SSH connect", "no IPv4 address on eth0")

        # 8. HDMI / glass-login / vt-watch
        _, has_glass, _ = board.run("[ -e /dev/glass ] && echo yes || echo no")
        if has_glass.strip() == "yes":
            _, gm, _ = board.run("glassmode 2>&1 || true")
            res.check("HDMI glassmode active", "mode:" in gm and "mode: off" not in gm, gm.splitlines()[0] if gm else "")
            _, ps1, _ = board.run("ps")
            hush_logins = [l for l in ps1.splitlines() if "hush" in l and "glass-login" in l]
            res.check("no FDPIC hush glass-login", len(hush_logins) == 0, f"found={len(hush_logins)}")
            has_vtwatch = "vt-watch" in ps1
            res.check("vt-watch running", has_vtwatch)
            if has_vtwatch:
                board.run("chvt 2")
                time.sleep(1.8)
                _, ps2, _ = board.run("ps")
                spawned_gt = "glassterm" in ps2
                spawned_gl = "glass-login" in ps2 and not any("hush" in l and "glass-login" in l for l in ps2.splitlines())
                res.check("vt-watch lazy spawn on chvt 2", spawned_gt and spawned_gl, f"glassterm={spawned_gt} c-glass-login={spawned_gl}")
                if a.hdmi_capture:
                    time.sleep(0.5)
                    check_hdmi_capture(a.hdmi_capture, res, "HDMI capture on tty2 (glassterm)")
                board.run("chvt 1")
                time.sleep(0.3)
        else:
            res.skip("HDMI / vt-watch checks", "/dev/glass absent (headless)")

        # 9. Final dmesg check
        check_dmesg(board, res, "dmesg clean (final)")

    finally:
        if locked:
            subprocess.run([str(BOARD_LOCK), "release", a.owner], check=False)

    print(f"\nSummary: {res.passed} passed, {res.failed} failed, {res.skipped} skipped")
    return 1 if res.failed else 0


if __name__ == "__main__":
    sys.exit(main())
