#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Run the RP2350 native Linux performance benchmark suite on an attached board.

Measures baselines across every major performance axis:
  - Idle memory footprint (MemUsed, MemFree, Slab, KernelStack, MmapCopy, ATrans)
  - Syscall latency, FDPIC vs ATRANS pipe round-trips, /proc/atrans switch cycles
  - ATRANS memory ops: brk growth, anonymous/file mmap, small & 512 KiB fork, vfork+exec
  - Shell & XIP cache: ash 2000-iter loop, 30x echo|cat pipeline, seq|sed|grep, flash XIP read
  - SD card sequential write/read throughput + slot_waits / busy_us / xfer_us

Usage:
  tools/perf-bench.py [--ssh root@192.168.4.32 | --port /dev/cu.usbmodemnative1]
                      [--save FILE] [--compare BASELINE.json] [--no-lock] [--owner NAME]
"""
import argparse
import base64
import json
import os
import re
import shlex
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PERFBENCH_C = ROOT / "tests" / "perfbench.c"
BOARD_LOCK = ROOT / "tools" / "board-lock.sh"
BOARD_CMD = ROOT / "tools" / "board-cmd.py"

# Lower is better for latencies/times/memory-used; higher is better for throughput/rates/free-memory.
HIGHER_IS_BETTER = {
    "brk_grow_mbps",
    "mmap_anon_mbps",
    "sd_write_mbps",
    "sd_read_mbps",
    "xip_read_mbps",
    "mem_free_kib",
}


class BoardRunner:
    def __init__(self, ssh_target=None, port=None, timeout=120):
        self.ssh_target = ssh_target
        self.port = port
        self.timeout = timeout

    def run(self, cmd, timeout=None, check=True):
        t = timeout or self.timeout
        if self.ssh_target:
            argv = [
                "ssh",
                "-o", "BatchMode=yes",
                "-o", "ConnectTimeout=10",
                "-o", "StrictHostKeyChecking=no",
                "-o", "UserKnownHostsFile=/dev/null",
                "-o", "LogLevel=ERROR",
                "--",
                self.ssh_target,
                cmd,
            ]
        else:
            argv = [sys.executable, str(BOARD_CMD), "--timeout", str(int(t))]
            if self.port:
                argv += ["--port", self.port]
            argv += [cmd]
        r = subprocess.run(argv, check=False, capture_output=True, text=True, timeout=t + 15)
        if check and r.returncode != 0:
            raise RuntimeError(
                f"command failed (rc={r.returncode}): {cmd}\nstdout:\n{r.stdout}\nstderr:\n{r.stderr}"
            )
        return r.stdout


def parse_atrans(text):
    out = {}
    m = re.search(r"switches (\d+), avg (\d+) cycles, max (\d+)", text)
    if m:
        out["switches"] = int(m.group(1))
        out["switch_avg_cycles"] = int(m.group(2))
        out["switch_max_cycles"] = int(m.group(3))
    m = re.search(r"fork copies (\d+), avg (\d+) cycles, max (\d+), avg (\d+) bytes", text)
    if m:
        out["fork_copies"] = int(m.group(1))
        out["fork_avg_cycles"] = int(m.group(2))
        out["fork_avg_bytes"] = int(m.group(4))
    return out


def parse_sd_stats(text):
    out = {}
    for k in ("reads", "writes", "errors", "clock", "busy_us", "bytes", "xfer_us",
              "slot_waits", "mismatch", "bad_dest"):
        m = re.search(rf"\b{k}\s+(\d+)", text)
        if m:
            out[k] = int(m.group(1))
    return out


def parse_meminfo(text):
    out = {}
    for line in text.splitlines():
        m = re.match(r"^(\w+):\s+(\d+)\s+kB", line.strip())
        if m:
            out[m.group(1)] = int(m.group(2))
    return out


def upload_bytes(board, data, remote_path):
    """Upload bytes safely in chunks below ttyRC0's 256-byte RX ring."""
    b64 = base64.b64encode(data).decode("ascii")
    b64_path = f"{remote_path}.b64"
    board.run(f"rm -f {shlex.quote(b64_path)} {shlex.quote(remote_path)}")
    chunk_size = 128 if not board.ssh_target else 4096
    for i in range(0, len(b64), chunk_size):
        chunk = b64[i : i + chunk_size]
        board.run(f"printf '%s' '{chunk}' >> {shlex.quote(b64_path)}")
    board.run(f"base64 -d {shlex.quote(b64_path)} > {shlex.quote(remote_path)} && rm -f {shlex.quote(b64_path)}")


def upload_perfbench(board):
    board.run("rm -f /tmp/perfbench")
    upload_bytes(board, PERFBENCH_C.read_bytes(), "/tmp/perfbench.c")
    board.run("tcc -o /tmp/perfbench /tmp/perfbench.c", timeout=60)


def parse_bench_lines(text):
    metrics = {}
    for line in text.splitlines():
        m = re.match(r"^BENCH\s+(\S+)\s+([0-9]+(?:\.[0-9]+)?)\s*(.*)$", line.strip())
        if m:
            val_s = m.group(2)
            val = float(val_s) if "." in val_s else int(val_s)
            metrics[m.group(1)] = {"value": val, "unit": m.group(3).strip()}
    return metrics


def detect_cpu_mhz(dt_hex, dmesg_pio):
    h = dt_hex.strip()
    if len(h) == 8 and all(c in "0123456789abcdefABCDEF" for c in h):
        hz = int(h, 16)
        if 50_000_000 <= hz <= 600_000_000:
            return hz / 1_000_000.0
    m = re.search(r"PIO[12],\s+(\d+)\s+MHz", dmesg_pio)
    if m:
        return float(m.group(1))
    return 336.0


def run_suite(board, skip_sd=False):
    results = {"meta": {}, "metrics": {}}
    # Suppress ash history writes on JFFS2 (/home/root/.ash_history) so serial
    # commands do not wake jffs2_gcd_mtd3 mid-benchmark. Never set HISTFILE=/dev/null:
    # BusyBox ash saves history via rename(<file>.<pid>.new, HISTFILE), which would
    # replace /dev/null with a regular file in devtmpfs!
    if not board.ssh_target:
        board.run("unset HISTFILE; HISTFILESIZE=0")

    info = board.run(
        "uname -a; echo ---; cat /proc/meminfo; echo ---; "
        "hexdump -ve '1/1 \"%02x\"' /proc/device-tree/soc/pwm@400a8000/clock-frequency 2>/dev/null || true; "
        "echo ''; echo ---; dmesg | grep -m1 'PIO[12], .* MHz' || true"
    )
    parts = info.split("---\n")
    lines = parts[0].splitlines() if parts else []
    results["meta"]["uname"] = lines[0] if lines else ""
    results["meta"]["timestamp"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())

    dt_hex = parts[2] if len(parts) >= 3 else ""
    dmesg_pio = parts[3] if len(parts) >= 4 else ""
    cpu_mhz = detect_cpu_mhz(dt_hex, dmesg_pio)
    results["meta"]["cpu_mhz"] = round(cpu_mhz)

    # Record idle memory snapshot before compiling/running benchmarks
    if len(parts) >= 2:
        mem = parse_meminfo(parts[1])
        if "MemTotal" in mem and "MemFree" in mem:
            results["metrics"]["mem_used_kib"] = {
                "value": mem["MemTotal"] - mem["MemFree"],
                "unit": "KiB",
            }
            results["metrics"]["mem_free_kib"] = {
                "value": mem["MemFree"],
                "unit": "KiB",
            }
        for mk, key in (
            ("Slab", "slab_kib"),
            ("KernelStack", "kernel_stack_kib"),
            ("MmapCopy", "mmap_copy_kib"),
            ("ATransBlocks", "atrans_blocks_kib"),
            ("ATransText", "atrans_text_kib"),
        ):
            if mk in mem:
                results["metrics"][key] = {"value": mem[mk], "unit": "KiB"}

    try:
        # 1. C microbenchmarks (syscall, ATRANS pipe RTT, brk, mmap, fork, vfork+exec)
        upload_perfbench(board)
        atrans_before = parse_atrans(board.run("cat /proc/atrans"))
        c_out = board.run("/tmp/perfbench", timeout=120)
        atrans_after = parse_atrans(board.run("cat /proc/atrans"))
        results["metrics"].update(parse_bench_lines(c_out))

        # Derive switch cycles during perfbench run (guard against integer-truncation drift)
        if "switches" in atrans_before and "switches" in atrans_after:
            ds = atrans_after["switches"] - atrans_before["switches"]
            if ds > 0:
                c0 = atrans_before["switches"] * atrans_before["switch_avg_cycles"]
                c1 = atrans_after["switches"] * atrans_after["switch_avg_cycles"]
                avg_cyc = (c1 - c0) / ds
                if avg_cyc > 0:
                    results["metrics"]["atrans_switch_avg_us"] = {
                        "value": round(avg_cyc / cpu_mhz, 1),
                        "unit": f"us (at {round(cpu_mhz)} MHz)",
                    }

        # 2. FDPIC pipe round-trip (baseline without ATRANS flush)
        pp_out = board.run("/usr/bin/pingpong", timeout=60)
        m = re.search(r"pipe round trip \(FDPIC, no ATRANS\):\s*(\d+)\s*x0\.1 us", pp_out)
        if m:
            results["metrics"]["fdpic_pipe_rtt_us"] = {
                "value": round(int(m.group(1)) / 10.0, 1),
                "unit": "us",
            }

        # 3. Shell / XIP / flash / compute benchmarks using monotonic ms timer via /tmp/tmr
        timer_c = r"""
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <time.h>
#include <unistd.h>
#include <sys/wait.h>
static uint64_t now_us(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return (uint64_t)t.tv_sec*1000000ULL+t.tv_nsec/1000ULL;}
int main(int argc,char **argv){
  if(argc<3)return 2;
  uint64_t t0=now_us();
  pid_t p=vfork();
  if(p==0){execvp(argv[2],argv+2);_exit(127);}
  int st=0;waitpid(p,&st,0);
  uint64_t dt=now_us()-t0;
  printf("BENCH %s %llu ms\n",argv[1],(unsigned long long)(dt/1000ULL));
  return WIFEXITED(st)?WEXITSTATUS(st):1;
}
"""
        upload_bytes(board, timer_c.encode("ascii"), "/tmp/tmr.c")
        board.run("tcc -o /tmp/tmr /tmp/tmr.c && rm -f /tmp/tmr.c", timeout=60)

        # ash 2000-iteration loop + XIP cache hit rate
        ash_out = board.run(
            "echo 0 > /proc/xipcache; "
            "/tmp/tmr ash_loop_2000_ms /bin/sh -c 'i=0; while [ $i -lt 2000 ]; do i=$((i+1)); done'; "
            "cat /proc/xipcache",
            timeout=60,
        )
        results["metrics"].update(parse_bench_lines(ash_out))
        mx = re.search(r"hit%\s+([0-9]+\.[0-9]+)", ash_out)
        if mx:
            results["metrics"]["ash_xip_hit_pct"] = {"value": float(mx.group(1)), "unit": "%"}

        # 30x echo | cat pipeline
        pipe30_out = board.run(
            "/tmp/tmr pipe_30x_echo_cat_ms /bin/sh -c 'i=0; while [ $i -lt 30 ]; do echo x | cat > /dev/null; i=$((i+1)); done'",
            timeout=60,
        )
        results["metrics"].update(parse_bench_lines(pipe30_out))

        # seq 3000 | sed | grep
        sed_out = board.run(
            "/tmp/tmr seq3000_sed_grep_ms /bin/sh -c 'seq 3000 | sed s/0/X/g | grep X | wc -l > /dev/null'",
            timeout=60,
        )
        results["metrics"].update(parse_bench_lines(sed_out))

        # Flash XIP read (/xip/usr/bin/micropython.bin, fallback /bin/busybox)
        xip_out = board.run(
            "echo 3 > /proc/sys/vm/drop_caches; "
            "f=/xip/usr/bin/micropython.bin; [ -r $f ] || f=/bin/busybox; "
            "/tmp/tmr xip_md5_micropython_ms /bin/sh -c \"md5sum $f > /dev/null\"",
            timeout=60,
        )
        results["metrics"].update(parse_bench_lines(xip_out))

        # 512 KiB md5sum (CPU + pipe)
        md5_out = board.run(
            "/tmp/tmr md5_512k_ms /bin/sh -c 'dd if=/dev/zero bs=64k count=8 2>/dev/null | md5sum > /dev/null'",
            timeout=60,
        )
        results["metrics"].update(parse_bench_lines(md5_out))

        # Lua int + float microbench (measures userland CPU & soft-float)
        lua_out = board.run(
            "/tmp/tmr lua_compute_ms /usr/bin/lua -e 'local s=0.0; for i=1,50000 do s=s+(i*0.5)/(i+1.0) end'",
            timeout=60,
        )
        results["metrics"].update(parse_bench_lines(lua_out))

        # 4. SD card sequential 4 MiB write & read
        if not skip_sd:
            has_sd = board.run("grep -q ' /mnt/sd ' /proc/mounts && echo yes || echo no").strip()
            if has_sd == "yes":
                sd0 = parse_sd_stats(board.run("cat /sys/bus/platform/devices/20068000.sd/stats"))
                w_out = board.run(
                    "/tmp/tmr sd_write_4m_ms /bin/sh -c 'dd if=/dev/zero of=/mnt/sd/.perfbench.tmp bs=64k count=64 conv=fsync 2>/dev/null'",
                    timeout=90,
                )
                sd1 = parse_sd_stats(board.run("cat /sys/bus/platform/devices/20068000.sd/stats"))
                r_out = board.run(
                    "echo 3 > /proc/sys/vm/drop_caches; "
                    "/tmp/tmr sd_read_4m_ms /bin/sh -c 'dd if=/mnt/sd/.perfbench.tmp of=/dev/null bs=64k 2>/dev/null'; "
                    "rm -f /mnt/sd/.perfbench.tmp",
                    timeout=90,
                )
                sd2 = parse_sd_stats(board.run("cat /sys/bus/platform/devices/20068000.sd/stats"))
                wm = parse_bench_lines(w_out)
                rm = parse_bench_lines(r_out)
                results["metrics"].update(wm)
                results["metrics"].update(rm)
                if "sd_write_4m_ms" in wm and wm["sd_write_4m_ms"]["value"] > 0:
                    results["metrics"]["sd_write_mbps"] = {
                        "value": round((4.0 * 1024 * 1024) / (wm["sd_write_4m_ms"]["value"] * 1000.0), 2),
                        "unit": "MB/s",
                    }
                if "sd_read_4m_ms" in rm and rm["sd_read_4m_ms"]["value"] > 0:
                    results["metrics"]["sd_read_mbps"] = {
                        "value": round((4.0 * 1024 * 1024) / (rm["sd_read_4m_ms"]["value"] * 1000.0), 2),
                        "unit": "MB/s",
                    }
                if "slot_waits" in sd1 and "slot_waits" in sd2:
                    results["metrics"]["sd_read_slot_waits"] = {
                        "value": sd2["slot_waits"] - sd1["slot_waits"],
                        "unit": "waits",
                    }
                if "mismatch" in sd0 and "mismatch" in sd2:
                    results["metrics"]["sd_crc_mismatch"] = {
                        "value": sd2["mismatch"] - sd0["mismatch"],
                        "unit": "errors",
                    }
    finally:
        board.run("rm -f /tmp/perfbench /tmp/perfbench.c /tmp/perfbench.c.b64 /tmp/tmr /tmp/tmr.c /tmp/tmr.c.b64 /mnt/sd/.perfbench.tmp", check=False)

    return results


def print_report(results, baseline=None):
    print(f"Kernel: {results['meta'].get('uname', '?')}")
    print(f"Time:   {results['meta'].get('timestamp', '?')}")
    print()
    if baseline:
        print(f"{'Metric':<26} {'Baseline':>12} {'Current':>12} {'Delta':>14}  Unit")
        print("-" * 78)
        bmap = baseline.get("metrics", {})
        for k, item in results["metrics"].items():
            cur = item["value"]
            unit = item["unit"]
            b = bmap.get(k, {}).get("value")
            if b is not None and b != 0:
                pct = (cur - b) / b * 100.0
                better = (pct > 0) if k in HIGHER_IS_BETTER else (pct < 0)
                mark = "+" if (abs(pct) >= 2.0 and better) else ("!" if (abs(pct) >= 2.0 and not better) else " ")
                tag = f"{pct:+.1f}% {mark}"
                print(f"{k:<26} {b!s:>12} {cur!s:>12} {tag:>14}  {unit}")
            else:
                print(f"{k:<26} {'-':>12} {cur!s:>12} {'-':>14}  {unit}")
    else:
        print(f"{'Metric':<26} {'Value':>12}  Unit")
        print("-" * 52)
        for k, item in results["metrics"].items():
            print(f"{k:<26} {item['value']!s:>12}  {item['unit']}")


def main():
    ap = argparse.ArgumentParser(description="Run RP2350 native Linux performance benchmarks")
    ap.add_argument("--ssh", default=None, help="SSH target (e.g. root@192.168.4.32)")
    ap.add_argument("--port", default=None, help="Serial console port (default: auto /dev/cu.usbmodemnative*)")
    ap.add_argument("--save", default=None, help="Save JSON results to FILE")
    ap.add_argument("--compare", default=None, help="Compare against baseline JSON FILE")
    ap.add_argument("--skip-sd", action="store_true", help="Skip SD card read/write test")
    ap.add_argument("--no-lock", action="store_true", help="Do not acquire/release tools/board-lock.sh")
    ap.add_argument("--owner", default=f"perf-bench-{os.getpid()}", help="Owner name for board-lock.sh")
    a = ap.parse_args()

    signal.signal(signal.SIGTERM, lambda _s, _f: sys.exit(143))

    acquire_started = False
    try:
        if not a.no_lock:
            acquire_started = True
            subprocess.run([str(BOARD_LOCK), "acquire", a.owner, "600"], check=True)
        board = BoardRunner(ssh_target=a.ssh, port=a.port)
        results = run_suite(board, skip_sd=a.skip_sd)
        baseline = json.loads(Path(a.compare).read_text()) if a.compare else None
        print_report(results, baseline=baseline)
        if a.save:
            Path(a.save).parent.mkdir(parents=True, exist_ok=True)
            Path(a.save).write_text(json.dumps(results, indent=2) + "\n")
            print(f"\nSaved to {a.save}")
    finally:
        if acquire_started:
            subprocess.run([str(BOARD_LOCK), "release", a.owner], check=False)


if __name__ == "__main__":
    main()
