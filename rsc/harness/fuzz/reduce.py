"""reduce.py: shrink a program while a mismatch persists (delta debugging).

    reduce(src, pred, log) -> the smallest program found

pred takes a list of programs and returns, for each, whether it is still
interesting (fuzz.py: rustc builds it and the mismatch has the same class
and signature). Candidates are tested in batches, so one batch is one
container run.

Every candidate deletes a set of lines:
- blocks: a line ending in `{` through its matching `}` (an item, a
  statement, a match arm), with a `#[derive]` line before it; biggest first
- unwraps: an if/for/while/loop header and its `}`, keeping the body; an
  `} else {` branch
- lines: chunks of n lines, n halving down to 1 (ddmin)
- expressions: a parenthesized subexpression replaced by one of its
  operands or by a literal (rewrites a line rather than deleting it)
The passes repeat until none makes progress. Loop counters (`kN += 1;`
and the `if kN > N { break ..; }` guard) are deleted only with their loop,
so a reduction can't make a loop infinite.
"""
import re

BATCH = 24
COUNTER = re.compile(r"^\s*(?:k\d+ \+= 1|o\d+ = if n\d+ == 0 \{ None \} else \{ Some\(n\d+ - 1\) \});$")
GUARD = re.compile(r"^\s*if k\d+ > \d+ \{$")
HEADER = re.compile(r"^\s*(?:'l\d+: )?(?:if |for |while |loop \{|\} else if |else )")


def indent(l):
    return len(l) - len(l.lstrip())


def code_only(l):
    """The line without string and char literals and comments, for brace counting."""
    l = re.sub(r'"(?:[^"\\]|\\.)*"', '""', l)
    l = re.sub(r"'(?:[^'\\]|\\.|\\u\{[0-9a-fA-F]+\})'", "' '", l)
    i = l.find("//")
    return l if i < 0 else l[:i]


def blocks(lines):
    """[(open line, close line)] for lines that end with `{` and the `}` line that closes them."""
    out = []
    stack = []
    for i, l in enumerate(lines):
        c = code_only(l)
        for ch in c:
            if ch == "{":
                stack.append((i, ch))
            elif ch == "}":
                if stack:
                    j, _ = stack.pop()
                    if j != i and code_only(lines[j]).rstrip().endswith("{"):
                        out.append((j, i))
    return out


def protected(lines):
    """{line: owner}: loop counter lines, deletable only with their owner (the loop header)."""
    prot = {}
    for i, l in enumerate(lines):
        if COUNTER.match(l) or GUARD.match(l):
            owner = i - 1
            while owner >= 0 and indent(lines[owner]) >= indent(l):
                owner -= 1
            prot[i] = owner
            if GUARD.match(l):
                prot[i + 1] = owner
                prot[i + 2] = owner
    return prot


def fix(cand, prot):
    """Keep protected lines whose owner the candidate doesn't delete."""
    return frozenset(i for i in cand if i not in prot or prot[i] in cand)


def apply(lines, cand):
    return [l for i, l in enumerate(lines) if i not in cand]


def sweep(lines, cands, pred, failed, log, what):
    """Try candidates (sets of lines to delete) in batches; apply the first batch's best. (lines, changed)"""
    prot = protected(lines)
    seen = set()
    todo = []
    for c in cands:
        c = fix(c, prot)
        if not c:
            continue
        key = tuple(lines[i] for i in sorted(c))
        if key in failed or key in seen:
            continue
        seen.add(key)
        todo.append((c, key))
    for at in range(0, len(todo), BATCH):
        chunk = todo[at:at + BATCH]
        ok = pred(["\n".join(apply(lines, c)) for c, _ in chunk])
        good = [c for (c, _), o in zip(chunk, ok) if o]
        for (c, key), o in zip(chunk, ok):
            if not o:
                failed.add(key)
        if good:
            good.sort(key=len, reverse=True)
            if len(good) > 1:
                union = frozenset().union(*good)
                if pred(["\n".join(apply(lines, union))])[0]:
                    log("%s: -%d lines (%d candidates together)" % (what, len(union), len(good)))
                    return apply(lines, union), True
            log("%s: -%d lines" % (what, len(good[0])))
            return apply(lines, good[0]), True
    return lines, False


def block_cands(lines):
    out = []
    for i, j in blocks(lines):
        s = set(range(i, j + 1))
        k = i - 1
        while k >= 0 and lines[k].lstrip().startswith("#["):
            s.add(k)
            k -= 1
        # an arm or a statement followed by `,` or `;` on the closing line goes as a whole
        out.append(frozenset(s))
    out.sort(key=len, reverse=True)
    return out


def unwrap_cands(lines):
    out = []
    bl = blocks(lines)
    for i, j in bl:
        h = lines[i]
        if HEADER.match(h) and not h.lstrip().startswith("}"):
            # if/for/while/loop: header and closer, keeping the body (only when the closer is a bare `}`)
            if lines[j].strip() == "}":
                out.append(frozenset([i, j]))
        if h.strip().startswith("} else"):
            # drop an else branch: the `} else {` line through the body, keeping the closer
            out.append(frozenset(range(i, j)))
    return out


def line_cands(lines, n):
    return [frozenset(range(k, min(k + n, len(lines)))) for k in range(0, len(lines), n)]


PAREN = re.compile(r"\(")


def subexprs(line):
    """Spans (start, end) of parenthesized groups in the code part of a line."""
    c = code_only(line)
    if len(c) != len(line):
        return []
    out, st = [], []
    for i, ch in enumerate(c):
        if ch == "(":
            st.append(i)
        elif ch == ")" and st:
            out.append((st.pop(), i + 1))
    return out


def split_top(s):
    """Top-level operands of `(a OP b)`: [a, b] or []."""
    inner = s[1:-1]
    depth = 0
    for m in re.finditer(r"[()\[\]{}]| (?:[-+*/%^&|]|<<|>>|&&|\|\||==|!=|<=|>=|<|>) ", inner):
        t = m.group(0)
        if t in "([{":
            depth += 1
        elif t in ")]}":
            depth -= 1
        elif depth == 0:
            return [inner[:m.start()], inner[m.end():]]
    return []


def expr_pass(lines, pred, failed, log):
    """Replace a parenthesized binary expression by one of its operands."""
    changed = False
    i = 0
    while i < len(lines):
        line = lines[i]
        spans = sorted(subexprs(line), key=lambda s: s[0] - s[1])[:BATCH]
        variants = []
        for a, b in spans:
            ops = split_top(line[a:b])
            for o in ops:
                nl = line[:a] + o.strip() + line[b:]
                key = ("expr", line, nl)
                if key not in failed:
                    variants.append((nl, key))
        if variants:
            variants = variants[:BATCH]
            progs = ["\n".join(lines[:i] + [nl] + lines[i + 1:]) for nl, _ in variants]
            ok = pred(progs)
            hit = [v for v, o in zip(variants, ok) if o]
            for v, o in zip(variants, ok):
                if not o:
                    failed.add(v[1])
            if hit:
                best = min(hit, key=lambda v: len(v[0]))
                log("expr: line %d -%d chars" % (i + 1, len(line) - len(best[0])))
                lines = lines[:i] + [best[0]] + lines[i + 1:]
                changed = True
                continue  # the same line again
        i += 1
    return lines, changed


def reduce(src, pred, log=lambda s: None, exprs=True):
    lines = src.rstrip("\n").split("\n")
    rounds = 0
    while True:
        rounds += 1
        failed = set()
        progress = False
        # blocks, biggest first, until none goes
        while True:
            lines, c = sweep(lines, block_cands(lines), pred, failed, log, "block")
            if not c:
                break
            progress = True
        while True:
            lines, c = sweep(lines, unwrap_cands(lines), pred, failed, log, "unwrap")
            if not c:
                break
            progress = True
        n = max(1, len(lines) // 4)
        while n >= 1:
            lines, c = sweep(lines, line_cands(lines, n), pred, failed, log, "lines/%d" % n)
            if c:
                progress = True
                continue
            n //= 2
        if not progress and exprs:
            lines, c = expr_pass(lines, pred, failed, log)
            progress = c
        log("round %d: %d lines" % (rounds, len(lines)))
        if not progress or rounds > 12:
            break
    return "\n".join(lines) + "\n"
