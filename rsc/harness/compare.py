#!/usr/bin/env python3
"""compare.py: the differential harness's verdicts (plan section 8).

    compare.py run-pass OUT TESTS [--bless] [--milestone M1] [--only NAME...]
    compare.py borrowck OUT TESTS [--only NAME...]

OUT is the harness's work directory (run.sh: rsc/target/harness), TESTS the
corpus directory. What is compared is the operating outcome, not bytes:

- stdout, with numbers that look like floats compared as values (Rust
  prints the shortest digits that round-trip; a value printed with other
  digits that parses to the same f64, or the same f32, is equal)
- the status class: 0, 101 (a panic), or other
- for a panic, where: LINE:COL from "panicked at FILE:LINE:COL:" on stderr
  (the file name and the message's wording are not compared)

run-pass: each TESTS/NAME.rs has NAME.stdout and NAME.outcome, the oracle's
results (written by --bless). The oracle's fresh run must still agree with
them (a toolchain change shows up here), and the candidate's run (rsc-host,
linked by the cross tcc) is compared with them. A test with `//@ max-text:
BYTES` fails if the text of rsc's object (its executable sections) is
larger; `//@ max-text-v0: BYTES` is the bound under -Z regalloc=off (in
RSC_FLAGS, as run.sh passes it), the default's otherwise.

borrowck: each TESTS/NAME.rs says `//@ expect: accept` or
`//@ expect: E0502` (codes separated by commas). The oracle (rustc
--emit=metadata) must agree; the candidate (rsc-host --emit=metadata) is
compared with it. A false reject (the oracle accepts, the candidate
rejects) is the error that blocks (plan 8); a missed error is counted.
A test with `//@ known: OWNER: REASON` is a known bug: a difference is
printed as KNOWN and counted, without failing; if it passes, it prints
FIXED and fails, so that the line is removed.

Exit status: 0 if nothing failed (skips are not failures), 1 otherwise.
"""
import os
import re
import struct
import sys

PANIC_RE = re.compile(r"panicked at (.*?):(\d+):(\d+)")
NUM_RE = re.compile(r"-?(?:\d+(?:\.\d*)?(?:[eE][-+]?\d+)?|inf|NaN)")
# rustc starts the line with it; rsc prints "FILE:LINE:COL: error[CODE]"
CODE_RE = re.compile(r"(?:^|: )error\[(E\d{4})\]", re.M)
MILESTONE_RE = re.compile(r"^//@ milestone: (M\d+)", re.M)
EXPECT_RE = re.compile(r"^//@ expect: (.*)$", re.M)
# `//@ known: OWNER: REASON`: a borrowck test rsc is known to get wrong (a
# bug with an owner); its difference is reported, not failed.
KNOWN_RE = re.compile(r"^//@ known: (.*)$", re.M)
MAX_TEXT_RE = re.compile(r"^//@ max-text: (\d+)", re.M)
MAX_TEXT_V0_RE = re.compile(r"^//@ max-text-v0: (\d+)", re.M)


def read(path, mode="r"):
    try:
        with open(path, mode) as f:
            return f.read()
    except FileNotFoundError:
        return None


def outcome(status, stderr):
    """The outcome line: class=0 | class=101 panic=L:C | class=other status=N."""
    if status == 0:
        return "class=0"
    if status == 101:
        m = None
        for m in PANIC_RE.finditer(stderr or ""):
            pass
        return "class=101 panic=%s:%s" % (m.group(2), m.group(3)) if m else "class=101 panic=?"
    return "class=other status=%d" % status


def outcome_key(line):
    """What is compared: the class and the panic location, not the status."""
    return " ".join(w for w in line.split() if not w.startswith("status="))


def f32(x):
    try:
        return struct.unpack("f", struct.pack("f", x))[0]
    except OverflowError:
        return x


def num_equal(a, b):
    if a == b:
        return True
    floaty = any(c in a + b for c in ".eEin")
    if not floaty:
        return False  # integers: exact (so {:03} padding is checked)
    if a in ("NaN", "-NaN") or b in ("NaN", "-NaN"):
        return a.lstrip("-") == b.lstrip("-")
    try:
        x, y = float(a), float(b)
    except ValueError:
        return False
    return x == y or f32(x) == f32(y)


def split(line):
    """Text pieces and number tokens, alternating."""
    parts, nums, at = [], [], 0
    for m in NUM_RE.finditer(line):
        parts.append(line[at:m.start()])
        nums.append(m.group(0))
        at = m.end()
    parts.append(line[at:])
    return parts, nums


def stdout_equal(want, got):
    """None if equal, else a short description of the first difference."""
    if want == got:
        return None
    wl, gl = want.split("\n"), got.split("\n")
    for i in range(max(len(wl), len(gl))):
        w = wl[i] if i < len(wl) else None
        g = gl[i] if i < len(gl) else None
        if w == g:
            continue
        if w is None or g is None:
            return "line %d: %r vs %r" % (i + 1, w, g)
        wp, wn = split(w)
        gp, gn = split(g)
        if wp != gp or len(wn) != len(gn) or not all(num_equal(a, b) for a, b in zip(wn, gn)):
            return "line %d: want %r, got %r" % (i + 1, w, g)
    return None


def run_result(base):
    """(stdout, outcome line) of a run, or None if it didn't run."""
    st = read(base + ".status")
    if st is None:
        return None
    out = read(base + ".stdout", "rb") or b""
    err = (read(base + ".stderr", "rb") or b"").decode("utf-8", "replace")
    return out.decode("utf-8", "replace"), outcome(int(st.strip()), err)


def check(want, got):
    """None if the outcomes agree, else why not."""
    ws, wo = want
    gs, go = got
    if outcome_key(wo) != outcome_key(go):
        return "outcome: want %s, got %s" % (wo, go)
    return stdout_equal(ws, gs)


def text_size(path):
    """The bytes of an ELF32 object's executable sections, or None."""
    data = read(path, "rb")
    if data is None or data[:4] != b"\x7fELF" or data[4] != 1:
        return None
    shoff, = struct.unpack_from("<I", data, 0x20)
    shentsize, shnum = struct.unpack_from("<HH", data, 0x2e)
    total = 0
    for i in range(shnum):
        _, _, flags, _, _, size = struct.unpack_from("<IIIIII", data, shoff + i * shentsize)
        if flags & 0x4:  # SHF_EXECINSTR
            total += size
    return total


def max_text(src):
    """The test's text bound for this run's lowering, or None."""
    v0 = "regalloc=off" in os.environ.get("RSC_FLAGS", "")
    m = (MAX_TEXT_V0_RE if v0 else MAX_TEXT_RE).search(src)
    return int(m.group(1)) if m else None


def tests(tdir, only):
    names = sorted(f[:-3] for f in os.listdir(tdir) if f.endswith(".rs"))
    return [n for n in names if not only or n in only]


def run_pass(out, tdir, bless, milestone, only):
    fails = 0
    counts = {}
    for n in tests(tdir, only):
        src = read(os.path.join(tdir, n + ".rs"))
        m = MILESTONE_RE.search(src)
        ms = m.group(1) if m else "M?"
        if milestone and ms != milestone:
            continue
        c = counts.setdefault(ms, {"tests": 0, "agree": 0, "pass": 0, "fail": 0, "skip": 0})
        c["tests"] += 1
        oracle = run_result(os.path.join(out, "oracle", n))
        exp_out = read(os.path.join(tdir, n + ".stdout"))
        exp_oc = read(os.path.join(tdir, n + ".outcome"))
        if oracle is None:
            why = (read(os.path.join(out, "oracle", n + ".cerr")) or "no run").strip().splitlines()
            print("FAIL %s: the oracle did not build or run: %s" % (n, why[0] if why else ""))
            fails += 1
            c["fail"] += 1
            continue
        if bless:
            with open(os.path.join(tdir, n + ".stdout"), "w") as f:
                f.write(oracle[0])
            with open(os.path.join(tdir, n + ".outcome"), "w") as f:
                f.write(oracle[1] + "\n")
            exp_out, exp_oc = oracle[0], oracle[1] + "\n"
        if exp_out is None or exp_oc is None:
            print("FAIL %s: no expected output (run with --bless)" % n)
            fails += 1
            c["fail"] += 1
            continue
        want = (exp_out, exp_oc.strip())
        why = check(want, oracle)
        if why:
            print("FAIL %s: the oracle no longer agrees with the expected output: %s" % (n, why))
            fails += 1
            c["fail"] += 1
            continue
        c["agree"] += 1
        cand = os.path.join(out, "cand", n)
        cerr = read(cand + ".cerr")
        got = run_result(cand)
        if got is None:
            if cerr is not None and "not implemented" in cerr:
                c["skip"] += 1
                continue
            reason = "rsc failed: " + cerr.strip().splitlines()[-1] if cerr and cerr.strip() else "no candidate run"
            lerr = read(cand + ".lerr")
            if lerr and lerr.strip():
                reason = "link failed: " + lerr.strip().splitlines()[-1]
            print("FAIL %s [%s]: %s" % (n, ms, reason))
            fails += 1
            c["fail"] += 1
            continue
        why = check(want, got)
        bound = max_text(src)
        if not why and bound is not None:
            size = text_size(cand + ".o")
            if size is None:
                why = "max-text: no object to measure"
            elif size > bound:
                why = "text %d bytes, over the bound of %d" % (size, bound)
        if why:
            print("FAIL %s [%s]: %s" % (n, ms, why))
            fails += 1
            c["fail"] += 1
        else:
            print("PASS %s [%s]" % (n, ms))
            c["pass"] += 1
    for ms in sorted(counts):
        c = counts[ms]
        print("%s: %d tests, the oracle agrees on %d; candidate %d passed, %d failed, %d skipped (rsc can't compile yet)"
              % (ms, c["tests"], c["agree"], c["pass"], c["fail"], c["skip"]))
    return fails


def codes_of(stderr):
    return sorted(set(CODE_RE.findall(stderr or "")))


def verdict(status, stderr):
    """'accept', or the sorted error codes ('reject' if none)."""
    if status == 0:
        return "accept"
    return ",".join(codes_of(stderr)) or "reject"


def borrowck(out, tdir, only):
    fails = false_rejects = missed = skipped = passed = agreed = known = 0
    for n in tests(tdir, only):
        src = read(os.path.join(tdir, n + ".rs"))
        m = EXPECT_RE.search(src)
        if not m:
            print("FAIL %s: no //@ expect: line" % n)
            fails += 1
            continue
        want = ",".join(sorted(x.strip() for x in m.group(1).split(",")))
        base = os.path.join(out, "borrowck", n)
        st = read(base + ".oracle.status")
        if st is None:
            print("FAIL %s: no oracle run" % n)
            fails += 1
            continue
        ov = verdict(int(st), read(base + ".oracle.stderr"))
        if ov != want:
            print("FAIL %s: the oracle says %s, the test expects %s" % (n, ov, want))
            fails += 1
            continue
        agreed += 1
        cst = read(base + ".cand.status")
        cerr = read(base + ".cand.stderr") or ""
        if cst is None or "not implemented" in cerr or "not supported in rsc" in cerr:
            skipped += 1
            continue
        cv = verdict(int(cst), cerr)
        k = KNOWN_RE.search(src)
        if k:
            if cv == want:
                print("FIXED %s (%s): remove its //@ known: line (%s)" % (n, want, k.group(1)))
                passed += 1
                fails += 1
            else:
                what = "FALSE REJECT: rsc says %s" % cv if want == "accept" else "rsc says %s, rustc says %s" % (cv, want)
                print("KNOWN %s: %s [%s]" % (n, what, k.group(1)))
                known += 1
            continue
        if cv == want:
            print("PASS %s (%s)" % (n, want))
            passed += 1
        elif want == "accept":
            print("FAIL %s: FALSE REJECT: rsc says %s" % (n, cv))
            false_rejects += 1
            fails += 1
        elif cv == "accept":
            print("MISS %s: rsc accepts, rustc says %s" % (n, want))
            missed += 1
        else:
            print("FAIL %s: rsc says %s, rustc says %s" % (n, cv, want))
            fails += 1
    print("borrowck: the oracle agrees on %d; candidate %d passed, %d failed (%d false rejects), "
          "%d missed errors, %d known, %d skipped (rsc can't check yet)"
          % (agreed, passed, fails, false_rejects, missed, known, skipped))
    return fails


def main(argv):
    if len(argv) < 4 or argv[1] not in ("run-pass", "borrowck"):
        sys.exit(__doc__)
    mode, out, tdir = argv[1], argv[2], argv[3]
    rest = argv[4:]
    bless = "--bless" in rest
    milestone = None
    only = []
    i = 0
    while i < len(rest):
        if rest[i] == "--milestone":
            milestone = rest[i + 1]
            i += 1
        elif rest[i] == "--only":
            only = rest[i + 1:]
            break
        i += 1
    if mode == "run-pass":
        fails = run_pass(out, tdir, bless, milestone, only)
    else:
        fails = borrowck(out, tdir, only)
    sys.exit(1 if fails else 0)


if __name__ == "__main__":
    main(sys.argv)
