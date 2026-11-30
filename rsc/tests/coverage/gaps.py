#!/usr/bin/env python3
"""gaps.py [PROBES [NAME]]: group every rsc error in results.tsv (NAME.tsv) into gaps, ranked.

Each error becomes a gap key: a missing method `T::name` (with T folded:
&str, String and str are `str`; the slice, array and Vec iterators are
`Iterator`), a std path rsc doesn't have (the source text at the error),
or the message itself. A gap's weight is the sum, over the probes it
appears in (once per probe), of 8 / 4 / 2 / 1 for rank 1 / 2 / 3 / 4: how
much common code it blocks. The ranked list in docs/rsc-coverage.md is
made from this by hand (merging related keys, adding effort).
"""
import os
import re
import sys

D = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
W = {1: 8, 2: 4, 3: 2, 4: 1}
FOLD = [
    (r"^(&mut |&)?(str|String|&_|&&str)$", "str"),
    (r"^(Iter|IntoIter|Chars|Map|Filter|Rev|Zip|Enumerate|Skip|Take|Chain|Peekable|StepBy)(<.*>)?$", "Iterator"),
    (r"^(&mut |&)?(\[_; \d+\]|\[\w+; \d+\]|\[_\]|\[\w+\]|Vec<.*>)$", "slice/Vec"),
    (r"^Option<.*>$", "Option"),
    (r"^Result<.*>$", "Result"),
    (r"^(i8|i16|i32|i64|isize|u8|u16|u32|u64|usize)$", "int"),
    (r"^(f32|f64)$", "float"),
    (r"^HashMap<.*>$", "HashMap"),
    (r"^HashSet<.*>$", "HashSet"),
]


def fold(t):
    for pat, name in FOLD:
        if re.match(pat, t):
            return name
    return t


def src_at(lines, ln, col, n=40):
    try:
        return lines[ln - 1][col - 1:col - 1 + n]
    except IndexError:
        return ""


def key(err, lines):
    m = re.match(r"(\d+):(\d+): (.*)$", err)
    ln, col, msg = int(m.group(1)), int(m.group(2)), m.group(3)
    m = re.search(r"no method named `([^`]*)` found for `([^`]*)`", msg)
    if m:
        return "method %s::%s" % (fold(m.group(2)), m.group(1))
    m = re.search(r"no function or associated item named `([^`]*)` found", msg)
    if m:
        s = re.search(r"([\w:]+)::%s\b" % re.escape(m.group(1)), lines[ln - 1] if ln <= len(lines) else "")
        return "assoc fn %s::%s" % (fold(s.group(1)) if s else "?", m.group(1))
    if "standard library is not supported" in msg:
        s = re.match(r"[\w:]+(::\{[^}]*\})?", src_at(lines, ln, col))
        return "std path %s" % (s.group(0) if s else src_at(lines, ln, col, 20))
    return re.sub(r"`[^`]*_[^`]*`", "`..`", msg)


def main():
    name = sys.argv[2] if len(sys.argv) > 2 else "results"
    rows = [l.rstrip("\n").split("\t") for l in open(os.path.join(D, name + ".tsv"))][1:]
    gaps = {}
    for r in rows:
        pid, rank, cls = r[0], int(r[1]), r[2]
        if not cls.startswith("reject"):
            continue
        lines = open(os.path.join(D, pid + ".rs")).read().splitlines()
        seen = set()
        for e in filter(None, (r[4] if len(r) > 4 else "").split(" | ")):
            k = key(e, lines)
            if k in seen:
                continue
            seen.add(k)
            g = gaps.setdefault(k, {"w": 0, "probes": [], "first": 0})
            g["w"] += W[rank]
            g["probes"].append("%s(r%d)" % (pid, rank))
            if e == r[4].split(" | ")[0]:
                g["first"] += 1
    for k, g in sorted(gaps.items(), key=lambda kv: (-kv[1]["w"], kv[0])):
        print("%3d  %2d probes (%2d first)  %-60s %s" % (g["w"], len(g["probes"]), g["first"], k[:60], " ".join(g["probes"][:6])))


if __name__ == "__main__":
    main()
