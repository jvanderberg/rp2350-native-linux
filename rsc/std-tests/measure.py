#!/usr/bin/env python3
"""measure.py: the size of std-lite's source (rsc/std/*.rs, what rsc embeds).

Prints per file: lines, code lines (not blank, not comment-only), header
lines (code lines outside fn bodies: what pass 1 parses for every compile)
and body lines (code lines inside fn bodies, stepped over as spans and
parsed only when used).
"""
import glob, os, re, sys

def strip(src):
    """Comments, strings and char literals blanked, newlines kept."""
    out, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith('//', i):
            j = src.find('\n', i)
            j = n if j < 0 else j
            out.append(' ' * (j - i)); i = j
        elif src.startswith('/*', i):
            j = src.find('*/', i) + 2
            out.append(re.sub(r'[^\n]', ' ', src[i:j])); i = j
        elif c == '"':
            j = i + 1
            while src[j] != '"':
                j += 2 if src[j] == '\\' else 1
            out.append(re.sub(r'[^\n]', ' ', src[i:j + 1])); i = j + 1
        elif c == "'" and re.match(r"'(\\.|\\u\{[0-9a-fA-F]+\}|[^\\'])'", src[i:]):
            m = re.match(r"'(\\.|\\u\{[0-9a-fA-F]+\}|[^\\'])'", src[i:])
            out.append(' ' * len(m.group(0))); i += len(m.group(0))
        else:
            out.append(c); i += 1
    return ''.join(out)

def measure(path):
    src = open(path, encoding='utf-8').read()
    lines = src.split('\n')
    if lines and lines[-1] == '':
        lines.pop()
    code = strip(src).split('\n')
    stack, pending_fn = [], False   # stack of True (fn body) / False
    total = len(lines); ncode = header = body = 0
    for raw, s in zip(lines, code):
        in_body = any(stack)
        is_code = s.strip() != ''
        if is_code:
            ncode += 1
            if in_body:
                body += 1
            else:
                header += 1
        for tok in re.finditer(r'\bfn\b|[{};]', s):
            t = tok.group(0)
            if t == 'fn' and not any(stack):
                pending_fn = True
            elif t == '{':
                stack.append(pending_fn and not any(stack))
                pending_fn = False
            elif t == '}':
                stack.pop()
            elif t == ';' and not any(stack):
                pending_fn = False
    return total, ncode, header, body

def main():
    d = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'std')
    files = sorted(glob.glob(os.path.join(d, '*.rs')))
    tot = [0, 0, 0, 0]
    print(f"{'file':<14}{'lines':>7}{'code':>7}{'header':>8}{'body':>7}")
    for f in files:
        m = measure(f)
        tot = [a + b for a, b in zip(tot, m)]
        print(f"{os.path.basename(f):<14}" + ''.join(f"{x:>{w}}" for x, w in zip(m, (7, 7, 8, 7))))
    print(f"{'total':<14}" + ''.join(f"{x:>{w}}" for x, w in zip(tot, (7, 7, 8, 7))))
    b = sum(os.path.getsize(f) for f in files)
    print(f"{b} bytes; at 4,700 lines/s: all lines {tot[0] / 4.7:.0f} ms, header lines {tot[2] / 4.7:.0f} ms")

main()
