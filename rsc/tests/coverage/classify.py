#!/usr/bin/env python3
"""classify.py: the coverage audit's verdicts (run.sh runs it).

    classify.py WORK PROBES [--save [NAME]]

WORK is run.sh's run directory (oracle/, cand/, as in-container.sh leaves
them), PROBES is rsc/tests/coverage. Each probe gets one class:

  works       rsc compiles it, and its run matches the oracle's (stdout,
              floats as values; the status class; a panic's LINE:COL), as
              rsc/harness/compare.py compares
  wrong       rsc compiles it and it runs, with another stdout or outcome
  reject-c    rsc rejects it: the compiler (sema, borrowck, codegen)
  reject-l    rsc rejects it: std is missing the item (std-lite's
              "not supported" path, or a method, trait impl or item of a
              std type that isn't there)
  design      rsc rejects it, and the probe says `//@ by-design:`
  crash       rsc-host crashed or hung, the link failed, or the program
              died by a signal, a timeout or a runner error (armrun's
              125) where the oracle didn't
  probe-error the oracle didn't build or run (a bug in the probe)
  not-run     rsc compiled it, but there's no run (the container failed)

The reject-c / reject-l split is a heuristic on rsc's first error; the
gap list in docs/rsc-coverage.md is checked by hand.

Prints a summary. --save writes PROBES/results.tsv (probe, rank, class,
detail, and every rsc error as LINE:COL: MESSAGE) and PROBES/results.md
(NAME.tsv and NAME.md with a NAME) (the matrix by area).
"""
import os
import re
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "harness"))
import compare  # noqa: E402  (rsc/harness/compare.py: run_result, check)

CLASSES = ["works", "wrong", "reject-c", "reject-l", "design", "crash", "probe-error", "not-run"]
TITLES = {
    "works": "works", "wrong": "wrong output", "reject-c": "rejects (compiler)",
    "reject-l": "rejects (std missing)", "design": "unsupported by design", "crash": "crash",
    "probe-error": "probe error", "not-run": "not run",
}
RANK_RE = re.compile(r"^//@ rank: *(\d)", re.M)
ITEM_RE = re.compile(r"^//@ item: *(.*)$", re.M)
DESIGN_RE = re.compile(r"^//@ by-design: *(.*)$", re.M)
ERR_RE = re.compile(r"^(?:.*?\.rs:\d+:\d+: )?(error.*)$", re.M)
STD_TYPES = (
    "Vec String str &str &String char bool f32 f64 i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize "
    "Option Result HashMap HashSet BTreeMap BTreeSet VecDeque BinaryHeap Box Rc Weak RefCell Cell Ref RefMut "
    "Chars CharIndices Bytes Lines Split SplitWhitespace Iter IterMut IntoIter Range RangeInclusive Map Filter "
    "Rev Zip Enumerate Skip Take Chain Peekable StepBy Stdin StdinLock Stdout File BufReader BufWriter Args "
    "Ordering Error ErrorKind ParseIntError ParseFloatError Formatter Entry Keys Values"
).split()


def read(path):
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read()
    except FileNotFoundError:
        return None


def all_errors(text):
    """Every distinct error line, in order, as LINE:COL: MESSAGE."""
    out = []
    for m in re.finditer(r"^(?:.*?\.rs:(\d+):(\d+): )(error.*)$", text or "", re.M):
        e = "%s:%s: %s" % (m.group(1), m.group(2), m.group(3).strip())
        if e not in out:
            out.append(e)
    return out


def first_error(text):
    m = ERR_RE.search(text or "")
    if m:
        return m.group(1).strip()
    lines = [l for l in (text or "").splitlines() if l.strip() and " bytes, " not in l]
    return lines[0].strip() if lines else ""


def user_types(src):
    return set(re.findall(r"\b(?:struct|enum|trait|union|type)\s+([A-Za-z_]\w*)", src))


def base_type(t):
    t = t.strip().lstrip("&").replace("mut ", "").replace("dyn ", "").strip()
    return re.split(r"[<\[ (]", t, maxsplit=1)[0] or t


def is_std_gap(err, src):
    """True if rsc's first error looks like a missing std item."""
    if "standard library is not supported" in err:
        return True
    mine = user_types(src)
    m = re.search(r"no (?:method|function or associated item|associated item) named `[^`]*` found for (?:\w+ )?`([^`]*)`", err)
    if m:
        return base_type(m.group(1)) not in mine
    m = re.search(r"the trait bound `([^`]*?): ([^`<]*)[^`]*` is not satisfied", err)
    if m:
        return base_type(m.group(1)) not in mine and base_type(m.group(2)) not in mine
    m = re.search(r"`([^`]*)` (?:doesn't|does not) implement `([^`]*)`", err)
    if m:
        return base_type(m.group(1)) not in mine and base_type(m.group(2)) not in mine
    if re.search(r"(?:cannot find|unresolved|could not find)[^`]*`(?:std|core|alloc)::", err):
        return True
    if re.search(r"in `(?:std|core)::[^`]*`", err):
        return True
    return False


def classify(work, pdir, pid):
    n = pid.replace("/", "__")
    src = read(os.path.join(pdir, pid + ".rs"))
    design = DESIGN_RE.search(src)
    ocs = (read(os.path.join(work, "oracle", n + ".cstatus")) or "").strip()
    if ocs != "0":
        return "probe-error", "rustc: " + first_error(read(os.path.join(work, "oracle", n + ".cerr")))
    oracle = compare.run_result(os.path.join(work, "oracle", n))
    ccs = (read(os.path.join(work, "cand", n + ".cstatus")) or "").strip()
    cerr = read(os.path.join(work, "cand", n + ".cerr")) or ""
    if ccs != "0":
        err = first_error(cerr)
        if ccs not in ("1",) or "panicked at" in cerr or "internal compiler error" in cerr:
            why = "hang" if ccs == "142" else "status %s" % ccs
            m = re.search(r"panicked at ([^\n]*)\n?([^\n]*)", cerr)
            return "crash", "rsc-host %s%s" % (why, ": panicked at " + m.group(1) + " " + m.group(2) if m else ": " + err)
        if design:
            return "design", "%s: %s" % (design.group(1).strip(), err)
        return ("reject-l" if is_std_gap(err, src) else "reject-c"), err
    if oracle is None:
        return "probe-error", "the oracle did not run"
    cand = compare.run_result(os.path.join(work, "cand", n))
    if cand is None:
        lerr = read(os.path.join(work, "cand", n + ".lerr"))
        if lerr is not None and lerr.strip():
            undef = sorted(set(re.findall(r"undefined symbol '([^']*)'", lerr)))
            return "crash", "link failed: " + (", ".join(undef[:4]) if undef else lerr.strip().splitlines()[0])
        return "not-run", "no candidate run"
    why = compare.check(oracle, cand)
    if why is None:
        return "works", ""
    st = int((read(os.path.join(work, "cand", n + ".status")) or "0").strip() or 0)
    ost = int((read(os.path.join(work, "oracle", n + ".status")) or "0").strip() or 0)
    if st != ost and (st in (124, 125) or st > 128 or st == 1 and "Segmentation" in (read(os.path.join(work, "cand", n + ".stderr")) or "")):
        return "crash", "status %d (%s); %s" % (st, "timeout" if st == 124 else "runner error" if st == 125 else "signal %d" % (st - 128), why)
    return "wrong", why


def main():
    work, pdir = sys.argv[1], sys.argv[2]
    rest = sys.argv[3:]
    save = "--save" in rest
    name = "results"
    if save and rest.index("--save") + 1 < len(rest):
        name = rest[rest.index("--save") + 1]
    ids = [l.strip() for l in open(os.path.join(work, "probes")) if l.strip()]
    rows = []
    for pid in ids:
        src = read(os.path.join(pdir, pid + ".rs"))
        rank = int(RANK_RE.search(src).group(1))
        cls, detail = classify(work, pdir, pid)
        errs = all_errors(read(os.path.join(work, "cand", pid.replace("/", "__") + ".cerr"))) if cls.startswith("reject") or cls == "design" else []
        rows.append((pid, rank, cls, detail.replace("\t", " ").replace("\n", " "), " | ".join(errs).replace("\t", " ")))
    areas = {}
    for pid, rank, cls, _, _ in rows:
        a = areas.setdefault(pid.split("/")[0], {c: 0 for c in CLASSES})
        a[cls] += 1
    for pid, rank, cls, detail, _ in rows:
        if cls != "works":
            print("%-12s r%d %-34s %s" % (cls, rank, pid, detail[:150]))
    tot = {c: sum(a[c] for a in areas.values()) for c in CLASSES}
    print("total: " + ", ".join("%s %d" % (c, tot[c]) for c in CLASSES if tot[c]))
    if save:
        with open(os.path.join(pdir, name + ".tsv"), "w") as f:
            f.write("probe\trank\tclass\tdetail\terrors\n")
            for r in rows:
                f.write("%s\t%d\t%s\t%s\t%s\n" % r)
        used = [c for c in CLASSES if tot[c]]
        with open(os.path.join(pdir, name + ".md"), "w") as f:
            f.write("| Area | Probes | " + " | ".join(TITLES[c] for c in used) + " |\n")
            f.write("|---|---|" + "---|" * len(used) + "\n")
            for a in sorted(areas):
                f.write("| %s | %d | " % (a, sum(areas[a].values())) + " | ".join(str(areas[a][c]) for c in used) + " |\n")
            f.write("| **total** | **%d** | " % len(rows) + " | ".join("**%d**" % tot[c] for c in used) + " |\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
