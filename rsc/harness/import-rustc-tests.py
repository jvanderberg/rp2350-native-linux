#!/usr/bin/env python3
"""import-rustc-tests.py: grow the borrowck corpus from rustc's own tests.

    import-rustc-tests.py [SRC] [--dry-run]

SRC is a checkout made by fetch-rustc-tests.sh (default
~/.cache/rsc-infra/rustc-tests/COMMIT); the tests/ui directories of DIRS
it has are read (fetch them with DIRS="..." fetch-rustc-tests.sh: beyond
borrowck and nll, these hold plain programs whose acceptance tests rsc for
false rejects). Each test that rsc's subset can express becomes
tests/borrowck/rustc_<dir>_<path>.rs, blessed against the oracle:

1. Text filters: no auxiliary files, no `//@` directives that change how
   the test is built (aux crates, revisions, compile flags, platform
   needs), no `#![feature]`.
2. rustc's `//@` directives and `//~` annotations are stripped (the
   verdict is the oracle's, not the annotations').
3. The oracle (rustc --emit=metadata, the harness's flags) must accept,
   or reject with borrow-checking errors only; a test whose errors are
   type errors and the like is not a borrowck test here.
4. rsc must get through analysis: accept, or report borrowck errors only.
   A test rsc reports "not supported" (or any other analysis error) for is
   not imported; the report lists them by reason, so the features that
   would cover the most tests show. Re-running the import picks them up
   as rsc grows.

The tests imported are whatever rsc says about them, right or wrong: the
harness (run.sh borrowck) then counts its false rejects and missed errors.
Every rustc_*.rs is rewritten on each run. The report goes to stdout and
to target/rustc-import/report.txt.
"""
import concurrent.futures
import os
import re
import subprocess
import sys
import tempfile

H = os.path.dirname(os.path.abspath(__file__))
R = os.path.dirname(H)
REPO = os.path.dirname(R)
sys.path.insert(0, H)
import compare  # noqa: E402

COMMIT = "8bab26f4f68e0e26f0bb7960be334d5b520ea452"
# borrowck and nll hold the closure borrowck tests too (closure-*,
# *-closure-*); closures and unboxed-closures are M6's (the closures note,
# docs/rsc-m6-closures-borrowck.md 5), and so are iterators and
# for-loop-while (plan 3.2), for false rejects in iterator code, and
# object-lifetime, traits/object, dyn-keyword and coercion (dyn Trait,
# plan 3.4.12).
DIRS = (
    "borrowck nll moves regions lifetimes liveness mir binding match pattern structs-enums let-else loops closures unboxed-closures iterators "
    "for-loop-while object-lifetime traits/object dyn-keyword coercion"
).split()
# Their tests are M6's (closures, iterators, dyn); the rest M5's.
M6_DIRS = ("closures/", "unboxed-closures/", "iterators/", "for-loop-while/", "object-lifetime/", "traits/object/", "dyn-keyword/", "coercion/")
T = "armv7-unknown-linux-musleabi"
ORACLE_FLAGS = ["--edition", "2021", "--target", T, "-C", "overflow-checks=on", "-C", "debuginfo=0", "-A", "warnings"]

# Codes of borrow-checking errors (rustc's, for the oracle) and those rsc's
# borrowck reports.
ORACLE_BC = set(
    "E0373 E0381 E0382 E0383 E0384 E0499 E0500 E0501 E0502 E0503 E0504 E0505 E0506 E0507 E0508 E0509 "
    "E0510 E0515 E0521 E0524 E0594 E0596 E0597 E0621 E0626 E0712 E0713 E0716 E0772".split()
)
RSC_BC = set("E0373 E0381 E0382 E0384 E0499 E0500 E0501 E0502 E0503 E0505 E0506 E0507 E0508 E0509 E0510 E0515 E0521 E0524 E0594 E0596 E0597 E0621 E0713 E0716".split())
# Borrow-checking errors without a code.
NOCODE_BC = ("lifetime may not live long enough", "borrowed data escapes", "captured variable cannot escape")
SKIP_DIRECTIVES = re.compile(
    r"^//@\s*(aux-build|aux-crate|aux-bin|revisions|compile-flags|needs-|only-|ignore-|normalize-|rustc-env|exec-env|proc-macro|incremental|no-prefer-dynamic)",
    re.M,
)
ERR_RE = re.compile(r"^(?:.*?: )?error(?:\[(E\d{4})\])?: (.*)$", re.M)
# Where an error is: rustc's "  --> FILE:LINE:COL" after it, rsc's
# "FILE:LINE:COL: error".
ORACLE_AT_RE = re.compile(r"^error(?:\[(E\d{4})\])?: (?!aborting)[^\n]*\n\s*--> [^:\n]*:(\d+):", re.M)
RSC_AT_RE = re.compile(r"^[^:\n]*:(\d+):\d+: error(?:\[(E\d{4})\])?:", re.M)


def toolchain():
    with open(os.path.join(REPO, "rust-toolchain.toml")) as f:
        return re.search(r'^channel\s*=\s*"(.*)"', f.read(), re.M).group(1)


def strip(src):
    """rustc's directives and error annotations out; None if nothing left."""
    out = []
    for line in src.split("\n"):
        if line.lstrip().startswith("//@"):
            continue
        i = line.find("//~")
        if i >= 0:
            kept = line[:i].rstrip()
            if not kept.strip():
                continue
            line = kept
        out.append(line)
    return "\n".join(out).strip("\n") + "\n"


def errors(stderr):
    """(code or None, message) of each error, without the final summary."""
    return [(c or None, m) for c, m in ERR_RE.findall(stderr or "") if not m.startswith(("aborting due to", "could not compile"))]


def borrowck_only(errs, codes):
    return all((c in codes) if c else m.startswith(NOCODE_BC) for c, m in errs)


def classify(path, rel, tc, tmp, rsc):
    """(kind, detail, stripped source): kind is import / skip-text /
    skip-oracle / skip-rsc."""
    with open(path, encoding="utf-8", errors="replace") as f:
        src = f.read()
    if "/auxiliary/" in "/" + rel:
        return "skip-text", "auxiliary file", None
    m = SKIP_DIRECTIVES.search(src)
    if m:
        return "skip-text", "directive " + m.group(1).rstrip("-"), None
    if re.search(r"#!\[\s*feature", src):
        return "skip-text", "#![feature]", None
    body = strip(src)
    name = "rustc_" + re.sub(r"[^A-Za-z0-9]", "_", rel[:-3])
    f = os.path.join(tmp, name + ".rs")
    with open(f, "w") as out:
        out.write(body)
    o = subprocess.run(["rustc", "+" + tc, *ORACLE_FLAGS, "--emit=metadata", "-o", os.path.join(tmp, name + ".rmeta"), f],
                       capture_output=True, text=True)
    oerrs = errors(o.stderr)
    if o.returncode != 0 and (not oerrs or not borrowck_only(oerrs, ORACLE_BC)):
        others = sorted({c or "no code" for c, m in oerrs if not ((c in ORACLE_BC) if c else m.startswith(NOCODE_BC))})
        return "skip-oracle", "oracle: not only borrowck errors (" + ", ".join(others[:3]) + ")", None
    want = compare.verdict(o.returncode, o.stderr)
    try:
        c = subprocess.run([rsc, "--emit=metadata", "-o", os.path.join(tmp, name + ".cand"), f], capture_output=True, text=True, timeout=60)
    except subprocess.TimeoutExpired:
        return "skip-rsc", "rsc took over 60 s", None
    if c.returncode not in (0, 1):
        m = re.search(r"invalid IR for [^:]*: [^:]*: ([^\n]*)", c.stderr)
        return "skip-rsc", "rsc crashed: " + (("invalid IR: " + m.group(1)) if m else "status %d" % c.returncode), None
    cerrs = errors(c.stderr)
    for code, msg in cerrs:
        if "not supported in rsc" in msg or "not implemented" in msg:
            # The feature, without the test's own names.
            return "skip-rsc", "not supported: " + re.sub(r"`[^`]*`", "`_`", msg)[:90], None
    if not borrowck_only(cerrs, RSC_BC):
        code, msg = next((c, m) for c, m in cerrs if not ((c in RSC_BC) if c else m.startswith(NOCODE_BC)))
        return "skip-rsc", "rsc analysis error %s: %s" % (code or "", re.sub(r"`[^`]*`", "`_`", msg)[:70]), None
    # The errors' lines, to see disagreements a verdict hides (an error on
    # a line where rustc has none is a false reject there).
    olines = {(c or "reject", int(l)) for c, l in ORACLE_AT_RE.findall(o.stderr)}
    clines = {(c or "reject", int(l)) for l, c in RSC_AT_RE.findall(c.stderr)}
    return "import", want, (name, body, olines, clines)


def main(argv):
    dry = "--dry-run" in argv
    args = [a for a in argv[1:] if not a.startswith("--")]
    src = args[0] if args else os.path.expanduser("~/.cache/rsc-infra/rustc-tests/" + COMMIT)
    tc = toolchain()
    # The debug build: its IR validation turns a sema bug into a crash
    # (listed), not a test.
    subprocess.run(["cargo", "build", "--quiet", "--bin", "rsc-host"], cwd=R, check=True)
    rsc = os.path.join(R, "target", "debug", "rsc-host")
    # std as run.sh builds it (docs/rsc-m5-rmeta.md): rsc reads
    # RSC_LIB/std.rmeta, or fails every test.
    lib = os.path.join(R, "target", "rustc-import", "std")
    os.makedirs(lib, exist_ok=True)
    subprocess.run([rsc, "-Z", "build-std", "-o", lib], check=True, stdout=subprocess.DEVNULL)
    os.environ["RSC_LIB"] = lib
    files = []
    for d in DIRS:
        base = os.path.join(src, "tests", "ui")
        for root, _, names in os.walk(os.path.join(base, d)):
            for n in names:
                if n.endswith(".rs"):
                    p = os.path.join(root, n)
                    files.append((p, os.path.relpath(p, base)))
    files.sort(key=lambda x: x[1])
    tdir = os.path.join(R, "tests", "borrowck")
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        with concurrent.futures.ThreadPoolExecutor(max_workers=int(os.environ.get("JOBS") or 0) or os.cpu_count() or 4) as ex:
            futs = [ex.submit(classify, p, rel, tc, tmp, rsc) for p, rel in files]
            for (p, rel), fu in zip(files, futs):
                results.append((rel,) + fu.result())
    # The `//@ known:` lines of the tests there now are kept.
    known = {}
    for n in os.listdir(tdir):
        if n.startswith("rustc_") and n.endswith(".rs"):
            with open(os.path.join(tdir, n)) as f:
                ks = compare.KNOWN_RE.findall(f.read())
            if ks:
                known[n[:-3]] = ks
            if not dry:
                os.remove(os.path.join(tdir, n))
    counts, reasons, verdicts, lines_off = {}, {}, {}, []
    for rel, kind, detail, item in results:
        counts[kind] = counts.get(kind, 0) + 1
        if kind == "import":
            v = "accept" if detail == "accept" else "reject"
            verdicts[v] = verdicts.get(v, 0) + 1
            name, body, olines, clines = item
            # Line numbers in the written file: 4 header lines more (and a
            # line per known line).
            hdr = 4 + len(known.get(name, []))
            ol = {l for _, l in olines}
            extra = sorted(x for x in clines if x[1] not in ol)
            missed = sorted(x for x in olines if x[1] not in {l for _, l in clines})
            if extra or missed:
                at = lambda xs: " ".join("%s@%d" % (c, l + hdr) for c, l in xs)
                lines_off.append("%s: rsc only [%s] rustc only [%s]" % (name, at(extra), at(missed)))
            if not dry:
                with open(os.path.join(tdir, name + ".rs"), "w") as f:
                    ms = "M6" if rel.startswith(M6_DIRS) else "M5"
                    f.write("//@ milestone: %s\n//@ expect: %s\n" % (ms, detail))
                    for k in known.get(name, []):
                        f.write("//@ known: %s\n" % k)
                    f.write("// From rustc's tests/ui/%s (rust-lang/rust %s, MIT/Apache-2.0),\n" % (rel, COMMIT[:12]))
                    f.write("// with its //@ directives and //~ annotations removed.\n")
                    f.write(body)
        else:
            reasons.setdefault((kind, detail), []).append(rel)
    lines = ["rustc tests: %d files" % len(results)]
    lines.append("imported: %d (%s)" % (counts.get("import", 0), ", ".join("%s %d" % kv for kv in sorted(verdicts.items()))))
    for k in ("skip-text", "skip-oracle", "skip-rsc"):
        lines.append("%s: %d" % (k, counts.get(k, 0)))
    lines.append("")
    lines.append("imported, errors on different lines (rsc only: rsc errs where rustc has no error):")
    lines.extend("  " + x for x in lines_off)
    lines.append("")
    lines.append("skipped, by reason (most first):")
    for (kind, detail), rels in sorted(reasons.items(), key=lambda kv: -len(kv[1])):
        lines.append("%5d  %-11s %s   (e.g. %s)" % (len(rels), kind, detail, rels[0]))
    report = "\n".join(lines) + "\n"
    os.makedirs(os.path.join(R, "target", "rustc-import"), exist_ok=True)
    with open(os.path.join(R, "target", "rustc-import", "report.txt"), "w") as f:
        f.write(report)
    sys.stdout.write(report)


if __name__ == "__main__":
    main(sys.argv)
