#!/usr/bin/env python3
"""fuzz.py: the differential fuzzer (plan section 8, "Fuzzing").

    rsc/harness/fuzz.sh [--n N | --minutes M] [--seed S] [--batch B] [--jobs J]
                        [--size X] [--hazard P] [--no-reduce] [--keep] [--m5] [--m6] [--m7]
    rsc/harness/fuzz.sh --reduce FILE.rs      reduce one saved program again
    rsc/harness/fuzz.sh --check FILE.rs...    classify programs (no reduction)

Each program comes from gen.py (seeded: seed S, S+1, ...). As run.sh does
for run-pass, the oracle is host rustc for armv7-unknown-linux-musleabi,
the candidate rsc-host --emit=obj; in the rp2350-native-tcc image
harness/in-container.sh runs the oracle under qemu-arm, links each
candidate with the board's cross tcc and librsrt.a and runs it, and
compare.py's rules decide: stdout (floats as values), the status class
and a panic's LINE:COL.

A batch of B programs is one `docker exec` in one container that lives
as long as the fuzzer. Each batch has its own work directory under
rsc/target/harness/ (removed after), so concurrent fuzzers are fine.

A mismatch is classified:
  rsc-reject     rsc reports an error on a program rustc accepts (the worst)
  rsc-crash      rsc-host panics or dies
  link-fail      rsc's object doesn't link (the cross tcc and librsrt.a)
  cand-crash     the candidate dies (a signal, a timeout) where the oracle doesn't
  wrong-outcome  the status class or the panic location differs
  wrong-output   stdout differs
  rsc-bloat      a function in rsc's object has over FN_MAX bytes of code (at over
                 FN_RATIO times its source's), or over
                 RATIO_MIN bytes at over RATIO_MAX times its source's
  rsc-slow       rsc-host took over SLOW_S seconds (confirmed alone; the signature names
                 the slowest pass of -Z time-passes), or it timed out (60 s)
                 (both: even when the outcomes agree, and a mismatch wins; reduced
                 without a container, except a timeout)
and reduced (reduce.py: blocks, then lines, keeping the same class and,
for the first three, the same message) to harness/fuzz/found/CLASS-SIG/:
min.rs (the reproducer), orig.rs, info.txt (seed, options, the
difference) and seeds.txt (every seed that showed the same signature).
gen-invalid (rustc rejects the program: a generator bug) goes to
found/gen-invalid/.
"""
import argparse
import concurrent.futures as cf
import hashlib
import importlib.util
import json
import os
import re
import struct
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
H = os.path.dirname(HERE)
R = os.path.dirname(H)
REPO = os.path.dirname(R)
FOUND = os.path.join(HERE, "found")
WORK = os.path.join(R, "target", "harness")
T = "armv7-unknown-linux-musleabi"
NATIVE_WORK = os.environ.get("NATIVE_WORK") or os.path.expanduser("~/.cache/rp2350-native-work")
# where the programs run (harness/runner.sh): native.sh on the host, or in-container.sh
# in an rp2350-native-tcc container; unset, native once native-setup.sh has built it
RUNNER = os.environ.get("RSC_RUNNER") or (
    "native" if all(os.access(os.path.join(NATIVE_WORK, f), os.X_OK)
                    for f in ("bin/armrun", "tcc-cross-board/armv7m-tcc")) else "docker")
# panic=abort: rsc doesn't unwind, so a panic runs no destructors; with
# unwind the oracle would print the drops of everything live at the panic
ORACLE_FLAGS = ["--edition", "2021", "--target", T, "-C", "overflow-checks=on", "-C", "debuginfo=0", "-A", "warnings",
                "-C", "panic=abort"]
LINK_FLAGS = ["-C", "linker=rust-lld", "-C", "linker-flavor=ld.lld", "-C", "link-self-contained=yes", "-C", "target-feature=+crt-static"]

sys.path.insert(0, HERE)
import gen  # noqa: E402
import reduce as reducer  # noqa: E402


def load_compare():
    spec = importlib.util.spec_from_file_location("compare", os.path.join(H, "compare.py"))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


compare = load_compare()


def toolchain():
    with open(os.path.join(REPO, "rust-toolchain.toml")) as f:
        m = re.search(r'^channel *= *"(.*)"', f.read(), re.M)
    return m.group(1)


class EnvError(Exception):
    """The container or the volume failed (full disk, permissions): not rsc's fault."""


ENV_ERR = re.compile(r"could not write|No space left|Permission denied|Read-only file system")
# qemu (or armrun) itself failing (a truncated executable from a full disk), not the program
QEMU_ERR = re.compile(r"^qemu-arm: |^armrun: fatal: |Error while loading|Exec format error|cannot execute", re.M)


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False
    except PermissionError:
        return True


def remove_stale():
    """rsc-fuzz-PID-* containers and WORK/fuzz-PID-* batch, fuzz-PID-*-t retime and fuzz-std-PID
    dirs whose fuzzer is gone (killed with -9, say)."""
    p = subprocess.run(["docker", "ps", "-a", "--format", "{{.Names}}"], stdout=subprocess.PIPE, text=True) \
        if RUNNER == "docker" else subprocess.CompletedProcess([], 0, "")
    for name in p.stdout.split():
        m = re.match(r"rsc-fuzz-(\d+)-\d+$", name)
        if m and not alive(int(m.group(1))):
            subprocess.run(["docker", "rm", "-f", name], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if os.path.isdir(WORK):
        for name in os.listdir(WORK):
            m = re.match(r"fuzz-(?:std-)?(\d+)(?:-\d+-(?:\d+|t))?$", name)
            if m and not alive(int(m.group(1))):
                shutil.rmtree(os.path.join(WORK, name), ignore_errors=True)


class Container:
    """An rp2350-native-tcc container; batches are docker execs, and it is replaced every
    RECYCLE batches so nothing can pile up in its writable layer.

    No core files: with panic=abort every panicking oracle dies of SIGABRT, and qemu-arm
    (as root) left a 155 MB core and an 8 MB guest core in the cwd for each. The container
    runs with --ulimit core=0, each exec with ulimit -c 0, in a /work/rsc-fuzz-* directory of
    its own that is removed after the batch."""

    RECYCLE = 25

    def __init__(self):
        self.batches = 0
        self.name = None
        self._start()

    def _start(self):
        self.name = "rsc-fuzz-%d-%d" % (os.getpid(), int(time.time() * 1000) % 10 ** 9)
        vol = os.environ.get("WORK_VOLUME", "rp2350-native-work")
        # as root: another job changing /work's owner mid-run made in-container.sh's mktemp fail
        p = subprocess.run(["docker", "run", "-d", "--rm", "--user", "0", "--ulimit", "core=0", "--name", self.name,
                            "-v", "%s:/native" % REPO, "-v", "%s:/work" % vol, "rp2350-native-tcc", "sleep", "infinity"],
                           stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        if p.returncode != 0:
            self.name = None
            raise EnvError("docker run failed: " + p.stderr.strip()[-300:])
        # batch dirs a killed fuzzer left in the volume (empty, but they pile up)
        p = subprocess.run(["docker", "exec", self.name, "ls", "/work"], stdout=subprocess.PIPE,
                           stderr=subprocess.DEVNULL, text=True)
        stale = ["/work/" + n for n in p.stdout.split()
                 if re.match(r"rsc-fuzz-(\d+)-\d+-\d+$", n) and not alive(int(n.split("-")[2]))]
        if stale:
            subprocess.run(["docker", "exec", self.name, "rm", "-rf", "--"] + stale,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def run(self, out_dir, rsrt):
        if self.name is None:  # (the last one failed)
            self._start()
            self.batches = 0
        if self.batches >= self.RECYCLE:
            self.close()
            self._start()
            self.batches = 0
        self.batches += 1
        cdir = "/native/" + os.path.relpath(out_dir, REPO)
        crt = "/native/" + os.path.relpath(rsrt, REPO)
        cwd = "/work/rsc-fuzz-%s-%d" % (self.name.split("-", 2)[2], self.batches)
        script = ('ulimit -c 0; mkdir -p "$1" && cd "$1" || exit 99; bash /native/rsc/harness/in-container.sh "$2" "$3"; '
                  's=$?; cd /; rm -rf "$1"; exit $s')
        p = subprocess.run(["docker", "exec", "-e", "TIMEOUT=%s" % os.environ.get("FUZZ_TIMEOUT", "10"), self.name,
                            "bash", "-c", script, "_", cwd, cdir, crt],
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        if p.returncode == 99:
            raise EnvError("could not make %s in the container" % cwd)
        if p.returncode != 0:
            # (Docker going away mid-batch: qemu-arm aborts, docker exec fails) a fresh
            # container on the retry; the fuzz loop gives up after a few
            self.close()
            raise EnvError("in-container.sh failed (%d): %s" % (p.returncode, p.stdout.strip()[-300:]))

    def size(self):
        p = subprocess.run(["docker", "ps", "-s", "--filter", "name=" + self.name, "--format", "{{.Size}}"],
                           stdout=subprocess.PIPE, text=True)
        return p.stdout.strip()

    def close(self):
        if self.name:
            subprocess.run(["docker", "rm", "-f", self.name], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            self.name = None


class Native:
    """Container's counterpart on the host (RSC_RUNNER=native): native.sh runs a batch, the
    programs under armrun (exit status 128+N for a signal, no core files), in parallel."""

    def __init__(self, jobs):
        self.jobs = jobs

    def run(self, out_dir, rsrt):
        env = dict(os.environ, TIMEOUT=os.environ.get("FUZZ_TIMEOUT", "10"), JOBS=str(self.jobs))
        p = subprocess.run(["bash", os.path.join(H, "native.sh"), out_dir, rsrt], env=env,
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        if p.returncode != 0:
            raise EnvError("native.sh failed (%d): %s" % (p.returncode, p.stdout.strip()[-300:]))

    def size(self):
        return "native"

    def close(self):
        pass


class Runner:
    """Builds and runs batches of programs: oracle and candidate."""

    def __init__(self, jobs, rsc_flags=()):
        self.tc = toolchain()
        self.jobs = jobs
        self.rsc = os.environ.get("RSC_HOST") or os.path.join(R, "target", "release", "rsc-host")
        self.rsc_flags = list(rsc_flags)
        self.rsrt = os.environ.get("RSRT", os.path.join(R, "runtime", "librsrt.a"))
        self.rsrt_checked = False
        self.container = None
        self.n = 0
        # std as the board has it (docs/rsc-m5-rmeta.md): std.rmeta for the
        # candidates' compiles (RSC_LIB), libstd.a copied into each batch
        # for in-container.sh's links; built with the candidates' flags
        self.std = os.path.join(WORK, "fuzz-std-%d" % os.getpid())
        os.makedirs(self.std, exist_ok=True)
        subprocess.run([self.rsc] + self.rsc_flags + ["-Z", "build-std", "-o", self.std],
                       stdout=subprocess.DEVNULL, check=True)
        os.environ["RSC_LIB"] = self.std

    def start(self):
        if self.container is None:
            self.container = Native(self.jobs) if RUNNER == "native" else Container()

    def close(self):
        if self.container:
            self.container.close()
            self.container = None
        shutil.rmtree(self.std, ignore_errors=True)

    def _build(self, d, name, src, link_oracle, cand):
        p = os.path.join(d, "src", name + ".rs")
        with open(p, "w") as f:
            f.write(src)
        write_inputs(d, name, src)
        res = {"name": name, "src": src}
        if link_oracle:
            cmd = ["rustc", "+" + self.tc] + ORACLE_FLAGS + LINK_FLAGS + ["-o", os.path.join(d, "oracle", name), p]
        else:
            # an object, not metadata: the MIR lints (arithmetic_overflow, unconditional_panic) run
            # only in codegen, and a program they reject isn't valid
            cmd = ["rustc", "+" + self.tc] + ORACLE_FLAGS + ["--emit=obj", "-o", os.path.join(d, "meta", name + ".o"), p]
        try:
            o = subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, timeout=60)
            res["oracle_ok"] = o.returncode == 0
            res["oracle_cerr"] = o.stderr
        except subprocess.TimeoutExpired:
            res["oracle_ok"] = False
            res["oracle_cerr"] = "error: rustc timeout (60 s)"
            try:
                os.remove(os.path.join(d, "oracle", name))
            except FileNotFoundError:
                pass
        if cand and res["oracle_ok"]:
            obj = os.path.join(d, "cand", name + ".o")
            try:
                t0 = time.monotonic()
                c = subprocess.run([self.rsc] + self.rsc_flags + ["-Z", "time-passes", "--emit=obj", "-o", obj, p],
                                   stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, timeout=60)
                res["cand_time"] = time.monotonic() - t0
                res["cand_status"] = c.returncode
                res["cand_cerr"] = c.stderr
                if c.returncode == 0:
                    res["cand_fns"] = fn_sizes(obj)
            except subprocess.TimeoutExpired:
                res["cand_status"] = 124
                res["cand_cerr"] = "rsc-host: timeout (60 s)"
            if res["cand_status"] != 0:
                try:
                    os.remove(os.path.join(d, "cand", name + ".o"))
                except FileNotFoundError:
                    pass
        return res

    def check_rsrt(self):
        """librsrt.a is a build output (runtime/build.sh gcc, in the container), not tracked: one
        older than runtime/'s sources fails every link (rs_close, ..) after a merge.
        As harness/runner.sh's rsc_rsrt: with the native runner, a missing or stale librsrt.a
        gives runtime/build-native/librsrt.a (build.sh native, on the host), rebuilt when stale."""
        if self.rsrt_checked or "RSRT" in os.environ:
            return
        rt = os.path.join(R, "runtime")

        def stale(a):
            if not os.path.exists(a):
                return ["(missing)"]
            t = os.path.getmtime(a)
            return [f for f in os.listdir(rt) if (f.endswith((".c", ".h")) or f == "build.sh")
                    and os.path.getmtime(os.path.join(rt, f)) > t]

        newer = stale(self.rsrt)
        if newer and RUNNER == "native":
            self.rsrt = os.path.join(rt, "build-native", "librsrt.a")
            if stale(self.rsrt):
                p = subprocess.run(["sh", os.path.join(rt, "build.sh"), "native", os.path.join(rt, "build-native")],
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
                if p.returncode != 0 or stale(self.rsrt):
                    raise EnvError("runtime/build.sh native failed (%d): %s" % (p.returncode, p.stdout.strip()[-300:]))
                print("(built %s: runtime/librsrt.a is stale)" % os.path.relpath(self.rsrt, R), file=sys.stderr)
        elif newer:
            raise EnvError("%s is missing or older than runtime/%s: rebuild it (rsc/runtime/build.sh gcc, in "
                           "the rp2350-native-tcc image)" % (self.rsrt, ", ".join(sorted(newer)[:3])))
        self.rsrt_checked = True

    def evaluate(self, sources, run=True, cand=True):
        """sources: [(name, text)] -> {name: result}. run=False: compile only (no container)."""
        self.n += 1
        d = os.path.join(WORK, "fuzz-%d-%d-%d" % (os.getpid(), int(time.time() * 1000) % 10 ** 9, self.n))
        for s in ("src", "oracle", "cand", "meta", "std", "in"):
            os.makedirs(os.path.join(d, s))
        shutil.copy(os.path.join(self.std, "libstd.a"), os.path.join(d, "std"))
        try:
            with cf.ThreadPoolExecutor(self.jobs) as ex:
                futs = [ex.submit(self._build, d, n, s, run, cand) for n, s in sources]
                results = {f.result()["name"]: f.result() for f in futs}
            if run and any(r["oracle_ok"] for r in results.values()):
                self.check_rsrt()
                self.start()
                self.container.run(d, self.rsrt)
                bad = 0
                for name, r in results.items():
                    r["oracle_run"] = oracle_result(os.path.join(d, "oracle", name)) if r["oracle_ok"] else None
                    base = os.path.join(d, "cand", name)
                    r["cand_run"] = compare.run_result(base)
                    r["cand_lerr"] = compare.read(base + ".lerr")
                    if r["cand_lerr"] and ENV_ERR.search(r["cand_lerr"]):
                        bad += 1
                    cerr = compare.read(base + ".stderr") or ""
                    if r["cand_run"] and (ENV_ERR.search(cerr) or QEMU_ERR.search(cerr)):
                        r["cand_lerr"] = cerr
                        bad += 1
                if bad:
                    raise EnvError("%d links failed in the container: %s" % (bad, next(
                        r["cand_lerr"] for r in results.values() if r.get("cand_lerr") and ENV_ERR.search(r["cand_lerr"])).strip()))
            return results
        finally:
            shutil.rmtree(d, ignore_errors=True)


def fn_sizes(obj):
    """{name: bytes} of the STT_FUNC symbols in an ELF32 little-endian object, or None."""
    try:
        with open(obj, "rb") as f:
            b = f.read()
        if b[:5] != b"\x7fELF\x01":
            return None
        shoff, = struct.unpack_from("<I", b, 0x20)
        shentsize, shnum = struct.unpack_from("<HH", b, 0x2e)
        secs = [struct.unpack_from("<IIIIIIIIII", b, shoff + i * shentsize) for i in range(shnum)]
        out = {}
        for sec in secs:
            if sec[1] != 2:  # SHT_SYMTAB
                continue
            strtab = secs[sec[6]][4]
            for o in range(sec[4], sec[4] + sec[5], 16):
                name, _, size, info, _, _ = struct.unpack_from("<IIIBBH", b, o)
                if info & 0xf == 2:  # STT_FUNC
                    out[b[strtab + name:b.index(b"\0", strtab + name)].decode("utf-8", "replace")] = size
        return out
    except (OSError, struct.error, ValueError, IndexError):
        return None


def fn_source_len(lines, sym):
    """Source bytes of the fn a symbol (rs.f4, rs.S3.f8) names, by gen.py's layout; 0 if not found."""
    short = sym.split(".")[-1]
    for i, l in enumerate(lines):
        m = re.match(r"^(\s*)fn %s[(<]" % re.escape(short), l)
        if m:
            end = m.group(1) + "}"
            for j in range(i + 1, len(lines)):
                if lines[j] == end:
                    return sum(len(x) + 1 for x in lines[i:j + 1])
    return 0


SLOW_S = 5.0
FN_MAX = 64 << 10  # (F: the biggest legitimate functions are well under)
BLOAT = True  # off under -Z regalloc=off: v0 keeps every local in a frame slot (19% of programs)
RATIO_MAX, RATIO_MIN = 6, 4 << 10  # code over 6x the fn's source, in a fn over 4 KiB
FN_RATIO = 2  # a fn over FN_MAX counts only at over 2x its source (seed 20500632: 36 KiB -> 64 KiB)
# (on 400 generated programs: 19% have a fn over 16 KiB, 1.5% one over 64 KiB, 2.5% one
# over 6x; no program as a whole is over 6x, the highest was 3.3x)


def retime(runner, src):
    """rsc-host on src alone, with -Z time-passes: (seconds, stderr's time: lines)."""
    d = os.path.join(WORK, "fuzz-%d-%d-t" % (os.getpid(), int(time.time() * 1000) % 10 ** 9))
    os.makedirs(d)
    try:
        p = os.path.join(d, "x.rs")
        with open(p, "w") as f:
            f.write(src)
        t0 = time.monotonic()
        try:
            c = subprocess.run([runner.rsc] + runner.rsc_flags + ["-Z", "time-passes", "--emit=obj", "-o", os.path.join(d, "x.o"), p],
                               stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, timeout=120)
            err = c.stderr
        except subprocess.TimeoutExpired:
            err = "rsc-host: timeout (120 s)"
        return time.monotonic() - t0, passes(err)
    finally:
        shutil.rmtree(d, ignore_errors=True)


def passes(cerr):
    return "\n".join(l for l in (cerr or "").splitlines() if l.startswith("time:") or "timeout" in l)


def slowest_pass(cerr):
    ps = re.findall(r"([a-z][a-z ]*?) (\d+) ms", passes(cerr))
    return max(ps, key=lambda p: int(p[1]))[0].split()[-1] if ps else "?"


def fn_shape(name):
    """rs.S0.f7 -> rs.S.fN: the reducer keeps the blow-up in a function of the same kind."""
    return re.sub(r"\d+", "N", re.sub(r"\b([SEDHMK])\d+\b", r"\1", name))


def slow(r):
    """(rsc-bloat | rsc-slow, signature, detail) for a compile too big or too slow, else None."""
    if r.get("cand_status") != 0:
        return None
    fns, tm = r.get("cand_fns") or {}, r.get("cand_time", 0)
    order = sorted(fns.items(), key=lambda kv: -kv[1])
    what = "%.1f s, largest fn %s %d KiB, %d KiB of source" % (
        tm, order[0][0] if order else "?", (order[0][1] if order else 0) >> 10, len(r["src"]) >> 10)
    tail = "\n" + passes(r.get("cand_cerr"))
    if not BLOAT:
        order = []
    lines = None
    if order and order[0][1] > FN_MAX:
        # a fn this big from as much source (under FN_RATIO x) is the program's size, not bloat
        lines = r["src"].split("\n")
        sl = fn_source_len(lines, order[0][0]) if order[0][0].startswith("rs.") else 0
        if not sl or order[0][1] > FN_RATIO * sl:
            return "rsc-bloat", "fn %s over %d KiB" % (fn_shape(order[0][0]), FN_MAX >> 10), what + tail
    for name, size in order:
        if size <= RATIO_MIN:
            break
        if ".inst" in name or not name.startswith("rs."):
            continue
        lines = lines or r["src"].split("\n")
        sl = fn_source_len(lines, name)
        if sl and size > RATIO_MAX * sl:
            return "rsc-bloat", "fn %s over %dx its source" % (fn_shape(name), RATIO_MAX), \
                "%s: %d bytes of code, %d of source (%.1fx); %s%s" % (name, size, sl, size / sl, what, tail)
    if tm > SLOW_S:
        return "rsc-slow", "time %s" % slowest_pass(r.get("cand_cerr")), what + tail
    return None


def oracle_result(base):
    """compare.run_result, with panic=abort's SIGABRT after a panic message counted as 101."""
    st = compare.read(base + ".status")
    if st is None:
        return None
    err = (compare.read(base + ".stderr", "rb") or b"").decode("utf-8", "replace")
    if int(st.strip()) == 134 and compare.PANIC_RE.search(err):
        out = (compare.read(base + ".stdout", "rb") or b"").decode("utf-8", "replace")
        return out, compare.outcome(101, err)
    return compare.run_result(base)


def shape(line):
    """A stdout line's shape: its first words, numbers as N."""
    line = re.sub(r"-?\d+(?:\.\d+)?(?:e-?\d+)?|inf|NaN", "N", line or "")
    return " ".join(line.split()[:3])


def norm_type(m):
    """A type in a message, its scalars and the program's own names generalized: `Pair<T>`."""
    t = m.group(0)
    t = re.sub(r"\b(?:[iu](?:8|16|32|64|size)|f32|f64|bool|char)\b", "T", t)
    t = re.sub(r"\b([SEDHMK])\d+\b", r"\1", t)
    t = re.sub(r"\d+", "N", t)
    return t


def norm_msg(s):
    """A message without the program's specifics: types generalized, numbers, paths."""
    s = re.sub(r"`[^`]*`", norm_type, s)
    s = re.sub(r"\b0x[0-9a-f]+\b", "N", s)
    s = re.sub(r"\d+", "N", s)
    return s.strip()


def first_error(cerr):
    for l in (cerr or "").splitlines():
        if "error" in l:
            return l
    lines = [l for l in (cerr or "").splitlines() if l.strip()]
    return lines[-1] if lines else ""


def classify(r):
    """(class, signature, detail) of one result, or (None, ...) when the outcomes agree.

    A mismatch wins over rsc-bloat and rsc-slow (they go in its detail)."""
    c = classify_outcome(r)
    s = slow(r)
    if s and c[0] in (None, "skip"):
        return s
    if s:
        return c[0], c[1], "%s (and %s %s: %s)" % (c[2], s[0], s[1], s[2])
    return c


def classify_outcome(r):
    if not r["oracle_ok"]:
        return "gen-invalid", norm_msg(first_error(r["oracle_cerr"]))[:120], first_error(r["oracle_cerr"])
    if "cand_status" not in r:
        return None, "", ""
    cerr = r.get("cand_cerr") or ""
    if r["cand_status"] != 0:
        m = re.search(r"panicked at ([^\n]*?:\d+:\d+):\n([^\n]*)", cerr)
        if m:
            loc = re.sub(r":\d+$", "", m.group(1))
            return "rsc-crash", "%s %s" % (loc, norm_msg(m.group(2))[:80]), m.group(0)
        if r["cand_status"] == 124:
            return "rsc-slow", "timeout", cerr.strip()
        if r["cand_status"] > 128 or "error" not in cerr:
            return "rsc-crash", "status %d" % r["cand_status"], cerr.strip()[-300:]
        e = first_error(cerr)
        e2 = re.sub(r"^.*?: (error)", r"\1", e)
        cls = "rsc-unsupported" if ("not supported" in e or "not implemented" in e) else "rsc-reject"
        sig = norm_msg(e2)[:120]
        if any(re.search(p, sig) for p in LIMITS):
            return "limit", sig, e
        for name, (kc, kre) in KNOWN.items():
            if SKIP_KNOWN and kc == cls and re.search(kre, sig):
                return "known", name, e
        return cls, sig, e
    if "oracle_run" not in r:
        return None, "", ""
    o = r["oracle_run"]
    if o is None:
        return "skip", "oracle did not run", ""
    if "status=124" in o[1]:
        return "skip", "oracle timeout", ""
    c = r["cand_run"]
    if c is None:
        lerr = (r.get("cand_lerr") or "").strip()
        return "link-fail", norm_msg(lerr.splitlines()[-1] if lerr else "no candidate run")[:120], lerr[-300:]
    ok, oc = compare.outcome_key(o[1]), compare.outcome_key(c[1])
    if ok != oc:
        if oc.startswith("class=other") and not ok.startswith("class=other"):
            return "cand-crash", "%s vs %s" % (ok.split()[0], c[1]), "want %s, got %s" % (o[1], c[1])
        # the signature: the classes, and whether a panic moved within its line
        m1, m2 = re.search(r"panic=(\d+):", ok), re.search(r"panic=(\d+):", oc)
        where = " same-line" if m1 and m2 and m1.group(1) == m2.group(1) else ""
        return "wrong-outcome", "%s vs %s%s" % (ok.split()[0], oc.split()[0], where), "want %s, got %s" % (o[1], c[1])
    if ok.startswith("class=other") and o[1] != c[1]:
        # both exited non-zero, not by a panic: process::exit(n) or main's Err (--io); the code matters
        return "wrong-outcome", "exit status", "want %s, got %s" % (o[1], c[1])
    why = compare.stdout_equal(o[0], c[0])
    if why:
        m = re.match(r"line \d+: (?:want )?(.*?),? (?:vs|got) (.*)$", why)
        sig = "%s / %s" % (shape(eval_str(m.group(1))), shape(eval_str(m.group(2)))) if m else ""
        return "wrong-output", sig, why
    return None, "", ""


def eval_str(r):
    """A repr()'d string from compare.stdout_equal's message (None for a missing line)."""
    try:
        import ast
        return ast.literal_eval(r)
    except (ValueError, SyntaxError):
        return r


# reported, unfixed bugs that would hide others (gen.py also stops making their
# triggers unless --known-triggers): name -> (class, signature regex); --no-known keeps them
KNOWN = {
    # (name: (class, signature regex)): reported, unfixed bugs common enough to hide others
}
SKIP_KNOWN = True
# rsc's documented limits, not bugs: counted, never reported
LIMITS = [r"nesting too deep: rsc allows N levels"]
SEEDS_KEPT = 20


def write_inputs(d, name, src):
    """--io: the program's input as in-container.sh's run() takes it (run.sh's way):
    in/NAME.args from `//@ run-args:` and in/NAME.stdin from `//@ stdin: <JSON string>`."""
    for line in src.split("\n", 8)[:8]:
        if line.startswith("//@ run-args:"):
            a = line[len("//@ run-args:"):].strip()
            if a:
                with open(os.path.join(d, "in", name + ".args"), "w") as f:
                    f.write(a + "\n")
        elif line.startswith("//@ stdin:"):
            with open(os.path.join(d, "in", name + ".stdin"), "w", encoding="utf-8", newline="") as f:
                f.write(json.loads(line[len("//@ stdin:"):]))


NEEDS_RUN = ("link-fail", "cand-crash", "wrong-outcome", "wrong-output")


def interesting_fn(runner, cls, sig):
    """A batch predicate for reduce.py: same class (and signature where it is a message)."""
    run = cls in NEEDS_RUN

    def pred(srcs):
        res = runner.evaluate([("r%d" % i, s) for i, s in enumerate(srcs)], run=run)
        out = []
        for i in range(len(srcs)):
            c, s, _ = classify(res["r%d" % i])
            if c != cls:
                out.append(False)
            elif cls in ("rsc-reject", "rsc-crash", "rsc-unsupported", "link-fail", "cand-crash", "wrong-outcome",
                         "rsc-bloat", "rsc-slow"):
                out.append(s == sig)
            else:
                out.append(True)
        return out
    return pred


def slug(cls, sig):
    h = hashlib.sha1(sig.encode()).hexdigest()[:8]
    return "%s-%s" % (cls, h)


def find_dir(cls, sig):
    """The finding's directory: the one whose sigs.txt lists it (a hand-named one), else CLASS-HASH."""
    key = "%s|%s" % (cls, sig)
    if os.path.isdir(FOUND):
        for name in sorted(os.listdir(FOUND)):
            p = os.path.join(FOUND, name, "sigs.txt")
            if os.path.exists(p) and key in open(p).read().splitlines():
                return os.path.join(FOUND, name)
    return os.path.join(FOUND, slug(cls, sig))


def save(cls, sig, detail, seed, opts, src, minimal, runner):
    d = find_dir(cls, sig)
    if not os.path.isdir(d):
        os.makedirs(d)
        with open(os.path.join(d, "sigs.txt"), "w") as f:
            f.write("%s|%s\n" % (cls, sig))
    sp = os.path.join(d, "seeds.txt")
    n = sum(1 for _ in open(sp)) if os.path.exists(sp) else 0
    if n < SEEDS_KEPT:  # (a few seeds are enough to regenerate it; found/ stays small)
        with open(sp, "a") as f:
            f.write("%s %s\n" % (seed, opts))
    if minimal is None and (os.path.exists(os.path.join(d, "min.rs")) or os.path.exists(os.path.join(d, "repro.rs"))):
        return d
    if minimal is None:
        # (with a reduction the seed regenerates it: only min.rs is kept)
        with open(os.path.join(d, "orig.rs"), "w") as f:
            f.write(src)
    if minimal is not None:
        # the reproducer's own results, for the report
        r = runner.evaluate([("m", minimal)], run=cls in NEEDS_RUN)["m"]
        with open(os.path.join(d, "min.rs"), "w") as f:
            text = sum((r.get("cand_fns") or {}).values())
            bound = max(4096, 6 * len(minimal))
            if cls == "rsc-bloat" and text > bound:
                # compare.py's run-pass bound: the reproducer fails by size until the bloat is fixed
                f.write("//@ max-text: %d\n" % bound)
            f.write(minimal)
        c2, s2, det2 = classify(r)
        detail = det2 or detail
        extra = []
        if r.get("oracle_run"):
            extra.append("--- oracle (%s)\n%s" % (r["oracle_run"][1], r["oracle_run"][0][-2000:]))
        if r.get("cand_run"):
            extra.append("--- rsc (%s)\n%s" % (r["cand_run"][1], r["cand_run"][0][-2000:]))
        if r.get("cand_cerr") and r.get("cand_status"):
            extra.append("--- rsc stderr\n" + r["cand_cerr"][-2000:])
    else:
        extra = []
    with open(os.path.join(d, "info.txt"), "w") as f:
        f.write("class: %s\nsignature: %s\nseed: %s %s\ndetail: %s\n%s\n" % (cls, sig, seed, opts, detail, "\n".join(extra)))
    return d


def known(cls, sig):
    """Already reduced (or, for gen-invalid, saved): only its seed is recorded."""
    d = find_dir(cls, sig)
    return any(os.path.exists(os.path.join(d, f)) for f in ("min.rs", "repro.rs")) or \
        (cls in ("gen-invalid", "rsc-slow") and os.path.exists(os.path.join(d, "orig.rs")))


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--n", type=int, default=None, help="programs to run (default: until --minutes)")
    ap.add_argument("--minutes", type=float, default=None)
    ap.add_argument("--seed", type=int, default=None, help="first seed (default: from the clock)")
    ap.add_argument("--batch", type=int, default=48)
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    ap.add_argument("--size", type=float, default=1.0)
    ap.add_argument("--hazard", type=float, default=None)
    ap.add_argument("--m5", action="store_true")
    ap.add_argument("--drop", type=int, default=None, help="1: non-Copy types, moves and Drop in every program, 0: none (default: half)")
    ap.add_argument("--qpath", action="store_true", help="with --m5: qualified paths (unsupported in rsc so far)")
    ap.add_argument("--clone", action="store_true", help="Clone on the Drop types: derives, impls, .clone(), dup<T: Clone> (with --drop)")
    ap.add_argument("--eq", action="store_true", help="PartialEq/Eq by hand (overriding ne), Eq, PartialEq<T>, generic and UFCS ==")
    ap.add_argument("--ord", action="store_true", help="PartialOrd/Ord: derives, by hand (overriding lt), PartialOrd<T>, cmp, max/min/clamp")
    ap.add_argument("--heap", action="store_true", help="String, Vec<T>, Box<T> as Drop types (with --drop)")
    ap.add_argument("--conv", action="store_true", help="Default, From/Into, ? through a From error conversion")
    ap.add_argument("--m6", action="store_true", help="closures: captures, Fn/FnMut/FnOnce through generics, drop order")
    ap.add_argument("--m7", action="store_true", help="iterators, sorts, HashMap (implies --m6)")
    ap.add_argument("--num", action="store_true", help="the primitive types' methods: wrapping, checked, pow, euclid, floats, chars")
    ap.add_argument("--enums", action="store_true", help="more enums, Options and Results (values and returns); enums of up to two words")
    ap.add_argument("--dyn", action="store_true", help="dyn Trait (3.4): Box<dyn>, &dyn, &mut dyn, dyn Fn*, Drop through Box<dyn> (implies --m7)")
    ap.add_argument("--io", action="store_true", help="stdin (in/NAME.stdin), env::args (in/NAME.args), fs in the fresh cwd, io::Error, process::exit")
    ap.add_argument("--node-max", type=int, default=None,
                    help="nodes in one expression (gen.py NODE_MAX, 400); 0: no bound, huge functions")
    ap.add_argument("--compile-only", action="store_true",
                    help="no container: rustc and rsc-host only (rejects, rsc crashes, gen-invalid)")
    ap.add_argument("--no-known", action="store_true", help="report the known bugs (KNOWN) too")
    ap.add_argument("--known-triggers", action="store_true", help="generate what triggers the known bugs")
    ap.add_argument("--no-reduce", action="store_true")
    ap.add_argument("--max-reduce", type=int, default=20, help="reductions per session")
    ap.add_argument("--reduce", metavar="FILE")
    ap.add_argument("--check", nargs="+", metavar="FILE")
    ap.add_argument("--rsc-flags", default=os.environ.get("RSC_FLAGS", ""))
    a = ap.parse_args(argv[1:])

    global SKIP_KNOWN, BLOAT
    SKIP_KNOWN = not a.no_known
    BLOAT = "regalloc=off" not in a.rsc_flags
    import signal
    if not a.compile_only:
        remove_stale()
    runner = Runner(a.jobs, a.rsc_flags.split())

    def stop(signum, _frame):
        # the container goes first, with what runs in it: removing a batch dir under a running
        # in-container.sh left that process unkillable (Docker: "did not receive an exit event")
        runner.close()
        sys.exit(128 + signum)
    for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(sig, stop)
    try:
        if a.check:
            res = runner.evaluate([("c%d" % i, open(p).read()) for i, p in enumerate(a.check)], run=not a.compile_only)
            for i, p in enumerate(a.check):
                c, s, det = classify(res["c%d" % i])
                print("%-14s %s %s %s" % (c or "agree", p, s, det.splitlines()[0] if det else ""))
            return 0
        if a.reduce:
            src = open(a.reduce).read()
            r = runner.evaluate([("x", src)])["x"]
            c, s, det = classify(r)
            print("class %s: %s %s" % (c, s, det))
            if c in (None, "gen-invalid", "skip"):
                return 1
            m = reducer.reduce(src, interesting_fn(runner, c, s), log=lambda x: print("  " + x, flush=True))
            out = a.reduce[:-3] + ".min.rs"
            with open(out, "w") as f:
                f.write(m)
            print("wrote %s (%d lines)" % (out, m.count("\n")))
            return 0
        return fuzz(a, runner)
    except EnvError as e:
        print("environment: %s: stopping" % e, flush=True)
        return 3
    finally:
        runner.close()


def fuzz(a, runner):
    rev = subprocess.run(["git", "-C", HERE, "log", "-1", "--format=%h", "--", "gen.py"], stdout=subprocess.PIPE, text=True).stdout.strip()
    seed = a.seed if a.seed is not None else int(time.time()) % 10 ** 7 * 1000
    t0 = time.time()
    done = 0
    counts = {}
    reduced = 0
    stop = lambda: (a.n is not None and done >= a.n) or (a.minutes is not None and time.time() - t0 > a.minutes * 60)
    if a.n is None and a.minutes is None:
        a.n = a.batch
    os.makedirs(FOUND, exist_ok=True)
    while not stop():
        b = a.batch if a.n is None else min(a.batch, a.n - done)
        seeds = list(range(seed, seed + b))
        seed += b
        opts = "--size %s%s%s%s%s%s%s%s%s%s%s%s%s%s%s%s%s (gen.py of %s)" % (
            a.size, "" if a.hazard is None else " --hazard %s" % a.hazard, " --m5" if a.m5 else "",
            "" if a.drop is None else " --drop %d" % a.drop, " --qpath" if a.qpath else "",
            " --clone" if a.clone else "", " --eq" if a.eq else "", " --ord" if a.ord else "", " --heap" if a.heap else "", " --conv" if a.conv else "",
            " --m6" if a.m6 else "", " --m7" if a.m7 else "", " --num" if a.num else "", " --enums" if a.enums else "", " --io" if a.io else "", " --dyn" if a.dyn else "",
            " --known-triggers" if a.known_triggers else "", rev)
        if a.node_max is not None:
            opts = opts.replace(" (gen.py", " --node-max %d (gen.py" % a.node_max)
        srcs = {s: gen.Gen(s, a.size, a.hazard, a.m5, None if a.drop is None else bool(a.drop), a.qpath,
                           a.known_triggers, clone=a.clone, eq=a.eq, ord=a.ord, heap=a.heap, conv=a.conv,
                           node_max=a.node_max, m6=a.m6, m7=a.m7, num=a.num, enums=a.enums, io=a.io, dyn_=a.dyn).generate() for s in seeds}
        tb = time.time()
        for attempt in range(4):
            try:
                if shutil.disk_usage(WORK).free < 2 << 30:
                    raise EnvError("under 2 GiB free on the host for %s" % WORK)
                res = runner.evaluate([("s%d" % s, srcs[s]) for s in seeds], run=not a.compile_only)
                break
            except EnvError as e:
                print("environment: %s; retrying in 60 s" % e, flush=True)
                if attempt == 3:
                    print("environment: giving up", flush=True)
                    return 3
                time.sleep(60)
        for s in seeds:
            c, sig, det = classify(res["s%d" % s])
            counts[c or "agree"] = counts.get(c or "agree", 0) + 1
            if c == "rsc-slow":
                # alone (the batch's compiles run in parallel), with the pass times for the report
                tm, ps = retime(runner, srcs[s])
                if sig.startswith("time") and tm <= SLOW_S:
                    counts["rsc-slow"] -= 1
                    counts["agree"] = counts.get("agree", 0) + 1
                    continue
                det = "%s; alone %.1f s\n%s" % (det, tm, ps)
            if c is None or c in ("skip", "known", "limit"):
                continue
            print("seed %d: %s %s | %s" % (s, c, sig, (det.splitlines() or [""])[0][:160]), flush=True)
            if known(c, sig):
                save(c, sig, det, s, opts, srcs[s], None, runner)
                print("  known: %s" % slug(c, sig))
                continue
            minimal = None
            if c != "gen-invalid" and (c, sig) != ("rsc-slow", "timeout") and not a.no_reduce and reduced < a.max_reduce:
                reduced += 1
                tr = time.time()
                minimal = reducer.reduce(srcs[s], interesting_fn(runner, c, sig), log=lambda x: print("  " + x, flush=True))
                print("  reduced to %d lines in %.0f s" % (minimal.count("\n"), time.time() - tr), flush=True)
            d = save(c, sig, det, s, opts, srcs[s], minimal, runner)
            print("  saved %s" % os.path.relpath(d, REPO), flush=True)
        done += b
        el = time.time() - t0
        print("[%d programs, %.0f s, %.1f/min; batch %.1f s; container %s] %s" % (
            done, el, done / el * 60, time.time() - tb, runner.container.size() if runner.container else "-",
            " ".join("%s=%d" % kv for kv in sorted(counts.items()))), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
