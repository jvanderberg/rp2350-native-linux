#!/usr/bin/env python3
"""gen.py: random, valid, deterministic programs in rsc's subset.

    gen.py SEED [--size N] [--hazard P] [--m5]   the program on stdout

Tier 1, M1-M3 (rsc/tests/run-pass shows what works): integers of every
width up to 64 bits, bool, char, f32/f64, &str, tuples, arrays, slices,
structs and enums with data (derive Clone, Copy, Debug, PartialEq),
Option/Result, & and &mut parameters; functions with many mixed
arguments, impl methods, loops (for, while, loop with labels and break
values), match (dense and sparse, guards, ranges, slice patterns, @
bindings), if let, let else, ?, `as` casts across the numeric types,
bool and char, and println! with format specs.

Valid for rustc by construction:
- Every local is a Copy value. References exist only as parameters (and
  as the bindings of a match on a slice), so no borrow outlives a call.
  A call's &mut argument has a root that no other argument mentions; a
  match through a slice freezes (or locks) its root in the arms.
- Arithmetic that could overflow is masked so it can't (or goes through
  the program's own checked helpers), apart from the "hazards", which
  are raw on purpose (overflow, division by zero, bounds, shifts) and are
  emitted with probability P (--hazard). Their operands always include
  a parameter-derived value, so rustc's const lints can't see them.
- Integer literals carry a suffix wherever inference wouldn't fix their
  type, and are always in range.
- Loops have bounded trip counts and a cost model bounds the run time
  and the output.
Seeded: the same SEED and options give the same program.
"""
import random
import re
import sys

INTS = {
    "i8": (8, True), "i16": (16, True), "i32": (32, True), "i64": (64, True), "isize": (32, True),
    "u8": (8, False), "u16": (16, False), "u32": (32, False), "u64": (64, False), "usize": (32, False),
}
FLOATS = ("f32", "f64")
SCALARS = tuple(INTS) + FLOATS + ("bool", "char")


def is_int(t):
    return isinstance(t, str) and t in INTS


def is_float(t):
    return t in FLOATS


def is_num(t):
    return is_int(t) or is_float(t)


def bits(t):
    return INTS[t][0]


def signed(t):
    return INTS[t][1]


def imin(t):
    return -(1 << (bits(t) - 1)) if signed(t) else 0


def imax(t):
    return (1 << (bits(t) - 1)) - 1 if signed(t) else (1 << bits(t)) - 1


def kind(t):
    return t if isinstance(t, str) else t[0]


# non-Copy kinds (--drop): ('d', D) a struct with a Drop impl, ('h', H) a struct
# holding them, ('od', D) Option<D>, ('m', M) an enum with D payloads
NC = ("d", "h", "od", "m", "hs", "hv", "hb")
# --heap: ('hs', 'String'), ('hv', T) Vec<T>, ('hb', T) Box<T> (T a scalar): always Clone and PartialEq
HEAP = ("hs", "hv", "hb")


def is_nc(t):
    return not isinstance(t, str) and t[0] in NC


class Prog:
    """The user types: structs {name: (tuple_struct, [(field, ty)])}, enums {name: [(variant, kind, payload)]}."""

    def __init__(self):
        self.structs = {}
        self.enums = {}
        self.ncs = {}  # name -> (kind 'd'|'h', [(field, ty)], has_drop)
        self.ncenums = {}  # name -> [(variant, kind, payload)]

    def rs(self, t):
        k = kind(t)
        if isinstance(t, str):
            return "&'static str" if t == "str" else t
        if k == "tup":
            inner = [self.rs(x) for x in t[1:]]
            return "(" + inner[0] + ",)" if len(inner) == 1 else "(" + ", ".join(inner) + ")"
        if k == "arr":
            return "[%s; %d]" % (self.rs(t[1]), t[2])
        if k in ("st", "en", "d", "h", "m", "hs"):
            return t[1]
        if k == "hv":
            return "Vec<%s>" % t[1]
        if k == "hb":
            return "Box<%s>" % t[1]
        if k == "od":
            return "Option<%s>" % t[1]
        if k == "pair":
            return "Pair<%s>" % self.rs(t[1])
        if k == "opt":
            return "Option<%s>" % self.rs(t[1])
        if k == "res":
            return "Result<%s, %s>" % (self.rs(t[1]), self.rs(t[2]))
        if k == "ref":
            return "&" + self.rs(t[1])
        if k == "mut":
            return "&mut " + self.rs(t[1])
        if k == "sl":
            return "&[%s]" % self.rs(t[1])
        if k == "msl":
            return "&mut [%s]" % self.rs(t[1])
        raise ValueError(t)

    def has_float(self, t):
        """PartialEq-only types can't be matched on by value in some patterns; also no Eq."""
        k = kind(t)
        if isinstance(t, str):
            return is_float(t)
        if k == "tup":
            return any(self.has_float(x) for x in t[1:])
        if k in ("arr", "opt", "ref", "sl", "pair"):
            return self.has_float(t[1])
        if k == "res":
            return self.has_float(t[1]) or self.has_float(t[2])
        if k == "st":
            return any(self.has_float(ft) for _, ft in self.structs[t[1]][1])
        if k == "en":
            return any(self.has_float(x) for _, _, p in self.enums[t[1]] for _, x in p)
        return False


class Var:
    def __init__(self, name, ty, mut=False, opaque=True):
        self.name, self.ty, self.mut, self.opaque = name, ty, mut, opaque
        self.loopdepth = None


class Fn:
    def __init__(self, name, params, ret, method_of=None, self_kind=None):
        self.name, self.params, self.ret = name, params, ret
        self.method_of, self.self_kind = method_of, self_kind
        self.cost = 1
        self.lines = 0
        self.lines_out = []


class Env:
    """Scopes of variables; frozen roots (read only) and locked roots (no access)."""

    def __init__(self, globals_=()):
        self.frames = [list(globals_)]
        self.frozen = set()
        self.locked = set()
        self.dead = set()  # moved non-Copy locals (a move is never undone)
        self.revive = [set()]  # per frame: dead names a binding here shadows (dead again at the pop)
        self.loopdepth = 0

    def push(self):
        self.frames.append([])
        self.revive.append(set())

    def pop(self):
        self.frames.pop()
        # `let v3 = f(v3);` moves the outer v3: it is still moved when the shadow goes (seed 757239)
        self.dead |= self.revive.pop()

    def add(self, v):
        # shadowing: the newest wins
        if getattr(v, "loopdepth", None) is None:
            v.loopdepth = self.loopdepth
        if v.name in self.dead:
            self.revive[-1].add(v.name)
            self.dead.discard(v.name)
        self.frames[-1].append(v)

    def vars(self):
        seen = {}
        for fr in self.frames:
            for v in fr:
                seen[v.name] = v
        return [v for v in seen.values() if v.name not in self.locked and v.name not in self.dead]

    def copy_state(self):
        return (set(self.frozen), set(self.locked))

    def restore(self, st):
        self.frozen, self.locked = st


class Ctx:
    """Per function: the function, the loop nesting (labels, the cost multiplier), names."""

    def __init__(self, fn, budget):
        self.fn = fn
        self.mult = 1
        self.loops = []  # (label or None, kind) innermost last
        self.n = 0
        self.depth = 0
        self.budget = budget
        self.no_move = 0  # >0: no moves (format arguments, guards)
        self.local_fns = []  # fn items in this body

    def fresh(self, p="v"):
        self.n += 1
        return "%s%d" % (p, self.n)


WRAP = 4096
TOKEN = re.compile(r'"(?:[^"\\]|\\.)*"|\'(?:[^\'\\]|\\.|\\u\{[0-9a-fA-F]+\})\'|//|, ')


def wrap(line):
    """A line over WRAP bytes split after `, ` (outside literals and comments) into lines of
    about WRAP / 2, indented 8 more: rustc and rsc see the same source, so panic locations
    still compare, and nothing a real program has is a 600 KB line."""
    if len(line) <= WRAP:
        return line
    pad = " " * (len(line) - len(line.lstrip()) + 8)
    out, start = [], 0
    for m in TOKEN.finditer(line):
        if m.group(0) == "//":
            break
        if m.group(0) == ", " and m.end() - start > WRAP // 2:
            out.append(line[start:m.end() - 1])
            start = m.end()
    out.append(line[start:])
    return ("\n" + pad).join(out)


class Gen:
    def __init__(self, seed, size=1.0, hazard=None, m5=False, drop=None, qpath=False, known_triggers=False,
                 clone=False, eq=False, ord=False, heap=False, conv=False, node_max=None, m6=False, m7=False,
                 num=False, enums=False, io=False, dyn_=False):
        self.r = random.Random(seed)
        self.dyn_ = dyn_  # 3.4 dyn Trait (with --m7): Box<dyn>, &dyn, &mut dyn, dyn Fn*
        m7 = m7 or dyn_
        self.io = io  # stdin (NAME.stdin), env::args (//@ run-args), fs in the fresh cwd, io::Error, process::exit
        self.enums = enums  # more enum, Option and Result values and returns; enums of up to two words (registers)
        self.num = num  # the primitive types' methods (plan 3.6): wrapping/checked/saturating/overflowing, pow, euclid, bit counts, float rounding, char classes
        self.m7 = m7  # iterators: for over IntoIterator, adapters, consumers, sorts, HashMap, drops through adapters
        m6 = m6 or m7
        self.m6 = m6  # closures: captures, the Fn traits through generics, impl Fn, fn items, drop order
        self.tkid = 0  # Tk ids (--m6)
        if node_max is not None:
            self.NODE_MAX = node_max or 10 ** 9  # 0: no bound (huge functions: rsc's codegen time)
        self.conv = conv  # Default (derive, T::default(), ..Default::default()), From/Into, ? through From
        self.default_types = set()  # value structs and enums deriving Default
        self.from_impls = {}  # struct -> T of its `impl From<T>`
        self.heap = heap  # String, Vec<T>, Box<T> as Drop types (with --drop): clone, ==, push, len, {:?}
        self.ord = ord  # PartialOrd/Ord: derives, an impl by hand (overriding lt), PartialOrd<T>, cmp, max/min/clamp
        self.ord_impl = set()  # value structs with a hand-written PartialOrd
        self.ord_types = set()  # value structs and enums deriving Ord
        self.eq = eq  # PartialEq/Eq: impls by hand (an overriding ne), Eq, PartialEq<T>, generic and UFCS ==
        self.eq_impl = set()  # value structs with a hand-written PartialEq
        self.eq_types = set()  # value structs and enums that are Eq too
        self.eq_cross = {}  # struct -> T of its `impl PartialEq<T>`
        self.nc_eq = set()  # Drop types deriving PartialEq
        self.clone = clone  # Clone on the Drop types: derived or by hand, `.clone()`, `dup<T: Clone>`
        self.clonable = set()  # names of the Drop types that are Clone
        self.clone_impl = set()  # ... with a hand-written impl (it prints, and the id goes up 1000)
        self.qpath = True  # <T as Trait>::f, with --m5 (supported since ef40308; the flag stays, a no-op)
        self.nest = 0  # expr calls in progress
        self.outer = 0  # expr and bool_expr calls in progress
        self.nodes = 0  # in the outermost one
        self.total = 0  # in the program
        self.known_triggers = known_triggers  # generate what triggers the reported, unfixed bugs
        self.drop = random.Random(seed ^ 0x5eed).random() < 0.5 if drop is None else drop
        # nesting: expression depth, loop nesting (a separate stream keeps the other choices per seed)
        dr = random.Random(seed ^ 0xdee9)
        self.edepth = dr.choice([3, 3, 3, 4, 5, 7])
        self.sdepth = dr.choice([3, 3, 4, 5])
        self.wide = dr.random() < 0.3
        self.did = 0
        self.seed = seed
        self.size = size
        self.hazard = hazard if hazard is not None else self.r.choice([0.0, 0.0, 0.01, 0.03, 0.08])
        self.m5 = m5
        self.p = Prog()
        self.fns = []
        self.helpers = {}  # name -> source
        self.out = []
        self.total_lines = 0
        self.const_mode = False
        self.globals = []
        self.global_src = []

    # -- random helpers ------------------------------------------------
    def chance(self, p):
        return self.r.random() < p

    def pick(self, xs):
        return self.r.choice(xs)

    def wpick(self, pairs):
        tot = sum(w for w, _ in pairs)
        x = self.r.random() * tot
        for w, v in pairs:
            x -= w
            if x < 0:
                return v
        return pairs[-1][1]

    # -- types ---------------------------------------------------------
    def scalar_ty(self):
        return self.wpick([(5, "i32"), (3, "u32"), (3, "i64"), (3, "u64"), (2, "u8"), (2, "i8"),
                           (2, "i16"), (2, "u16"), (2, "usize"), (1, "isize"), (2, "f64"), (2, "f32"),
                           (2, "bool"), (1, "char")])

    def value_ty(self, depth=0):
        """A Copy value type for a local, a field or a return."""
        if depth > 1:
            return self.scalar_ty()
        c = self.wpick([(10, "scalar"), (2, "tup"), (2, "arr"), (2, "st"), (7 if self.enums else 2, "en"),
                        (6 if self.enums else 2, "opt"), (4 if self.enums else 1, "res"), (1, "str")] +
                       ([(2, "pair")] if self.m5 else []))
        if c == "scalar":
            return self.scalar_ty()
        if c == "str":
            return "str"
        if c == "tup":
            return ("tup",) + tuple(self.value_ty(depth + 1) for _ in range(self.r.randint(1, 3)))
        if c == "arr":
            return ("arr", self.value_ty(depth + 1) if self.chance(0.3) else self.scalar_ty(), self.r.randint(1, 6))
        if c == "st" and self.p.structs:
            return ("st", self.pick(sorted(self.p.structs)))
        if c == "en" and self.p.enums:
            return ("en", self.pick(sorted(self.p.enums)))
        if c == "opt":
            return ("opt", self.small_ty() if self.enums and self.chance(0.6) else self.value_ty(depth + 1))
        if c == "res":
            return ("res", self.small_ty() if self.enums and self.chance(0.6) else self.value_ty(depth + 1), self.err_ty())
        if c == "pair":
            return ("pair", self.value_ty(depth + 1))
        return self.scalar_ty()

    def small_ty(self):
        """A scalar of one word or less."""
        return self.pick(["u8", "i8", "u16", "i16", "u32", "i32", "bool", "char", "f32", "usize", "isize"])

    def err_ty(self):
        return self.wpick([(3, "i32"), (2, "u8"), (2, "str"), (1, "u64")] +
                          ([(2, ("en", self.pick(sorted(self.p.enums))))] if self.p.enums else []))

    def param_ty(self):
        c = self.wpick([(12, "val"), (2, "ref"), (2, "mut"), (2, "sl"), (1, "msl")])
        t = self.value_ty()
        if self.drop and self.chance(0.25):
            t = self.nc_ty()
        if c == "val":
            return t
        if c in ("sl", "msl"):
            return (c, self.scalar_ty() if self.chance(0.7) else self.value_ty(1))
        return (c, t)

    def gen_types(self):
        ns = self.r.randint(1, 4)
        for i in range(ns):
            name = "S%d" % i
            tuple_struct = self.chance(0.25)
            fields = []
            for j in range(self.r.randint(1, 5)):
                t = self.value_ty(1)
                fields.append(("%d" % j if tuple_struct else "f%d" % j, t))
            self.p.structs[name] = (tuple_struct, fields)
        ne = self.r.randint(1, 3)
        for i in range(ne):
            name = "E%d" % i
            vs = []
            for j in range(self.r.randint(1, 5)):
                k = self.wpick([(3, "unit"), (3, "tup"), (2, "rec")])
                payload = []
                if k != "unit":
                    for q in range(self.r.randint(1, 3)):
                        t = self.value_ty(2)
                        payload.append(("%d" % q if k == "tup" else "x%d" % q, t))
                vs.append(("V%d" % j, k, payload))
            self.p.enums[name] = vs
        if self.enums:
            # up to two words: a tag and one word of payload (codegen's enums in registers)
            for i in range(ne, ne + self.r.randint(2, 4)):
                vs = []
                for j in range(self.r.randint(1, 4)):
                    k = self.wpick([(2, "unit"), (4, "tup"), (1, "rec")])
                    payload = []
                    if k != "unit":
                        ts = [self.small_ty()] if self.chance(0.7) else [self.pick(["u8", "i8", "bool"]), self.pick(["u16", "i16", "u8"])]
                        payload = [("%d" % q if k == "tup" else "x%d" % q, t) for q, t in enumerate(ts)]
                    vs.append(("V%d" % j, k, payload))
                self.p.enums["E%d" % i] = vs
        # fieldless enums, some with explicit discriminants: `as` casts
        self.p.discs = {}
        for i in range(self.r.randint(0, 2)):
            name = "K%d" % i
            vs, ds = [], []
            cur = -1
            for j in range(self.r.randint(1, 6)):
                if self.chance(0.4):
                    cur = self.r.randint(-300, 300) if cur == -1 and j == 0 else cur + self.r.randint(1, 1000)
                    ds.append(cur)
                else:
                    cur += 1
                    ds.append(None)
                vs.append(("V%d" % j, "unit", []))
            self.p.enums[name] = vs
            self.p.discs[name] = ds

    def gen_nc_types(self):
        """Drop types: D (id, v, a Drop impl that prints), H holding D, Option<D>, M with D payloads."""
        for i in range(self.r.randint(1, 3)):
            self.p.ncs["D%d" % i] = ("d", [("id", "u32"), ("v", self.scalar_ty())], True)
        ds = sorted(self.p.ncs)
        for i in range(self.r.randint(0, 2)):
            fields = []
            for j in range(self.r.randint(1, 4)):
                c = self.r.randint(0, 3)
                t = self.heap_ty() if self.heap and self.chance(0.3) else ("d", self.pick(ds)) if c == 0 else ("od", self.pick(ds)) if c == 1 else self.scalar_ty() if c == 2 else self.value_ty(1)
                fields.append(("g%d" % j, t))
            if not any(is_nc(t) for _, t in fields):
                fields.append(("g%d" % len(fields), ("d", self.pick(ds))))
            self.p.ncs["H%d" % i] = ("h", fields, self.chance(0.4))
        for i in range(self.r.randint(0, 2)):
            vs = [("A", "tup", [("0", ("d", self.pick(ds)))]), ("B", "tup", [("0", "u32")]), ("C", "unit", [])]
            if self.chance(0.5):
                vs.append(("R", "rec", [("d", ("d", self.pick(ds))), ("x", "i32")]))
            self.p.ncenums["M%d" % i] = vs
        if self.clone:
            self.pick_clonable()

    def pick_clonable(self):
        """Which Drop types are Clone (a separate stream: the rest of the program stays the same)."""
        cr = random.Random(self.seed ^ 0xc10e)
        for name in sorted(self.p.ncs):
            k, fields, _ = self.p.ncs[name]
            parts = [ft[1] for _, ft in fields if is_nc(ft) and kind(ft) not in HEAP]
            if all(p in self.clonable for p in parts) and cr.random() < 0.85:
                self.clonable.add(name)
                if cr.random() < 0.3:
                    self.clone_impl.add(name)
        for name in sorted(self.p.ncenums):
            parts = [pt[1] for _, _, payload in self.p.ncenums[name] for _, pt in payload if is_nc(pt) and kind(pt) not in HEAP]
            if all(p in self.clonable for p in parts) and cr.random() < 0.8:
                self.clonable.add(name)

    def pick_eq(self):
        """Which types get PartialEq by hand, Eq, PartialEq<T> (a separate stream)."""
        er = random.Random(self.seed ^ 0xe9e9)
        for name in sorted(self.p.structs):
            ts, fields = self.p.structs[name]
            if er.random() < 0.3:
                self.eq_impl.add(name)
            if is_int(fields[0][1]) and er.random() < 0.3:
                self.eq_cross[name] = fields[0][1]
        self.compute_eq_types()
        for name in sorted(self.p.ncs) + sorted(self.p.ncenums):
            if er.random() < 0.7:
                self.nc_eq.add(name)
        self.nc_eq_fix()

    def compute_eq_types(self):
        changed = True
        while changed:  # Eq: no floats anywhere, and every part Eq
            changed = False
            for name in sorted(self.p.structs) + sorted(self.p.enums):
                if name in self.eq_types:
                    continue
                parts = [ft for _, ft in self.p.structs[name][1]] if name in self.p.structs else \
                    [pt for _, _, payload in self.p.enums[name] for _, pt in payload]
                if all(self.is_eq(t) for t in parts):
                    self.eq_types.add(name)
                    changed = True

    def nc_eq_fix(self):
        for name in sorted(self.p.ncs):  # an H's D parts must be PartialEq too
            parts = [ft[1] for _, ft in self.p.ncs[name][1] if is_nc(ft) and kind(ft) not in HEAP]
            if not all(p in self.nc_eq for p in parts):
                self.nc_eq.discard(name)
        for name in sorted(self.p.ncenums):
            parts = [pt[1] for _, _, payload in self.p.ncenums[name] for _, pt in payload if is_nc(pt) and kind(pt) not in HEAP]
            if not all(p in self.nc_eq for p in parts):
                self.nc_eq.discard(name)

    def pick_ord(self):
        """Every value type is PartialOrd (derived, or by hand for some structs); Ord where Eq."""
        orr = random.Random(self.seed ^ 0x0d0d)
        if not self.eq:
            self.compute_eq_types()
        for name in sorted(self.p.structs):
            if orr.random() < 0.25:
                self.ord_impl.add(name)
        changed = True
        while changed:
            changed = False
            for name in sorted(self.p.structs) + sorted(self.p.enums):
                if name in self.ord_types or name not in self.eq_types or name in self.ord_impl:
                    continue
                parts = [ft for _, ft in self.p.structs[name][1]] if name in self.p.structs else \
                    [pt for _, _, payload in self.p.enums[name] for _, pt in payload]
                if all(self.is_ord(t) for t in parts):
                    self.ord_types.add(name)
                    changed = True

    def is_ord(self, t):
        if isinstance(t, str):
            return t not in ("f32", "f64")
        k = kind(t)
        if k in ("st", "en"):
            return t[1] in self.ord_types
        if k == "tup":
            return all(self.is_ord(x) for x in t[1:])
        if k in ("arr", "opt", "pair"):
            return self.is_ord(t[1])
        if k == "res":
            return self.is_ord(t[1]) and self.is_ord(t[2])
        return False

    def pick_conv(self):
        cr = random.Random(self.seed ^ 0xc0e7)
        changed = True
        while changed:
            changed = False
            for name in sorted(self.p.structs) + sorted(self.p.enums):
                if name in self.default_types:
                    continue
                if name in self.p.enums:
                    ok = any(k == "unit" for _, k, _ in self.p.enums[name])
                else:
                    ok = all(self.is_default(ft) for _, ft in self.p.structs[name][1])
                if ok:
                    self.default_types.add(name)
                    changed = True
        for name in sorted(self.p.structs):
            ft = self.p.structs[name][1][0][1]
            # (`let s: S = None.into();` too: bug 14, fixed by 7674aa2)
            if cr.random() < 0.5:
                self.from_impls[name] = ft

    def is_default(self, t):
        if isinstance(t, str):
            return True
        k = kind(t)
        if k in ("st", "en"):
            return t[1] in self.default_types
        if k == "tup":
            return all(self.is_default(x) for x in t[1:])
        if k == "arr":
            return t[2] <= 32 and self.is_default(t[1])
        if k == "pair":
            return self.is_default(t[1])
        return k == "opt"

    # lossless std From conversions: to -> [from]
    INT_FROM = {"i16": ["i8", "u8", "bool"], "i32": ["i8", "i16", "u8", "u16", "bool"],
                "i64": ["i8", "i16", "i32", "u8", "u16", "u32", "bool"], "u16": ["u8", "bool"],
                "u32": ["u8", "u16", "char", "bool"], "u64": ["u8", "u16", "u32", "bool"],
                "usize": ["u8", "u16", "bool"], "isize": ["i8", "i16", "u8", "bool"], "u8": ["bool"], "i8": ["bool"]}

    CONV_SRC = """#[derive(Debug)]
struct ErrA(u32);
#[derive(Debug)]
struct ErrB(u32);
impl From<ErrA> for ErrB {
    fn from(e: ErrA) -> ErrB {
        ErrB(e.0 ^ 1000)
    }
}
fn step(x: i32) -> Result<i32, ErrA> {
    if x % 3 == 0 { Err(ErrA(x as u32)) } else { Ok(x / 2 + 1) }
}
fn chain(x: i32) -> Result<i32, ErrB> {
    let a = step(x)?;
    let b = step(a)?;
    Ok(a ^ b)
}
fn conv_err(x: i32) -> u32 {
    match chain(x) {
        Ok(v) => v as u32,
        Err(ErrB(c)) => c,
    }
}
"""

    def conv_source(self):
        o = [self.CONV_SRC]
        for name in sorted(self.from_impls):
            ts, fields = self.p.structs[name]
            ft = fields[0][1]
            self.const_mode = True  # literals only
            rest = [self.lit_expr(t, Env(), None, False) if not isinstance(t, str) else self.lit(t, True) for _, t in fields[1:]]
            self.const_mode = False
            if ts:
                body = "%s(%s)" % (name, ", ".join(["x"] + rest))
            else:
                body = "%s { %s }" % (name, ", ".join(["%s: x" % fields[0][0]] + ["%s: %s" % (f, e) for (f, _), e in zip(fields[1:], rest)]))
            o.append("impl From<%s> for %s {\n    fn from(x: %s) -> %s {\n        %s\n    }\n}\n" % (
                self.p.rs(ft), name, self.p.rs(ft), name, body))
        return o

    def conv_int_expr(self, t, env, ctx, d):
        c = self.wpick([(2, "err"), (3 if t in self.INT_FROM else 0, "from"), (1, "default")])
        if c == "err":
            a, _ = self.expr("i32", env, ctx, d + 1, True)
            return "(conv_err(%s) as %s)" % (a, t), True
        if c == "from":
            src = self.pick(self.INT_FROM[t])
            a, ao = self.expr(src, env, ctx, d + 1, True)
            if self.chance(0.3):
                return "<%s as From<%s>>::from(%s)" % (t, src, a), ao
            return "%s::from(%s)" % (t, a), ao
        return "%s::default()" % t, False

    def conv_struct_expr(self, t, env, ctx, d):
        name = t[1]
        cs = []
        if name in self.from_impls:
            cs.append("from")
        if name in self.default_types:
            cs += ["default", "update"] if not self.p.structs[name][0] else ["default"]
        if not cs:
            return None
        c = self.pick(cs)
        if c == "from":
            a, ao = self.expr(self.from_impls[name], env, ctx, d + 1, True)
            return "%s::from(%s)" % (name, a), ao
        if c == "default":
            return "%s::default()" % name, False
        f, ft = self.pick(self.p.structs[name][1])
        a, ao = self.expr(ft, env, ctx, d + 1, True)
        return "%s { %s: %s, ..Default::default() }" % (name, f, a), ao

    def s_into(self, env, ctx, ind):
        """let v: S = x.into(); (and ints: let v: i64 = x.into();)"""
        pad = "    " * ind
        name = ctx.fresh()
        if self.from_impls and self.chance(0.6):
            sn = self.pick(sorted(self.from_impls))
            t, src = ("st", sn), self.from_impls[sn]
        else:
            tn = self.pick(sorted(self.INT_FROM))
            t, src = tn, self.pick(self.INT_FROM[tn])
        a, ao = self.expr(src, env, ctx, 1, True)
        env.add(Var(name, t, False, True))
        return ["%slet %s: %s = (%s).into();" % (pad, name, self.p.rs(t), a)]

    def value_derives(self, name, struct):
        ds = ["Clone", "Copy", "Debug"]
        if not (struct and name in self.eq_impl):
            ds.append("PartialEq")
            if name in self.eq_types and (self.eq or self.ord):
                ds.append("Eq")
        if self.ord and not (struct and name in self.ord_impl):
            ds.append("PartialOrd")
        if name in self.ord_types:
            ds.append("Ord")
        if name in self.default_types:
            ds.append("Default")
        return "#[derive(%s)]" % ", ".join(ds)

    def ord_source(self):
        o = ["use std::cmp::Ordering;", ""]
        for name in sorted(self.ord_impl):
            fa = [f for f, _ in self.p.structs[name][1]]
            # partial_cmp looks at the first field, the overriding lt at the last
            o.append("impl PartialOrd for %s {" % name)
            o.append("    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {")
            o.append("        self.%s.partial_cmp(&other.%s)" % (fa[0], fa[0]))
            o.append("    }")
            if len(fa) > 1:
                o.append("    fn lt(&self, other: &Self) -> bool {")
                o.append("        self.%s < other.%s" % (fa[-1], fa[-1]))
                o.append("    }")
            o.append("}")
            o.append("")
        for name in sorted(self.eq_cross):
            t = self.eq_cross[name]
            f = self.p.structs[name][1][0][0]
            o.append("impl PartialOrd<%s> for %s {" % (t, name))
            o.append("    fn partial_cmp(&self, other: &%s) -> Option<Ordering> {" % t)
            o.append("        self.%s.partial_cmp(other)" % f)
            o.append("    }")
            o.append("}")
            o.append("")
        o.append("fn largest<T: PartialOrd + Copy>(a: T, b: T) -> T {\n    if a > b { a } else { b }\n}\n")
        o.append("fn largest_of<T: PartialOrd + Copy>(xs: &[T]) -> T {\n    let mut m = xs[0];\n    for i in 1..xs.len() {\n"
                 "        if xs[i] > m {\n            m = xs[i];\n        }\n    }\n    m\n}\n")
        if self.m5:
            o.append("fn less<T: PartialOrd>(a: &T, b: &T) -> bool {\n    a < b\n}\n")
            o.append("fn order<T: Ord>(a: &T, b: &T) -> i32 {\n    match a.cmp(b) {\n        Ordering::Less => -1,\n"
                     "        Ordering::Equal => 0,\n        Ordering::Greater => 1,\n    }\n}\n")
            o.append("fn top<T: Ord + Copy>(a: T, b: T) -> T {\n    a.max(b)\n}\n")
        return o

    ORD_VALUE = ("tup", "arr", "st", "en", "opt", "res", "pair")

    def ord_expr(self, env, ctx, d):
        """A bool from the --ord shapes, or None."""
        vs = [v for v in env.vars() if not is_nc(v.ty) and (kind(v.ty) in self.ORD_VALUE or isinstance(v.ty, str))]
        if not vs:
            return None
        v = self.pick(vs)
        b, _ = self.expr(v.ty, env, ctx, d + 1, True)
        ordt = self.is_ord(v.ty)
        c = self.wpick([(4, "rel"), (3 if ordt else 0, "cmp"), (2, "pcmp"), (1 if ordt else 0, "then"),
                        (2 if self.m5 else 0, "generic"), (2 if v.ty[1:] and kind(v.ty) == "st" and v.ty[1] in self.eq_cross else 0, "cross")])
        if c == "cross":
            b, _ = self.expr(self.eq_cross[v.ty[1]], env, ctx, d + 1, True)
            return "(%s %s %s)" % (v.name, self.pick(["<", "<=", ">", ">="]), b)
        if c == "cmp":
            m = self.pick(["is_lt", "is_le", "is_gt", "is_ge", "is_eq", "is_ne"])
            if self.chance(0.3):
                return "%s.cmp(&%s).reverse().%s()" % (v.name, b, m)
            if self.chance(0.4):
                return "(%s.cmp(&%s) == Ordering::%s)" % (v.name, b, self.pick(["Less", "Equal", "Greater"]))
            return "%s.cmp(&%s).%s()" % (v.name, b, m)
        if c == "pcmp":
            if self.chance(0.3):
                return "%s.partial_cmp(&%s).is_none()" % (v.name, b)
            return "(%s.partial_cmp(&%s) %s Some(Ordering::%s))" % (v.name, b, self.pick(["==", "!="]),
                                                                    self.pick(["Less", "Equal", "Greater"]))
        if c == "then":
            b2, _ = self.expr(v.ty, env, ctx, d + 1, True)
            return "%s.cmp(&%s).then(%s.cmp(&%s)).%s()" % (v.name, b, v.name, b2, self.pick(["is_lt", "is_ge", "is_eq"]))
        if c == "generic":
            if ordt and self.chance(0.4):
                return "(order(&%s, &%s) %s 0)" % (v.name, b, self.pick(["==", "<", ">"]))
            return "less(&%s, &%s)" % (v.name, b)
        return "(%s %s %s)" % (v.name, self.pick(["<", "<=", ">", ">="]), b)

    def ord_scalar_expr(self, t, env, ctx, d):
        """max/min/clamp/std::cmp on an int, char or bool, or a match on a cmp; or None."""
        a, ao = self.expr(t, env, ctx, d + 1, True)
        b, bo = self.expr(t, env, ctx, d + 1, True)
        c = self.wpick([(3, "maxmin"), (2, "std"), (2 if is_int(t) else 0, "clamp"), (2 if is_int(t) else 0, "match"),
                        (1 if self.m5 else 0, "top"), (2, "largest")])
        if c == "largest":
            arrs = [v.name for v in env.vars() if kind(v.ty) == "arr" and v.ty[1] == t and v.ty[2] > 0]
            if arrs and self.chance(0.6):
                return "largest_of(&%s)" % self.pick(arrs), True
            return "largest(%s, %s)" % (a, b), ao or bo
        if c == "clamp":
            lo, hi = sorted([self.int_value(t), self.int_value(t)])
            return "(%s).clamp(%s, %s)" % (a, self.int_lit(t, lo), self.int_lit(t, hi)), ao
        if c == "match":
            x, _ = self.expr(t, env, ctx, d + 1, True)
            y, _ = self.expr(t, env, ctx, d + 1, True)
            return "(match (%s).cmp(&%s) { Ordering::Less => %s, Ordering::Equal => %s, Ordering::Greater => %s })" % (
                a, b, x, y, self.int_lit(t)), ao or bo
        if c == "std":
            return "std::cmp::%s(%s, %s)" % (self.pick(["max", "min"]), a, b), ao or bo
        if c == "top":
            return "top(%s, %s)" % (a, b), ao or bo
        return "(%s).%s(%s)" % (a, self.pick(["max", "min"]), b), ao or bo

    def is_eq(self, t):
        """t is Eq (decided types only: see pick_eq)."""
        if isinstance(t, str):
            return t not in ("f32", "f64")
        k = kind(t)
        if k in ("st", "en"):
            return t[1] in self.eq_types
        if k == "tup":
            return all(self.is_eq(x) for x in t[1:])
        if k in ("arr", "opt", "pair"):
            return self.is_eq(t[1])
        if k == "res":
            return self.is_eq(t[1]) and self.is_eq(t[2])
        return False

    def ne_split(self, t, under=False):
        """Comparing t reaches a hand-written ne (eq_source) through a tuple.

        rustc 1.97's (..) != calls each element's ne; rsc calls eq (on purpose: bug 18's
        fix, b6a8548, covers arrays, slices and Vecs only), and the hand impls' ne
        disagrees with eq on purpose. Avoided unless known_triggers."""
        if isinstance(t, str):
            return False
        k = kind(t)
        if k == "st":
            if under and t[1] in self.eq_impl and len(self.p.structs[t[1]][1]) > 1:
                return True
            return any(self.ne_split(ft) for _, ft in self.p.structs[t[1]][1])
        if k == "en":
            return any(self.ne_split(pt) for _, _, payload in self.p.enums[t[1]] for _, pt in payload)
        if k in ("arr", "hv"):
            return self.ne_split(t[1])
        if k == "tup":
            return any(self.ne_split(x, True) for x in t[1:])
        if k in ("opt", "pair", "hb"):
            return self.ne_split(t[1])
        if k == "res":
            return self.ne_split(t[1]) or self.ne_split(t[2])
        return False

    def eq_ok(self, t):
        return self.known_triggers or not self.ne_split(t)

    def eq_source(self):
        """The hand-written impls."""
        o = []
        for name in sorted(self.eq_impl):
            ts, fields = self.p.structs[name]
            fa = [f for f, _ in fields]
            # eq looks at the first fields, ne (overridden) at the last: rsc must call the right one
            eqf = fa[:max(1, len(fa) - 1)]
            o.append("impl PartialEq for %s {" % name)
            o.append("    fn eq(&self, other: &Self) -> bool {")
            o.append("        %s" % " && ".join("self.%s == other.%s" % (f, f) for f in eqf))
            o.append("    }")
            if len(fa) > 1:
                o.append("    fn ne(&self, other: &Self) -> bool {")
                o.append("        self.%s != other.%s" % (fa[-1], fa[-1]))
                o.append("    }")
            o.append("}")
            o.append("")
            if name in self.eq_types:
                o.append("impl Eq for %s {}" % name)
                o.append("")
        for name in sorted(self.eq_cross):
            t = self.eq_cross[name]
            f = self.p.structs[name][1][0][0]
            o.append("impl PartialEq<%s> for %s {" % (t, name))
            o.append("    fn eq(&self, other: &%s) -> bool {" % t)
            o.append("        self.%s == *other" % f)
            o.append("    }")
            o.append("}")
            o.append("")
        if self.m5:
            o.append("fn same<T: PartialEq>(a: &T, b: &T) -> bool {\n    a == b\n}\n")
            o.append("fn differ<T: Eq>(a: &T, b: &T) -> bool {\n    a != b\n}\n")
        return o

    def eq_expr(self, env, ctx, d):
        """An equality with the --eq shapes, or None."""
        c = self.wpick([(3, "cross"), (3, "generic" if self.m5 else "ufcs"), (2, "ufcs"), (3, "nc")])
        if c == "cross":
            vs = [v for v in env.vars() if kind(v.ty) == "st" and v.ty[1] in self.eq_cross]
            if vs:
                v = self.pick(vs)
                b, _ = self.expr(self.eq_cross[v.ty[1]], env, ctx, d + 1, True)
                return "(%s %s %s)" % (v.name, self.pick(["==", "!="]), b)
            return None
        if c == "nc":
            # (places only: `v == <temporary>` of a Vec/String is an open rsc bug)
            vs = [v for v in env.vars() if is_nc(v.ty) and (kind(v.ty) in HEAP or v.ty[1] in self.nc_eq)]
            if not vs:
                return None
            v = self.pick(vs)
            ps = [p for p, _ in self.places(env, v.ty, ctx)]
            p = self.pick(ps) if ps else v.name
            if kind(v.ty) in HEAP and self.m5 and self.chance(0.2):
                # T: PartialEq / T: Eq over Vec, Box and String
                f = "differ" if (v.ty == ("hs", "String") or not is_float(v.ty[1])) and self.chance(0.5) else "same"
                return "%s(&%s, &%s)" % (f, v.name, p)
            if v.ty == ("hs", "String") and self.chance(0.2):
                return "(&*%s %s %s)" % (v.name, self.pick(["==", "!="]), self.pick(self.STRS))  # Deref to str
            if kind(v.ty) in HEAP and self.chance(0.4):
                # against a temporary (or, for a String, a &str)
                p = self.pick(self.STRS) if v.ty == ("hs", "String") and self.chance(0.5) else self.nc_lit(v.ty, env, ctx)
            return "(%s %s %s)" % (v.name, self.pick(["==", "!="]), p)
        vs = [v for v in env.vars() if (kind(v.ty) in ("tup", "arr", "st", "en", "opt", "res", "pair") or v.ty in INTS)
              and self.eq_ok(v.ty)]
        if not vs:
            return None
        v = self.pick(vs)
        b, _ = self.expr(v.ty, env, ctx, d + 1, True)
        if c == "generic":
            f = "differ" if self.is_eq(v.ty) and self.chance(0.5) else "same"
            return "%s(&%s, &%s)" % (f, v.name, b)
        return "PartialEq::%s(&%s, &%s)" % (self.pick(["eq", "ne"]), v.name, b)

    def heap_tys(self, env, kinds):
        """The heap types of the locals and of their (or their referents') H fields."""
        out = set()
        for v in env.vars():
            t = v.ty[1] if kind(v.ty) in ("ref", "mut") and is_nc(v.ty[1]) else v.ty
            if kind(t) in kinds:
                out.add(t)
            if kind(t) == "h":
                out |= {ft for _, ft in self.p.ncs[t[1]][1] if kind(ft) in kinds}
        return sorted(out)

    def heap_scalar(self, t, env, ctx):
        """`v.len() as T`, `*b` (a Box<T>), or None."""
        hts = self.heap_tys(env, HEAP)
        cands = []
        for ht in hts:
            for p, _ in self.places(env, ht, ctx):
                q = "(%s)" % p if p.startswith("*") else p
                if kind(ht) == "hv" and ht[1] == t:
                    # Index: an element, guarded (or raw: a hazard)
                    ix = self.pick(["0", "%s.len() - 1" % q, "%s.len() / 2" % q])
                    if self.hazard and self.chance(self.hazard * 5):
                        cands.append("%s[%s]" % (q, ix))
                    else:
                        cands.append("(if %s.is_empty() { %s } else { %s[%s] })" % (q, self.lit(t), q, ix))
                if kind(ht) == "hv" and self.chance(0.3):
                    cands.append("((*%s).len() as %s)" % (q, t))  # Deref to the slice
                if kind(ht) in ("hv", "hs"):
                    cands.append("(%s.len() as %s)" % (q, t) if t != "usize" else "%s.len()" % q)
                elif ht[1] == t:
                    cands.append("(*%s)" % p if not p.startswith("*") else "(*(%s))" % p)
        return self.pick(cands) if cands else None

    def is_clone(self, t):
        return is_nc(t) and (kind(t) in HEAP or t[1] in self.clonable)

    def clone_expr(self, t, env, ctx):
        """`P.clone()` of a readable place of type t (or `dup(&P)`), or None."""
        if not self.is_clone(t):
            return None
        ps = [c for c, _ in self.places(env, t, ctx)]
        if not ps:
            return None
        p = self.pick(ps)
        if self.m5 and self.chance(0.25):
            return "dup(&%s)" % p
        return "(%s).clone()" % p if p.startswith("*") else "%s.clone()" % p

    def heap_ty(self):
        c = self.wpick([(2, "hs"), (2, "hv"), (1, "hb")])
        return ("hs", "String") if c == "hs" else (c, self.scalar_ty())

    def nc_ty(self):
        c = self.wpick([(4, "d"), (2, "od"), (2, "h"), (1, "m"), (4 if self.heap else 0, "heap")])
        if c == "heap":
            return self.heap_ty()
        if c == "h":
            hs = [n for n in self.p.ncs if self.p.ncs[n][0] == "h"]
            if hs:
                return ("h", self.pick(sorted(hs)))
        if c == "m" and self.p.ncenums:
            return ("m", self.pick(sorted(self.p.ncenums)))
        ds = sorted(n for n in self.p.ncs if self.p.ncs[n][0] == "d")
        return ("od" if c == "od" else "d", self.pick(ds))

    def emit_nc_types(self):
        o = []
        for name in sorted(self.p.ncs):
            k, fields, has_drop = self.p.ncs[name]
            ds = (["Clone"] if name in self.clonable and name not in self.clone_impl else []) + \
                (["PartialEq"] if name in self.nc_eq else [])
            if ds:
                o.append("#[derive(%s)]" % ", ".join(ds))
            o.append("struct %s {" % name)
            for f, t in fields:
                o.append("    %s: %s," % (f, self.p.rs(t)))
            o.append("}")
            o.append("")
            if name in self.clone_impl:
                o.append("impl Clone for %s {" % name)
                o.append("    fn clone(&self) -> Self {")
                if k == "d":
                    o.append('        println!("clone %s {}", self.id);' % name)
                    o.append("        %s { id: self.id + 1000, v: self.v }" % name)
                else:
                    o.append('        println!("clone %s");' % name)
                    o.append("        %s { %s }" % (name, ", ".join("%s: self.%s.clone()" % (f, f) for f, ft in fields)))
                o.append("    }")
                o.append("}")
                o.append("")
            if has_drop:
                scal = [f for f, t in fields if isinstance(t, str)]
                o.append("impl Drop for %s {" % name)
                o.append("    fn drop(&mut self) {")
                o.append('        println!("drop %s%s"%s);' % (name, " {}" * len(scal), "".join(", self.%s" % f for f in scal)))
                o.append("    }")
                o.append("}")
                o.append("")
        for name in sorted(self.p.ncenums):
            ds = (["Clone"] if name in self.clonable else []) + (["PartialEq"] if name in self.nc_eq else [])
            if ds:
                o.append("#[derive(%s)]" % ", ".join(ds))
            o.append("enum %s {" % name)
            for v, k, payload in self.p.ncenums[name]:
                if k == "unit":
                    o.append("    %s," % v)
                elif k == "tup":
                    o.append("    %s(%s)," % (v, ", ".join(self.p.rs(t) for _, t in payload)))
                else:
                    o.append("    %s { %s }," % (v, ", ".join("%s: %s" % (f, self.p.rs(t)) for f, t in payload)))
            o.append("}")
            o.append("")
        return o

    def nc_lit(self, t, env, ctx):
        """A constructor of a non-Copy type (its D parts get fresh ids: the drops say which)."""
        k = kind(t)
        if ctx is not None:
            ctx.budget[1] += ctx.mult
        if k == "d":
            self.did += 1
            vt = self.p.ncs[t[1]][1][1][1]
            return "%s { id: %d, v: %s }" % (t[1], self.did, self.expr(vt, env, ctx, 2, False)[0] if ctx else self.lit(vt, False))
        if k == "hs":
            c = self.r.randint(0, 3)
            if c == 0:
                return "String::new()"
            return ("String::from(%s)" if c == 1 else "%s.to_string()") % self.pick(self.STRS)
        if k == "hv":
            n = self.r.randint(0, 4)
            if n == 0:
                return "Vec::new()"
            if self.chance(0.3):
                return "vec![%s; %d]" % (self.expr(t[1], env, ctx, 2, True)[0] if ctx else self.lit(t[1]), self.r.randint(1, 6))
            return "vec![%s]" % ", ".join(self.expr(t[1], env, ctx, 2, True)[0] if ctx else self.lit(t[1]) for _ in range(n))
        if k == "hb":
            return "Box::new(%s)" % (self.expr(t[1], env, ctx, 2, True)[0] if ctx else self.lit(t[1]))
        if k == "od":
            if self.chance(0.3):
                return "None"
            return "Some(%s)" % self.nc_expr(("d", t[1]), env, ctx, 2)
        if k == "h":
            return "%s { %s }" % (t[1], ", ".join("%s: %s" % (f, self.expr(ft, env, ctx, 2, False)[0]) for f, ft in self.p.ncs[t[1]][1]))
        v, vk, payload = self.pick(self.p.ncenums[t[1]])
        if vk == "unit":
            return "%s::%s" % (t[1], v)
        if vk == "tup":
            return "%s::%s(%s)" % (t[1], v, ", ".join(self.expr(pt, env, ctx, 2, False)[0] for _, pt in payload))
        return "%s::%s { %s }" % (t[1], v, ", ".join("%s: %s" % (f, self.expr(pt, env, ctx, 2, False)[0]) for f, pt in payload))

    def movable(self, env, ctx, t):
        """Locals of type t that may be moved here: not in a loop deeper than their declaration."""
        if ctx.no_move:
            return []
        return [v for v in env.vars() if v.ty == t and v.loopdepth == env.loopdepth and v.name not in env.frozen]

    def nc_expr(self, t, env, ctx, d):
        c = self.wpick([(4, "lit"), (3, "move"), (2, "call"), (1 if d < 2 else 0, "if"),
                        (3 if self.clone else 0, "clone")])
        if c == "clone":
            r = self.clone_expr(t, env, ctx)
            if r:
                return r
        if c == "move":
            vs = self.movable(env, ctx, t)
            if vs:
                v = self.pick(vs)
                env.dead.add(v.name)
                return v.name
        if c == "call":
            r = self.call_expr(t, env, ctx, d)
            if r:
                return r
        if c == "if":
            cnd, _ = self.bool_expr(env, ctx, 2)
            a = self.nc_expr(t, env, ctx, d + 1)
            b = self.nc_expr(t, env, ctx, d + 1)
            return "if %s { %s } else { %s }" % (cnd, a, b)
        return self.nc_lit(t, env, ctx)

    def s_nc_let(self, env, ctx, ind):
        pad = "    " * ind
        t = self.nc_ty()
        e = self.nc_expr(t, env, ctx, 0)
        name = ctx.fresh()
        mut = self.chance(0.5)
        env.add(Var(name, t, mut, False))
        return ["%slet %s%s: %s = %s;" % (pad, "mut " if mut else "", name, self.p.rs(t), e)]

    def s_nc_use(self, env, ctx, ind):
        """A move, a reassignment (dropping the old value), or a match on a non-Copy local."""
        pad = "    " * ind
        nvs = [v for v in env.vars() if is_nc(v.ty)]
        c = self.wpick([(2, "drop"), (2, "rename"), (1, "let_"), (3, "assign"), (3, "match"),
                        (3 if self.heap else 0, "push"), (3 if self.heap else 0, "show"), (3 if self.heap else 0, "vset")])
        if c == "vset":
            # IndexMut on a Vec, DerefMut on a Box
            ps = [(p, t) for t in self.heap_tys(env, ("hv", "hb"))
                  for p, _ in self.places(env, t, ctx, mutable=True) if self._assignable(p, env)]
            if not ps:
                return None
            p, t = self.pick(ps)
            q = "(%s)" % p if p.startswith("*") else p
            # no moves on the right: `v[n / 2] = f(v)` moves v before indexing it (seed 11901137)
            ctx.no_move += 1
            try:
                e = self.expr(t[1], env, ctx, 2, True)[0]
            finally:
                ctx.no_move -= 1
            if kind(t) == "hb":
                return ["%s*%s = %s;" % (pad, q, e)]
            n = ctx.fresh("n")
            return ["%sif !%s.is_empty() {" % (pad, q), "%s    let %s = %s.len();" % (pad, n, q),
                    "%s    %s[%s / 2] = %s;" % (pad, q, n, e), "%s}" % pad]
        if c == "push":
            ps = [(p, t) for t in self.heap_tys(env, ("hv", "hs"))
                  for p, _ in self.places(env, t, ctx, mutable=True) if self._assignable(p, env)]
            if not ps:
                return None
            p, t = self.pick(ps)
            p = "(%s)" % p if p.startswith("*") else p
            if t == ("hs", "String"):
                return ["%s%s.push_str(%s);" % (pad, p, self.pick(self.STRS))]
            return ["%s%s.push(%s);" % (pad, p, self.expr(t[1], env, ctx, 2, True)[0])]
        if c == "show":
            ps = [p for t in self.heap_tys(env, HEAP) for p, _ in self.places(env, t, ctx)]
            if not ps:
                return None
            p = self.pick(ps)
            return ['%sprintln!("%s {:?}", %s);' % (pad, ctx.fn.name, p)]
        if c in ("drop", "rename"):
            vs = [v for v in self.movable(env, ctx, None) if False] or [v for v in nvs if v in self.movable(env, ctx, v.ty)]
            if not vs:
                return None
            v = self.pick(vs)
            env.dead.add(v.name)
            if c == "drop":
                return ["%sdrop(%s);" % (pad, v.name)]
            name = ctx.fresh()
            mut = self.chance(0.4)
            env.add(Var(name, v.ty, mut, False))
            return ["%slet %s%s: %s = %s;" % (pad, "mut " if mut else "", name, self.p.rs(v.ty), v.name)]
        if c == "let_" and nvs:
            # `let _ = x;` moves nothing
            return ["%slet _ = %s;" % (pad, self.pick(nvs).name)]
        if c == "assign":
            t = self.nc_ty()
            e = self.nc_expr(t, env, ctx, 0)  # first: what it moves can't be the place
            ps = [p for p, _ in self.places(env, t, ctx, mutable=True) if self._assignable(p, env)]
            if not ps:
                return None
            return ["%s%s = %s;" % (pad, self.pick(ps), e)]
        # match on Option<D> or M: by reference (the root is locked in the arms) or by value (a move)
        vs = [v for v in nvs if kind(v.ty) in ("od", "m")]
        if not vs:
            return None
        v = self.pick(vs)
        by_value = v in self.movable(env, ctx, v.ty) and self.chance(0.5)
        st = env.copy_state()
        if by_value:
            env.dead.add(v.name)
            scrut = v.name
        else:
            env.locked.add(v.name)
            scrut = "&" + v.name
        arms = []
        if kind(v.ty) == "od":
            alts = [("Some", ("d", v.ty[1])), ("None", None)]
            for name, bt in alts:
                if bt is None:
                    arms.append(("None", []))
                else:
                    b = ctx.fresh("p")
                    arms.append(("Some(%s)" % b, [Var(b, bt if by_value else ("ref", bt), False, False)]))
        else:
            for vn, vk, payload in self.p.ncenums[v.ty[1]]:
                if vk == "unit":
                    arms.append(("%s::%s" % (v.ty[1], vn), []))
                elif self.chance(0.2):
                    arms.append(("%s::%s %s" % (v.ty[1], vn, "(..)" if vk == "tup" else "{ .. }"), []))
                else:
                    bs, parts = [], []
                    for f, pt in payload:
                        b = ctx.fresh("p")
                        bs.append(Var(b, pt if by_value or not is_nc(pt) and False else ("ref", pt), False, False))
                        parts.append(b if vk == "tup" else "%s: %s" % (f, b))
                    if by_value:
                        for x in bs:
                            x.ty = x.ty[1] if kind(x.ty) == "ref" else x.ty
                    arms.append(("%s::%s%s" % (v.ty[1], vn, "(%s)" % ", ".join(parts) if vk == "tup" else " { %s }" % ", ".join(parts)), bs))
            if self.chance(0.3) and len(arms) > 1:
                arms = arms[:-1] + [("_", [])]
        lines = ["%smatch %s {" % (pad, scrut)]
        ctx.depth += 1
        for pat, bs in arms:
            env.push()
            for b in bs:
                env.add(b)
            body = self.block(env, ctx, self.r.randint(0, 2), ind + 2)
            env.pop()
            lines.append("%s    %s => {" % (pad, pat))
            lines += body
            lines.append("%s    }" % pad)
        ctx.depth -= 1
        lines.append("%s}" % pad)
        env.restore(st)
        return lines

    # -- M5: generics and traits ---------------------------------------
    M5_SRC = """#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair<T> {
    a: T,
    b: T,
}

impl<T: Copy> Pair<T> {
    fn new(a: T, b: T) -> Self {
        Pair { a, b }
    }
    fn get(&self, first: bool) -> T {
        if first { self.a } else { self.b }
    }
    fn flip(self) -> Pair<T> {
        Pair { a: self.b, b: self.a }
    }
}

fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}

fn first<T: Copy>(xs: &[T], d: T) -> T {
    if xs.is_empty() { d } else { xs[0] }
}

fn swap2<A: Copy, B: Copy>(p: (A, B)) -> (B, A) {
    (p.1, p.0)
}

fn apply<T, U>(f: fn(T) -> U, x: T) -> U {
    f(x)
}

trait Val {
    fn val(&self) -> i64;
    fn twice(&self) -> i64 {
        self.val() + self.val()
    }
}

impl Val for bool {
    fn val(&self) -> i64 {
        if *self { 1 } else { 0 }
    }
}

impl Val for char {
    fn val(&self) -> i64 {
        *self as i64
    }
}

impl<T: Val> Val for Pair<T> {
    fn val(&self) -> i64 {
        self.a.val() * 3 + self.b.val()
    }
}

impl<A: Val, B: Val> Val for (A, B) {
    fn val(&self) -> i64 {
        self.0.val() - self.1.val()
    }
}

impl<T: Val> Val for &T {
    fn val(&self) -> i64 {
        (**self).val() + 7
    }
}

fn total<T: Val>(xs: &[T]) -> i64 {
    let mut s = 0;
    for i in 0..xs.len() {
        s += xs[i].twice();
    }
    s
}

fn both<A: Val, B: Val>(a: &A, b: &B) -> i64 {
    a.val() + b.twice()
}

trait Make {
    fn make(n: u32) -> Self;
}

impl<T: Make + Copy> Make for Pair<T> {
    fn make(n: u32) -> Self {
        Pair { a: T::make(n), b: T::make(n + 1) }
    }
}

fn build<T: Make + Val>(n: u32) -> i64 {
    T::make(n).val() + T::make(n).twice()
}
"""

    def m5_source(self):
        pd = "Clone, Copy, Debug, PartialEq" + (", Eq" if self.eq or self.ord else "") + (", PartialOrd, Ord" if self.ord else "") + \
            (", Default" if self.conv else "")
        o = [self.M5_SRC.replace("#[derive(Clone, Copy, Debug, PartialEq)]\nstruct Pair", "#[derive(%s)]\nstruct Pair" % pd, 1)]
        if self.clone:
            o.append("fn dup<T: Clone>(x: &T) -> T {\n    x.clone()\n}\n")
        for t in INTS:
            o.append("impl Val for %s {\n    fn val(&self) -> i64 {\n        (*self as i64) & 0xffff_ffff\n    }\n}\n" % t)
            o.append("impl Make for %s {\n    fn make(n: u32) -> %s {\n        n as %s\n    }\n}\n" % (t, t, t))
        for name in sorted(self.val_structs):
            ts, fields = self.p.structs[name]
            terms = ["self.%s.val()" % f for f, ft in fields if self.has_val(ft)]
            o.append("impl Val for %s {\n    fn val(&self) -> i64 {\n        %s\n    }\n}\n" % (name, " + ".join(terms)))
        return o

    def has_val(self, t):
        k = kind(t)
        if is_int(t) or t in ("bool", "char"):
            return True
        if k in ("pair", "ref"):
            return self.has_val(t[1])
        if k == "tup":
            return len(t) == 3 and self.has_val(t[1]) and self.has_val(t[2])
        if k == "st":
            return t[1] in self.val_structs
        return False

    def has_make(self, t):
        return is_int(t) or kind(t) == "pair" and self.has_make(t[1])

    def m5_expr(self, t, env, ctx, d):
        """A generic call, a trait method or a generic method producing t, or None."""
        if is_nc(t) or kind(t) in ("ref", "mut", "sl", "msl"):
            return None
        vs = env.vars()
        opts = ["pick"]
        if t == "i64":
            opts += ["val", "val", "val", "total", "both", "build"]
        if kind(t) == "tup" and len(t) == 3:
            opts.append("swap")
        arrs = [v for v in vs if kind(v.ty) in ("arr", "sl", "msl") and v.ty[1] == t and (kind(v.ty) != "arr" or v.ty[2] > 0)]
        if arrs:
            opts.append("first")
        pairs = [v for v in vs if v.ty == ("pair", t)]
        if pairs:
            opts.append("get")
        if kind(t) == "pair" and any(v.ty == t for v in vs):
            opts.append("flip")
        fns = [f for f in self.callable() if f.ret == t and len(f.params) == 1 and not f.method_of and not getattr(f, "recursive", False)
               and not is_nc(f.params[0][1]) and kind(f.params[0][1]) not in ("ref", "mut", "sl", "msl")]
        if fns:
            opts.append("apply")
        if is_int(t):
            opts.append("make")
        c = self.pick(opts)
        ts = self.p.rs(t)
        if c == "pick":
            cnd, co = self.bool_expr(env, ctx, d + 1)
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, True)
            if self.chance(0.4):
                return "pick::<%s>(%s, %s, %s)" % (ts, cnd, a, b), co or ao or bo
            return "pick(%s, %s, %s)" % (cnd, a, b), co or ao or bo
        if c == "val":
            vv = [v for v in vs if self.has_val(v.ty)]
            if not vv:
                return None
            v = self.pick(vv)
            form = self.r.randint(0, 4)
            if form == 0:
                return "%s.val()" % v.name, v.opaque
            if form == 1:
                return "%s.twice()" % v.name, v.opaque
            if form == 2:
                return "Val::val(&%s)" % v.name, v.opaque
            if form == 3 and self.qpath:
                return "<%s as Val>::twice(&%s)" % (self.p.rs(v.ty), v.name), v.opaque
            return "(&%s).val()" % v.name, v.opaque
        if c == "total":
            vv = [v for v in vs if kind(v.ty) in ("arr", "sl", "msl") and self.has_val(v.ty[1])]
            if not vv:
                return None
            v = self.pick(vv)
            ctx.budget[0] += (v.ty[2] if kind(v.ty) == "arr" else 8) * ctx.mult
            return ("total(%s)" % v.name if kind(v.ty) == "sl" else "total(&%s[..])" % v.name), v.opaque
        if c == "both":
            vv = [v for v in vs if self.has_val(v.ty)]
            if not vv:
                return None
            a, b = self.pick(vv), self.pick(vv)
            return "both(&%s, &%s)" % (a.name, b.name), a.opaque or b.opaque
        if c == "build":
            u = self.pick(list(INTS))
            if self.chance(0.3):
                u = ("pair", u)
            x = self.opaque_operand("u32", env, ctx)
            n = "(%s %% 1000)" % x if x else str(self.r.randint(0, 999))
            return "build::<%s>(%s)" % (self.p.rs(u), n), bool(x)
        if c == "swap":
            e, op = self.expr(("tup", t[2], t[1]), env, ctx, d + 1, True)
            return "swap2(%s)" % e, op
        if c == "first":
            v = self.pick(arrs)
            dv, op = self.expr(t, env, ctx, d + 1, True)
            return ("first(%s, %s)" % (v.name, dv) if kind(v.ty) == "sl" else "first(&%s[..], %s)" % (v.name, dv)), v.opaque or op
        if c == "get":
            v = self.pick(pairs)
            cnd, _ = self.bool_expr(env, ctx, d + 1)
            return "%s.get(%s)" % (v.name, cnd), v.opaque
        if c == "flip":
            v = self.pick([v for v in vs if v.ty == t])
            return "%s.flip()" % v.name, v.opaque
        if c == "apply":
            f = self.pick(fns)
            ctx.budget[0] += f.cost * ctx.mult
            ctx.budget[1] += f.lines * ctx.mult
            a, op = self.expr(f.params[0][1], env, ctx, d + 1, True)
            return "apply(%s, %s)" % (f.name, a), True
        if c == "make":
            x = self.opaque_operand("u32", env, ctx)
            n = x if x else str(self.r.randint(0, 99999))
            return ("<%s as Make>::make(%s)" % (ts, n) if self.qpath and self.chance(0.5) else "%s::make(%s)" % (ts, n)), bool(x)
        return None

    # -- M6: closures ---------------------------------------------------
    M6_SRC = """struct Tk {
    id: u32,
}

impl Drop for Tk {
    fn drop(&mut self) {
        println!("drop tk {}", self.id);
    }
}

struct Tw {
    a: Tk,
    b: Tk,
    n: u32,
}

struct Holder<F> {
    f: F,
    n: u32,
}

impl<F> Holder<F> {
    fn run<A, R>(&self, a: A) -> R
    where
        F: Fn(A) -> R,
    {
        (self.f)(a)
    }
}

fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}

fn call1<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}

fn call2<A, B, R>(f: impl Fn(A, B) -> R, a: A, b: B) -> R {
    f(a, b)
}

fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}

fn call_mut<A: Copy, F: FnMut(A)>(mut f: F, a: A, n: u32) {
    for _ in 0..n {
        f(a);
    }
}

fn call_once<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}

fn once1<A, R>(f: impl FnOnce(A) -> R, a: A) -> R {
    f(a)
}

fn by_ref<R, F: Fn() -> R>(f: &F) -> R {
    f()
}

fn by_mut<F: FnMut()>(f: &mut F) {
    f()
}

fn on_ref<T, R, F: Fn(&T) -> R>(x: &T, f: F) -> R {
    f(x)
}

fn keep<A, R, F: Fn(A) -> R>(f: F) -> F {
    f
}

fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C, a: A) -> C {
    g(f(a))
}

fn fold_with<T: Copy, F: Fn(T, T) -> T>(xs: &[T], init: T, f: F) -> T {
    let mut acc = init;
    let mut step = |x: T| acc = f(acc, x);
    for i in 0..xs.len() {
        step(xs[i]);
    }
    acc
}
"""

    def m6_first(self, t):
        """An unannotated parameter is fine in a closure passed before the argument that fixes
        its type (rustc checks closure arguments last; so does rsc since dbc9cf6)."""
        return self.m6_concrete(t)

    def m6_concrete(self, t):
        """An argument of type t is typed without context (so an unannotated closure
        parameter of type t is known before its body is checked): no None, Err or Ok."""
        k = kind(t)
        if isinstance(t, str):
            return True
        if k in ("st", "en"):
            return True
        if k in ("arr", "pair"):
            return isinstance(t[1], str)
        if k == "tup":
            return all(isinstance(x, str) for x in t[1:])
        return False

    def m6_lock_move(self, env):
        """A move closure's body: lock what it can't copy in (non-Copy values, &mut)."""
        for v in env.vars():
            if is_nc(v.ty) or kind(v.ty) in ("mut", "msl") or v.name == "self" and kind(v.ty) != "st":
                env.locked.add(v.name)

    def m6_body(self, t, env, ctx, d, params, move=False, mult=1, lock=(), ret=True, focus=0.35):
        """A closure body of type t over params [(name, ty)]: (code, opaque). Nothing in it
        moves; a move closure sees only what it can copy in."""
        st = env.copy_state()
        env.push()
        m = ctx.mult
        ctx.mult *= mult
        ctx.no_move += 1
        try:
            if move:
                self.m6_lock_move(env)
            env.locked |= set(lock)
            if params and self.chance(focus):
                # only the parameters (and the globals): no captures
                gl = set(v.name for v in self.globals)
                env.locked |= set(v.name for v in env.vars() if v.name not in gl)
            for pn, pt in params:
                env.add(Var(pn, pt, False, True))
            e, op = self.expr(t, env, ctx, d, True)
            if ret and (not self.m6_concrete(t) or self.chance(0.15)):
                # (None, Err(..): the closure's return type must be written)
                e = "-> %s { %s }" % (self.p.rs(t), e)
            return e, op
        finally:
            ctx.no_move -= 1
            ctx.mult = m
            env.pop()
            env.restore(st)

    def m6_ptys(self, t):
        """A closure parameter type: often t itself."""
        return t if self.chance(0.4) else self.value_ty(1)

    def m6_fn_items(self, t, nparams):
        """The program's fns returning t with nparams value parameters (fn items as closures)."""
        out = []
        for f in self.callable():
            if f.ret != t or len(f.params) != nparams or getattr(f, "recursive", False):
                continue
            if any(is_nc(pt) or kind(pt) in ("ref", "mut", "sl", "msl") for _, pt in f.params):
                continue
            if f.method_of and f.self_kind != "self":
                continue
            out.append(f)
        return out

    def m6_fn_path(self, f):
        return "%s::%s" % (f.method_of, f.name) if f.method_of else f.name

    def m6_expr(self, t, env, ctx, d):
        """A closure (or fn item) through a generic fn or called in place, producing t, or None."""
        if is_nc(t) or kind(t) in ("ref", "mut", "sl", "msl"):
            return None
        ctx.no_move += 1
        try:
            r = self._m6_expr(t, env, ctx, d)
        finally:
            ctx.no_move -= 1
        if r and r[0].startswith(self.M6_OUTPUT) and self.chance(0.3):
            # R of `F: Fn(A) -> R` bound to a typed local (and open otherwise, for `as` and {:x})
            v = ctx.fresh("r")
            return "{ let %s: %s = %s; %s }" % (v, self.p.rs(t), r[0], v), r[1]
        return r

    M6_OUTPUT = ("(Holder", "call1(f", "call2(f", "once1(f", "call1((", "call2((", "once1((", "call1(S", "call2(S",
                 "once1(S", "by_ref(")

    def _m6_expr(self, t, env, ctx, d):
        ts = self.p.rs(t)
        opts = [(4, "call1"), (2, "iife"), (2, "call0"), (2, "call2"), (2, "twice"), (2, "fnitem"),
                (2, "onref"), (2, "once"), (1, "compose"), (1, "holder"), (1, "keep"), (1, "byref")]
        if any(kind(v.ty) == "arr" and v.ty[1] == t and 0 < v.ty[2] <= 64 for v in env.vars()):
            opts.append((2, "fold"))
        c = self.wpick(opts)
        if c == "call1":
            a = self.m6_ptys(t)
            p = ctx.fresh("c")
            arg, _ = self.expr(a, env, ctx, d + 1, True)
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, a)])
            ann = not self.m6_first(a) or self.chance(0.4)
            return "call1(|%s| %s, %s)" % ("%s: %s" % (p, self.p.rs(a)) if ann else p, body, arg), True
        if c == "iife":
            a = self.m6_ptys(t)
            p = ctx.fresh("c")
            arg, _ = self.expr(a, env, ctx, d + 1, True)
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, a)])
            if self.chance(0.5) and not body.startswith("->"):
                return "(|%s: %s| -> %s { %s })(%s)" % (p, self.p.rs(a), ts, body, arg), True
            return "(|%s: %s| %s)(%s)" % (p, self.p.rs(a), body, arg), True
        if c == "call0":
            mv = self.chance(0.4)
            body, _ = self.m6_body(t, env, ctx, d + 1, [], move=mv)
            return "call0(%s|| %s)" % ("move " if mv else "", body), True
        if c == "call2":
            a, b = self.m6_ptys(t), self.value_ty(1)
            p, q = ctx.fresh("c"), ctx.fresh("c")
            x, _ = self.expr(a, env, ctx, d + 1, True)
            y, _ = self.expr(b, env, ctx, d + 1, True)
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, a), (q, b)])
            if self.m6_first(a) and self.m6_first(b) and self.chance(0.6):
                return "call2(|%s, %s| %s, %s, %s)" % (p, q, body, x, y), True
            return "call2(|%s: %s, %s: %s| %s, %s, %s)" % (p, self.p.rs(a), q, self.p.rs(b), body, x, y), True
        if c == "twice":
            p = ctx.fresh("c")
            x, _ = self.expr(t, env, ctx, d + 1, True)
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, t)], mult=2)
            ann = not self.m6_first(t) or self.chance(0.4)
            return "twice(|%s| %s, %s)" % ("%s: %s" % (p, ts) if ann else p, body, x), True
        if c == "fnitem":
            n = self.pick([1, 1, 2])
            fs = self.m6_fn_items(t, n)
            if not fs:
                return None
            f = self.pick(fs)
            ctx.budget[0] += f.cost * ctx.mult
            ctx.budget[1] += f.lines * ctx.mult
            args = [self.expr(pt, env, ctx, d + 1, True)[0] for _, pt in f.params]
            path = self.m6_fn_path(f)
            if self.chance(0.4):
                path = "(%s as fn(%s) -> %s)" % (path, ", ".join(self.p.rs(pt) for _, pt in f.params), ts)
            if n == 2:
                return "call2(%s, %s, %s)" % (path, args[0], args[1]), True
            return self.pick(["call1(%s, %s)", "once1(%s, %s)"]) % (path, args[0]), True
        if c == "onref":
            a = self.m6_ptys(t)
            p = ctx.fresh("c")
            ps = [c2 for c2, _ in self.places(env, a, ctx) if not c2.startswith("*")]
            x = self.pick(ps) if ps and self.chance(0.7) else "(%s)" % self.expr(a, env, ctx, d + 1, True)[0]
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, ("ref", a))])
            ann = not self.m6_concrete(a) or self.chance(0.3)
            return "on_ref(&%s, |%s| %s)" % (x, "%s: &%s" % (p, self.p.rs(a)) if ann else p, body), True
        if c == "once":
            mv = self.chance(0.6)
            if self.chance(0.5):
                body, _ = self.m6_body(t, env, ctx, d + 1, [], move=mv)
                return "call_once(%s|| %s)" % ("move " if mv else "", body), True
            a = self.m6_ptys(t)
            p = ctx.fresh("c")
            x, _ = self.expr(a, env, ctx, d + 1, True)
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, a)], move=mv)
            ann = not self.m6_first(a) or self.chance(0.4)
            return "once1(%s|%s| %s, %s)" % ("move " if mv else "", "%s: %s" % (p, self.p.rs(a)) if ann else p, body, x), True
        if c == "compose":
            a, b = self.m6_ptys(t), self.value_ty(1)
            p, q = ctx.fresh("c"), ctx.fresh("c")
            x, _ = self.expr(a, env, ctx, d + 1, True)
            fb, _ = self.m6_body(b, env, ctx, d + 1, [(p, a)])
            gb, _ = self.m6_body(t, env, ctx, d + 1, [(q, b)])
            # g's parameter is f's output, known once f is checked
            pa = "%s: %s" % (p, self.p.rs(a)) if not self.m6_first(a) or self.chance(0.4) else p
            qa = "%s: %s" % (q, self.p.rs(b)) if self.chance(0.3) else q
            if not self.m6_concrete(b):
                qa = "%s: %s" % (q, self.p.rs(b))
                pa = "%s: %s" % (p, self.p.rs(a))
            return "compose(|%s| %s, |%s| %s, %s)" % (pa, fb, qa, gb, x), True
        if c == "holder":
            a = self.m6_ptys(t)
            p = ctx.fresh("c")
            x, _ = self.expr(a, env, ctx, d + 1, True)
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, a)])
            return "(Holder { f: |%s: %s| %s, n: %du32 }).run(%s)" % (p, self.p.rs(a), body, self.r.randint(0, 99), x), True
        if c == "keep":
            # a generic call's result called in place
            a = self.m6_ptys(t)
            p = ctx.fresh("c")
            x, _ = self.expr(a, env, ctx, d + 1, True)
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, a)])
            return "keep(|%s: %s| %s)(%s)" % (p, self.p.rs(a), body, x), True
        if c == "byref":
            body, _ = self.m6_body(t, env, ctx, d + 1, [])
            return "by_ref(&|| %s)" % body, True
        if c == "fold":
            arrs = [v for v in env.vars() if kind(v.ty) == "arr" and v.ty[1] == t and 0 < v.ty[2] <= 64]
            v = self.pick(arrs)
            p, q = ctx.fresh("c"), ctx.fresh("c")
            init, _ = self.expr(t, env, ctx, d + 1, True)
            body, _ = self.m6_body(t, env, ctx, d + 1, [(p, t), (q, t)], mult=v.ty[2])
            ann = not self.m6_concrete(t) or self.chance(0.3)
            ps = "%s: %s, %s: %s" % (p, ts, q, ts) if ann else "%s, %s" % (p, q)
            return "fold_with(&%s, %s, |%s| %s)" % (v.name if self.chance(0.5) else v.name + "[..]", init, ps, body), True
        return None

    def m6_say(self, ctx, n=1):
        """Output budget for n printed lines here; False when there is no room."""
        if ctx.budget[1] + n * ctx.mult > self.line_cap:
            return False
        ctx.budget[1] += n * ctx.mult
        ctx.fn.lines += n * ctx.mult
        return True

    def s_m6(self, env, ctx, ind):
        """A closure statement in a block of its own: FnMut accumulators, disjoint field
        captures, move captures of Drop values (drop order, FnOnce, a conditional move),
        nested closures and closures returning closures, a closure in a generic struct,
        Copy closures, and a move of one of the program's Drop locals into a closure."""
        c = self.wpick([(4, "acc"), (3, "disjoint"), (3, "tkdrop"), (2, "tw"), (2, "nest"), (2, "mk"),
                        (2, "holder"), (2, "copy"), (2, "printmut"), (2 if self.drop else 0, "movenc")])
        pad = "    " * ind
        env.push()
        st = env.copy_state()
        # a closure that borrows a Drop local lives while these statements build more
        # expressions: no moves in them (seeds 21801172, 28302674, 30203024: E0505)
        nm = c in ("acc", "disjoint", "nest", "mk", "holder", "copy", "printmut")
        ctx.no_move += nm
        try:
            body = getattr(self, "m6_" + c)(env, ctx, pad + "    ")
        finally:
            ctx.no_move -= nm
            env.restore(st)
            env.pop()
        if not body:
            return None
        return [pad + "{"] + body + [pad + "}"]

    def m6_acc(self, env, ctx, pad):
        """FnMut: a closure assigning a local it captures by unique borrow, called directly,
        by value or through &mut in a generic, or inline in call_mut."""
        if not self.m6_say(ctx):
            return None
        fname = ctx.fn.name
        t = self.value_ty()
        a = ctx.fresh("a")
        init, op = self.expr(t, env, ctx, 1, True)
        out = ["%slet mut %s: %s = %s;" % (pad, a, self.p.rs(t), init)]
        acc = Var(a, t, True, op)
        env.add(acc)
        k = self.r.randint(1, 3)
        np = self.pick([0, 1, 1])
        pt = self.m6_ptys(t)
        p = ctx.fresh("c")
        params = [(p, pt)] if np else []
        body, _ = self.m6_body(t, env, ctx, 2, params, mult=k, ret=False)
        # the calls' arguments can't mention the accumulator: the closure holds it; nor move
        # a Drop local the closure borrows (seed 28302674: E0505)
        env.locked.add(a)
        ctx.no_move += 1
        how = self.pick(["direct", "value", "mutref", "inline"])
        cl = ctx.fresh("cl")
        if how == "inline" and np:
            x, _ = self.expr(pt, env, ctx, 2, True)
            ps = p if self.m6_first(pt) and self.chance(0.6) else "%s: %s" % (p, self.p.rs(pt))
            out.append("%scall_mut(|%s| %s = %s, %s, %d);" % (pad, ps, a, body, x, k))
        else:
            ps = "%s: %s" % (p, self.p.rs(pt)) if np else ""
            if self.chance(0.5):
                out.append("%slet mut %s = |%s| { %s = %s; };" % (pad, cl, ps, a, body))
            else:
                out.append("%slet mut %s = |%s| %s = %s;" % (pad, cl, ps, a, body))
            if how == "direct" or not np and how != "mutref":
                for _ in range(k):
                    x = self.expr(pt, env, ctx, 2, True)[0] if np else ""
                    out.append("%s%s(%s);" % (pad, cl, x))
            elif not np:
                for _ in range(k):
                    out.append("%sby_mut(&mut %s);" % (pad, cl))
            else:
                x, _ = self.expr(pt, env, ctx, 2, True)
                out.append("%scall_mut(%s%s, %s, %d);" % (pad, "&mut " if how == "mutref" else "", cl, x, k))
        ctx.no_move -= 1
        env.locked.discard(a)
        out.append('%sprintln!("%s acc {:?}", %s);' % (pad, fname, a))
        return out

    def m6_disjoint(self, env, ctx, pad):
        """Disjoint field captures: the closure assigns s.fi, s.fj is read and written while
        it lives."""
        ss = [s for s in sorted(self.p.structs) if len(self.p.structs[s][1]) >= 2]
        if not ss or not self.m6_say(ctx):
            return None
        fname = ctx.fn.name
        sname = self.pick(ss)
        fields = self.p.structs[sname][1]
        (fi, ti), (fj, tj) = self.r.sample(fields, 2)
        s = ctx.fresh("s")
        out = ["%slet mut %s: %s = %s;" % (pad, s, sname, self.lit_expr(("st", sname), env, ctx, True))]
        env.add(Var(s, ("st", sname), True, False))
        k = self.r.randint(1, 3)
        cl = ctx.fresh("cl")
        pfi = Var("%s.%s" % (s, fi), ti, False, False)
        env.push()
        env.add(pfi)
        body, _ = self.m6_body(ti, env, ctx, 2, [], mult=k, lock=[s], ret=False)
        env.pop()
        out.append("%slet mut %s = || %s.%s = %s;" % (pad, cl, s, fi, body))
        env.locked.add(s)
        r = ctx.fresh("r")
        out.append("%slet %s: %s = %s.%s;" % (pad, r, self.p.rs(tj), s, fj))
        for i in range(k):
            out.append("%s%s();" % (pad, cl) if self.chance(0.6) else "%sby_mut(&mut %s);" % (pad, cl))
            if i == 0 and self.chance(0.6):
                out.append("%s%s.%s = %s;" % (pad, s, fj, self.expr(tj, env, ctx, 2, True)[0]))
        env.locked.discard(s)
        out.append('%sprintln!("%s dj {:?} {:?}", %s, %s);' % (pad, fname, s, r))
        return out

    def m6_tk(self):
        self.tkid += 1
        return self.tkid

    def m6_tk_lit(self):
        return "Tk { id: %d }" % self.m6_tk()

    def m6_tkcl(self, env, ctx, pad, a, b):
        """A closure over the Tk locals a and b: (code, kind 'fn'|'once', returns 'u32'|'tk')."""
        u = "u32"
        c = self.r.randint(0, 5)
        body = self.m6_body(u, env, ctx, 2, [], move=c == 0, ret=False)[0]
        x, y = (a, b) if self.chance(0.5) else (b, a)
        if c == 0:
            # Fn: owns both (captured in the order the body names them)
            return "move || %s.id * 2 + %s.id + (%s) %% 7" % (x, y, body), "fn", u
        if c == 1:
            # FnOnce without move: x by value (a drop in the body), y by reference
            return "|| { drop(%s); %s.id + (%s) %% 7 }" % (x, y, body), "once", u
        if c == 2:
            return "move || { let t = %s; t.id + %s.id }" % (x, y), "once", u
        if c == 3:
            return "move || %s" % x, "once", "tk"
        if c == 4:
            # Fn by reference: both still live after
            return "|| %s.id + %s.id" % (x, y), "fn", u
        return "move || { println!(\"in {}\", %s.id); %s.id }" % (y, x), "fn", u

    def m6_tkdrop(self, env, ctx, pad):
        """Drop order: Tk locals captured by move or reference, the closure called directly,
        through call_once, by_ref or call0(&c), moved to another local, dropped by drop(),
        or consumed only on one branch (its drop flag)."""
        if not self.m6_say(ctx, 6):
            return None
        fname = ctx.fn.name
        a, b = ctx.fresh("t"), ctx.fresh("t")
        out = ["%slet %s = %s;" % (pad, a, self.m6_tk_lit()), "%slet %s = %s;" % (pad, b, self.m6_tk_lit())]
        code, kd, rt = self.m6_tkcl(env, ctx, pad, a, b)
        cl = ctx.fresh("cl")
        out.append("%slet %s = %s;" % (pad, cl, code))
        show = (lambda e: "%slet %s = %s;" % (pad, ctx.fresh("q"), e) if rt == "tk" else
                '%sprintln!("%s tk {}", %s);' % (pad, fname, e))
        how = self.r.randint(0, 5 if kd == "fn" else 3)
        if how == 0:
            out.append(show("%s()" % cl))
        elif how == 1:
            out.append(show("call_once(%s)" % cl))
        elif how == 2:
            cnd, _ = self.bool_expr(env, ctx, 2)
            out.append("%sif %s {" % (pad, cnd))
            out.append("    " + show("call_once(%s)" % cl))
            out.append("%s}" % pad)
        elif how == 3:
            m = ctx.fresh("cl")
            out.append("%slet %s = %s;" % (pad, m, cl))
            if self.chance(0.5):
                out.append("%sdrop(%s);" % (pad, m))
            else:
                out.append(show("%s()" % m))
        elif how == 4:
            out.append(show("%s() + by_ref(&%s)" % (cl, cl)))
        else:
            out.append(show("call0(&%s)" % cl))
            if self.chance(0.5):
                out.append("%sdrop(%s);" % (pad, cl))
        out.append('%sprintln!("%s tk end");' % (pad, fname))
        return out

    def m6_tw(self, env, ctx, pad):
        """A move closure naming w.a.id and w.n captures w.a whole (Tk is Drop) and copies
        w.n; w.b stays usable, and the drops come apart."""
        if not self.m6_say(ctx, 5):
            return None
        fname = ctx.fn.name
        w = ctx.fresh("w")
        n, _ = self.expr("u32", env, ctx, 2, True)
        out = ["%slet %s = Tw { a: %s, b: %s, n: %s };" % (pad, w, self.m6_tk_lit(), self.m6_tk_lit(), n)]
        x, y = self.pick([("a", "b"), ("b", "a")])
        cl = ctx.fresh("cl")
        mv = self.chance(0.7)
        out.append("%slet %s = %s|| (%s.%s.id, %s.n);" % (pad, cl, "move " if mv else "", w, x, w))
        out.append('%sprintln!("%s tw {:?} {}", %s(), %s.%s.id);' % (pad, fname, cl, w, y))
        c = self.r.randint(0, 2)
        if c == 0:
            out.append("%sdrop(%s);" % (pad, cl))
        elif c == 1:
            out.append('%sprintln!("%s tw {:?}", call_once(%s));' % (pad, fname, cl))
        out.append('%sprintln!("%s tw end {}", %s.%s.id);' % (pad, fname, w, y))
        return out

    def m6_nest(self, env, ctx, pad):
        """A closure defining and calling an inner closure that captures its parameter."""
        if not self.m6_say(ctx):
            return None
        fname = ctx.fn.name
        t, a, b = self.value_ty(), self.value_ty(1), self.value_ty(1)
        p, q = ctx.fresh("c"), ctx.fresh("c")
        ic = ctx.fresh("cl")
        imv = self.chance(0.3)
        inner, _ = self.m6_body(t, env, ctx, 2, [(p, a), (q, b)], move=imv)
        env.push()
        env.add(Var(p, a, False, True))
        arg, _ = self.m6_body(b, env, ctx, 2, [], ret=False)
        env.pop()
        cl = ctx.fresh("cl")
        out = ["%slet %s = |%s: %s| -> %s {" % (pad, cl, p, self.p.rs(a), self.p.rs(t)),
               "%s    let %s = %s|%s: %s| %s;" % (pad, ic, "move " if imv else "", q, self.p.rs(b), inner),
               "%s    %s(%s)" % (pad, ic, arg),
               "%s};" % pad]
        x, _ = self.expr(a, env, ctx, 2, True)
        out.append('%sprintln!("%s nest {:?}", %s(%s));' % (pad, fname, cl, x))
        return out

    def m6_mk(self, env, ctx, pad):
        """A closure returning a move closure, its result kept, called, and called in place."""
        if not self.m6_say(ctx, 2):
            return None
        fname = ctx.fn.name
        t, a, b = self.value_ty(), self.value_ty(1), self.value_ty(1)
        p, q = ctx.fresh("c"), ctx.fresh("c")
        body, _ = self.m6_body(t, env, ctx, 2, [(p, a), (q, b)], move=True, mult=3)
        mk, g = ctx.fresh("cl"), ctx.fresh("cl")
        out = ["%slet %s = |%s: %s| move |%s: %s| %s;" % (pad, mk, p, self.p.rs(a), q, self.p.rs(b), body)]
        out.append("%slet %s = %s(%s);" % (pad, g, mk, self.expr(a, env, ctx, 2, True)[0]))
        out.append('%sprintln!("%s mk {:?}", %s(%s));' % (pad, fname, g, self.expr(b, env, ctx, 2, True)[0]))
        y = self.expr(a, env, ctx, 2, True)[0]
        z1, z2 = self.expr(b, env, ctx, 2, True)[0], self.expr(b, env, ctx, 2, True)[0]
        if self.chance(0.5):
            h = ctx.fresh("cl")
            out.append("%slet %s = keep(%s);" % (pad, h, g))
            g = h
        out.append('%sprintln!("%s mk {:?} {:?}", %s(%s), %s(%s)(%s));' % (pad, fname, g, z1, mk, y, z2))
        return out

    def m6_holder(self, env, ctx, pad):
        """A closure in a generic struct's field, called through a method with a where
        clause and directly as (h.f)(x)."""
        if not self.m6_say(ctx):
            return None
        fname = ctx.fn.name
        t, a = self.value_ty(), self.value_ty(1)
        p = ctx.fresh("c")
        mv = self.chance(0.4)
        body, _ = self.m6_body(t, env, ctx, 2, [(p, a)], move=mv, mult=2)
        h = ctx.fresh("h")
        out = ["%slet %s = Holder { f: %s|%s: %s| %s, n: %du32 };" % (pad, h, "move " if mv else "", p, self.p.rs(a), body,
                                                                     self.r.randint(0, 99))]
        # the closure may borrow a Drop local: no moves while it lives (seed 21801172: E0505)
        ctx.no_move += 1
        x, y = self.expr(a, env, ctx, 2, True)[0], self.expr(a, env, ctx, 2, True)[0]
        ctx.no_move -= 1
        run = "%s.run(%s)" % (h, x)
        if self.chance(0.3):
            v = ctx.fresh("r")
            out.append("%slet %s: %s = %s;" % (pad, v, self.p.rs(t), run))
            run = v
        out.append('%sprintln!("%s holder {:?} {:?} {}", %s, (%s.f)(%s), %s.n);' % (pad, fname, run, h, y, h))
        return out

    def m6_copy(self, env, ctx, pad):
        """A closure that is Copy (shared or copied captures only), copied and both called."""
        if not self.m6_say(ctx):
            return None
        fname = ctx.fn.name
        t, a = self.value_ty(), self.value_ty(1)
        p = ctx.fresh("c")
        mv = self.chance(0.5)
        body, _ = self.m6_body(t, env, ctx, 2, [(p, a)], move=mv, mult=2)
        k1, k2 = ctx.fresh("cl"), ctx.fresh("cl")
        out = ["%slet %s = %s|%s: %s| %s;" % (pad, k1, "move " if mv else "", p, self.p.rs(a), body),
               "%slet %s = %s;" % (pad, k2, k1)]
        ctx.no_move += 1  # (as m6_holder's)
        x, y = self.expr(a, env, ctx, 2, True)[0], self.expr(a, env, ctx, 2, True)[0]
        ctx.no_move -= 1
        out.append('%sprintln!("%s copy {:?} {:?}", %s(%s), %s(%s));' % (pad, fname, k2, x, k1, y))
        return out

    def m6_printmut(self, env, ctx, pad):
        """Side effects in order: a printing closure called n times through call_mut."""
        k = self.r.randint(1, 3)
        if not self.m6_say(ctx, k):
            return None
        fname = ctx.fn.name
        t, a = self.value_ty(), self.value_ty(1)
        p = ctx.fresh("c")
        body, _ = self.m6_body(t, env, ctx, 2, [(p, a)], mult=k, ret=False)
        x, _ = self.expr(a, env, ctx, 2, True)
        ps = p if self.m6_first(a) and self.chance(0.6) else "%s: %s" % (p, self.p.rs(a))
        if not self.m6_concrete(t):
            return ['%scall_mut(|%s| { let x: %s = %s; println!("%s pm {:?}", x); }, %s, %d);' % (
                pad, ps, self.p.rs(t), body, fname, x, k)]
        return ['%scall_mut(|%s| println!("%s pm {:?}", %s), %s, %d);' % (pad, ps, fname, body, x, k)]

    def m6_movenc(self, env, ctx, pad):
        """One of the program's Drop locals moved into a closure (it drops with the closure)."""
        vs = [v for v in env.vars() if is_nc(v.ty) and v.name not in env.frozen and v.loopdepth == env.loopdepth
              and not ctx.no_move]
        if not vs or not self.m6_say(ctx, 2):
            return None
        fname = ctx.fn.name
        v = self.pick(vs)
        t = self.value_ty(1)
        body, _ = self.m6_body(t, env, ctx, 2, [], move=True, mult=2, ret=False)
        cl = ctx.fresh("cl")
        out = ["%slet %s = move || -> %s { let _r = &%s; %s };" % (pad, cl, self.p.rs(t), v.name, body)]
        env.dead.add(v.name)
        out.append('%sprintln!("%s mv {:?}", %s());' % (pad, fname, cl))
        c = self.r.randint(0, 2)
        if c == 0:
            out.append("%sdrop(%s);" % (pad, cl))
        elif c == 1:
            out.append('%sprintln!("%s mv {:?}", call_once(%s));' % (pad, fname, cl))
        out.append('%sprintln!("%s mv end");' % (pad, fname))
        return out

    # -- M7: iterators, sorts, HashMap ----------------------------------
    # An iterator under construction: code, its Item (('v', E) a value, ('r', E) &E,
    # ('m', E) &mut E; E an integer type), whether it is DoubleEnded and ExactSize in rustc
    # AND in std-lite (G10: not Copied/Cloned; G19: not FilterMap), and a bound on its length.
    M7_INTS = ("i32", "u32", "u8", "u16", "i64", "u64", "usize", "i16", "i8")
    M7_EXACT = ("i32", "u32", "u8", "u16", "usize", "i16", "i8")  # Range<T>: ExactSizeIterator

    class It:
        def __init__(self, code, item, de, exact, n):
            self.code, self.item, self.de, self.exact, self.n = code, item, de, exact, n
            self.own = False  # an iter() of the statement's own array or Vec: iter_mut() works too
            self.direct = False  # a source (or its peekable()): rsc types a closure parameter on it

    def m7_ty(self):
        return self.wpick([(4, "i32"), (3, "u32"), (2, "u8"), (2, "u16"), (2, "i64"), (2, "u64"), (2, "usize"),
                           (1, "i16"), (1, "i8")])

    def m7_lit(self, t, small=False):
        if small or self.chance(0.6):
            lo = max(imin(t), -50) if signed(t) else 0
            return self.int_lit(t, self.r.randint(lo, min(imax(t), 60)))
        return self.int_lit(t)

    def m7_vec(self, t, env, ctx, out, pad, n=None):
        """A fresh `let mut vN: Vec<t> = vec![..];` (elements: expressions); its name and length."""
        n = self.r.randint(0, 8) if n is None else n
        v = ctx.fresh("w")
        es = [self.m7_lit(t) if self.chance(0.6) else self.expr(t, env, ctx, 2, True)[0] for _ in range(n)]
        if n and self.chance(0.2):
            out.append("%slet mut %s: Vec<%s> = Vec::from([%s]);" % (pad, v, t, ", ".join(es)))
        else:
            out.append("%slet mut %s: Vec<%s> = vec![%s];" % (pad, v, t, ", ".join(es)))
        return v, n

    def m7_source(self, env, ctx, out, pad, t=None, item=None):
        """A source iterator (setup lines appended to out); t / item: what it must yield."""
        it = self._m7_source(env, ctx, out, pad, t, item)
        it.direct = "@" not in it.code
        return it

    def _m7_source(self, env, ctx, out, pad, t=None, item=None):
        t = t or self.m7_ty()
        opts = [(3, "range"), (3, "iter"), (2, "into"), (1, "copied"), (1, "arr"), (2, "rangei")]
        envs = [v for v in env.vars() if kind(v.ty) in ("sl", "msl", "arr", "hv") and v.ty[1] == t
                and (kind(v.ty) != "arr" or v.ty[2] <= 64)]
        if envs:
            opts.append((2, "env"))
        if item == "v":
            opts = [o for o in opts if o[1] in ("range", "into", "copied", "rangei")]
        elif item == "r":
            opts = [o for o in opts if o[1] in ("iter", "arr", "env")]
        c = self.wpick(opts)
        if c == "rangei":
            # RangeInclusive (3.7): up to MAX, and empty (hi < lo)
            lo = self.r.randint(max(imin(t), -20), 20) if signed(t) else self.r.randint(0, 20)
            n = self.r.randint(-1, 7)
            hi = imax(t) if self.chance(0.1) else max(imin(t), min(imax(t), lo + n))
            lo = max(lo, hi - 8)
            ex = t in ("u8", "i8", "u16", "i16")
            return self.It("(%s..=%s)" % (self.int_lit(t, lo), self.int_lit(t, hi)), ("v", t), True, ex, max(0, hi - lo + 1))
        if c == "range":
            lo = self.r.randint(max(imin(t), -20), 20) if signed(t) else self.r.randint(0, 20)
            n = self.r.randint(0, 8)
            hi = min(imax(t), lo + n)
            return self.It("(%s..%s)" % (self.int_lit(t, lo), self.int_lit(t, hi)), ("v", t), True, t in self.M7_EXACT, hi - lo)
        if c == "env":
            v = self.pick(envs)
            n = v.ty[2] if kind(v.ty) == "arr" else 8
            ctx.budget[0] += n * ctx.mult
            return self.It("%s.iter()" % v.name, ("r", t), True, True, n)
        if c == "arr":
            n = self.r.randint(1, 6)
            a = ctx.fresh("w")
            out.append("%slet mut %s: [%s; %d] = [%s];" % (pad, a, t, n, ", ".join(self.m7_lit(t) for _ in range(n))))
            if item != "r" and self.chance(0.4):  # by value
                return self.It("%s.into_iter()" % a, ("v", t), True, True, n)
            it = self.It("%s.iter()" % a, ("r", t), True, True, n)
            it.own = True
            return it
        v, n = self.m7_vec(t, env, ctx, out, pad)
        if c == "iter":
            it = self.It("%s.iter()" % v, ("r", t), True, True, n)
            it.own = True
            return it
        if c == "into":
            return self.It("%s.into_iter()" % v, ("v", t), True, True, n)
        return self.It("%s.iter().@%s<%s>()" % (v, self.pick(["copied", "cloned"]), t), ("v", t), False, False, n)

    def m7_param(self, item, by_ref, ctx, bare=False, direct=False):
        """A closure parameter for an Item (by_ref: the closure gets &Item): (pattern, [(name, ty)]).
        The parameter is annotated 30% of the time (direct: unused since adapter-item's fix);
        bare: no annotation (a tuple pattern's element: m7_tuple annotates)."""
        k, t = item
        x = ctx.fresh("x")
        ann = not bare and self.chance(0.3)
        if k == "m":
            return (x + ": &mut " + t if ann else x), [(x, ("mut", t))]
        depth = (1 if k == "r" else 0) + (1 if by_ref else 0)
        ty = "&" * depth + t
        if depth == 0:
            return (x + ": " + t if ann else x), [(x, t)]
        if depth == 1 and self.chance(0.5):
            return (x + ": " + ty if ann else x), [(x, ("ref", t))]
        return "&" * depth + x + (": " + ty if ann else ""), [(x, t)]

    def m7_tuple(self, pats, tys):
        """A tuple pattern, sometimes annotated."""
        p = "(%s)" % ", ".join(pats)
        if self.chance(0.3):
            p += ": (%s)" % ", ".join(tys)
        return p

    def m7_item_ty(self, item):
        return {"v": "", "r": "&", "m": "&mut "}[item[0]] + item[1]

    def m7_fix(self, code, tail_ok=False):
        """The code of a chain: its copied()/cloned() markers (`@`: not direct) made real."""
        return re.sub(r"\.@(copied|cloned)<([a-z0-9]+)>\(\)", r".\1()", code)

    def m7_cl(self, t, item, by_ref, env, ctx, n, ann=False, direct=False):
        """|p| body of type t over one Item."""
        pat, ps = self.m7_param(item, by_ref, ctx, direct=direct)
        body, _ = self.m6_body(t, env, ctx, 2, ps, mult=max(1, n), ret=False, focus=0.7)
        if ann and pat == ps[0][0]:
            pat = "%s: %s" % (pat, self.p.rs(ps[0][1]))
        return "|%s| %s" % (pat, body)

    def m7_bool_cl(self, item, by_ref, env, ctx, n, direct=False):
        return self.m7_cl("bool", item, by_ref, env, ctx, n, direct=direct)

    def m7_adapt(self, it, env, ctx, out, pad):
        """One adapter on it, or None."""
        k, t = it.item
        n = it.n
        opts = [(4, "map"), (3, "filter"), (1, "filter_map"), (1, "enumerate"), (1, "zip"), (2 if it.de else 0, "rev"),
                (2, "take"), (2, "skip"), (1, "step_by"), (1, "chain"), (1, "take_while"), (1, "skip_while"),
                (1, "flat_map"), (2 if k == "r" else 0, "copied"), (1, "peekable"), (1, "sidefx")]
        if k == "m":
            opts = [(1, "mutmap")]
        c = self.wpick(opts)
        if c == "mutmap":
            x = ctx.fresh("x")
            e, _ = self.m6_body(t, env, ctx, 2, [(x, ("mut", t))], mult=max(1, n), ret=False, focus=0.7)
            xa = "%s: &mut %s" % (x, t) if self.chance(0.3) else x
            return self.It("%s.map(|%s| { *%s = %s; *%s })" % (it.code, xa, x, e, x), ("v", t), it.de, it.exact, n)
        if c == "map":
            t2 = self.m7_ty() if self.chance(0.6) else t
            return self.It("%s.map(%s)" % (it.code, self.m7_cl(t2, it.item, False, env, ctx, n, direct=it.direct)), ("v", t2), it.de, it.exact, n)
        if c == "sidefx":
            # a printing map: the calls' order against rustc's (laziness, rev, take, ..)
            if not self.m6_say(ctx, n):
                return None
            x = ctx.fresh("x")
            xa = x + ": " + self.m7_item_ty(it.item) if self.chance(0.3) else x
            return self.It('%s.map(|%s| { println!("%s fx {:?}", %s); %s })' % (it.code, xa, ctx.fn.name, x, x),
                           it.item, it.de, it.exact, n)
        if c == "filter":
            return self.It("%s.filter(%s)" % (it.code, self.m7_bool_cl(it.item, True, env, ctx, n, direct=it.direct)), it.item, it.de, False, n)
        if c == "take_while":
            return self.It("%s.take_while(%s)" % (it.code, self.m7_bool_cl(it.item, True, env, ctx, n, direct=it.direct)), it.item, False, False, n)
        if c == "skip_while":
            return self.It("%s.skip_while(%s)" % (it.code, self.m7_bool_cl(it.item, True, env, ctx, n, direct=it.direct)), it.item, False, False, n)
        if c == "filter_map":
            t2 = self.m7_ty()
            pat, ps = self.m7_param(it.item, False, ctx, direct=it.direct)
            st = env.copy_state()
            cnd, _ = self.m6_body("bool", env, ctx, 2, ps, mult=max(1, n), ret=False, focus=0.7)
            e, _ = self.m6_body(t2, env, ctx, 2, ps, mult=max(1, n), ret=False, focus=0.7)
            return self.It("%s.filter_map(|%s| if %s { Some(%s) } else { None })" % (it.code, pat, cnd, e),
                           ("v", t2), False, False, n)
        if c == "enumerate":
            t2 = self.m7_ty()
            i = ctx.fresh("i")
            pat, ps = self.m7_param(it.item, False, ctx, bare=True)
            e, _ = self.m6_body(t2, env, ctx, 2, [(i, "usize")] + ps, mult=max(1, n), ret=False, focus=0.7)
            tp = self.m7_tuple([i, pat], ["usize", self.m7_item_ty(it.item)])
            return self.It("%s.enumerate().map(|%s| %s)" % (it.code, tp, e), ("v", t2), it.de and it.exact, it.exact, n)
        if c == "zip":
            o = self.m7_source(env, ctx, out, pad)
            t2 = self.m7_ty()
            pa, psa = self.m7_param(it.item, False, ctx, bare=True)
            pb, psb = self.m7_param(o.item, False, ctx, bare=True)
            e, _ = self.m6_body(t2, env, ctx, 2, psa + psb, mult=max(1, n), ret=False, focus=0.7)
            de = it.de and it.exact and o.de and o.exact
            tp = self.m7_tuple([pa, pb], [self.m7_item_ty(it.item), self.m7_item_ty(o.item)])
            return self.It("%s.zip(%s).map(|%s| %s)" % (it.code, o.code, tp, e), ("v", t2), de,
                           it.exact and o.exact, min(n, o.n))
        if c == "rev":
            return self.It("%s.rev()" % it.code, it.item, True, it.exact, n)
        if c in ("take", "skip"):
            j = self.r.randint(0, 5)
            return self.It("%s.%s(%d)" % (it.code, c, j), it.item, it.de and it.exact, it.exact, min(n, j) if c == "take" else n)
        if c == "step_by":
            j = self.r.randint(1, 3)
            return self.It("%s.step_by(%d)" % (it.code, j), it.item, it.de and it.exact, it.exact, n)
        if c == "chain":
            if k not in ("v", "r"):
                return None
            o = self.m7_source(env, ctx, out, pad, t, k)
            return self.It("%s.chain(%s)" % (it.code, o.code), it.item, it.de and o.de, False, n + o.n)
        if c == "flat_map":
            pat, ps = self.m7_param(it.item, False, ctx, direct=it.direct)
            e, _ = self.m6_body("u32", env, ctx, 2, ps, mult=max(1, n), ret=False, focus=0.7)
            return self.It("%s.flat_map(|%s| 0u32..((%s) & 3))" % (it.code, pat, e), ("v", "u32"), it.de, False, n * 3)
        if c == "copied":
            return self.It("%s.@%s<%s>()" % (it.code, self.pick(["copied", "cloned"]), t), ("v", t), False, False, n)
        if c == "peekable":
            p = self.It("%s.peekable()" % it.code, it.item, it.de, it.exact, n)
            p.direct = it.direct
            return p
        return None

    def m7_chain(self, env, ctx, out, pad, nmax=4):
        it = self.m7_source(env, ctx, out, pad)
        if it.own and self.chance(0.2):
            it = self.It(it.code[:-len(".iter()")] + ".iter_mut()", ("m", it.item[1]), it.de, it.exact, it.n)
        for _ in range(self.r.randint(0, nmax) if it.item[0] != "m" else max(1, self.r.randint(0, nmax))):
            a = self.m7_adapt(it, env, ctx, out, pad)
            if a:
                it = a
        if it.item[0] == "m":
            it = self.m7_adapt(it, env, ctx, out, pad)
        return it

    def m7_val(self, it):
        """An expression of the Item's value (E) for the code naming it."""
        return {"v": "%s", "r": "*%s", "m": "*%s"}[it.item[0]]

    def s_m7(self, env, ctx, ind):
        """An iterator, sort or HashMap statement in a block of its own."""
        c = self.wpick([(6, "consume"), (4, "for"), (2, "sort"), (3, "map"), (3, "drop"), (1, "peek"), (1, "rangei"),
                        (1, "str"), (2, "deque"), (2, "parse"), (2, "xit"), (6 if self.dyn_ else 0, "dyn"), (3 if self.enums else 0, "niche"), (3, "fmt"), (3, "cgen"), (4, "nx"), (2, "th"), (2, "pa"), (3, "rc")])
        pad = "    " * ind
        env.push()
        st = env.copy_state()
        # these build one statement's lines from several expressions: a move of a Drop
        # local in one may be followed by a use in the next (seed 26301706: E0382)
        nm = c in ("niche", "fmt", "cgen", "nx", "th", "pa", "rc")
        ctx.no_move += nm
        try:
            body = getattr(self, "m7_s_" + c)(env, ctx, pad + "    ", ind + 1)
        finally:
            ctx.no_move -= nm
            env.restore(st)
            env.pop()
        if not body:
            return None
        return [pad + "{"] + body + [pad + "}"]

    def m7_s_consume(self, env, ctx, pad, ind):
        if not self.m6_say(ctx, 1):
            return None
        out = []
        it = self.m7_chain(env, ctx, out, pad)
        k, t = it.item
        n = max(1, it.n)
        fname = ctx.fn.name
        c = self.wpick([(2, "count"), (2, "last"), (2, "nth"), (2, "minmax"), (2, "bykey"), (2, "position"), (2, "find"),
                        (2, "anyall"), (3, "fold"), (3, "sum"), (1, "product"), (3, "collect"), (1, "string"),
                        (1, "hashmap"), (1, "hashset"), (1, "for_each"), (1, "byref"), (1, "find_map"), (1, "try_fold"),
                        (1 if k != "m" else 0, "mapsome"), (1 if k != "m" else 0, "join")])
        it.code = self.m7_fix(it.code, c in ("count", "last", "nth", "minmax", "bykey", "position", "find", "anyall",
                                             "fold", "collect"))
        # a closure the consumer adds itself, over the Item (sometimes annotated)
        xn = ctx.fresh("x")
        xa = xn + ": " + self.m7_item_ty(it.item) if self.chance(0.3) else xn
        if c == "count":
            e = "%s.count()" % it.code
        elif c == "last":
            e = "%s.last()" % it.code
        elif c == "nth":
            e = "%s.nth(%d)" % (it.code, self.r.randint(0, 6))
        elif c == "minmax":
            e = "%s.%s()" % (it.code, self.pick(["min", "max"]))
        elif c == "bykey":
            kt = self.m7_ty()
            e = "%s.%s(%s)" % (it.code, self.pick(["min_by_key", "max_by_key"]), self.m7_cl(kt, it.item, True, env, ctx, n, direct=it.direct))
        elif c == "position":
            e = "%s.position(%s)" % (it.code, self.m7_bool_cl(it.item, False, env, ctx, n, direct=it.direct))
        elif c == "find":
            e = "%s.find(%s)" % (it.code, self.m7_bool_cl(it.item, True, env, ctx, n, direct=it.direct))
        elif c == "anyall":
            e = "%s.%s(%s)" % (it.code, self.pick(["any", "all"]), self.m7_bool_cl(it.item, False, env, ctx, n, direct=it.direct))
        elif c == "fold":
            at = self.m7_ty()
            acc = ctx.fresh("x")
            pat, ps = self.m7_param(it.item, False, ctx, direct=it.direct)
            body, _ = self.m6_body(at, env, ctx, 2, [(acc, at)] + ps, mult=n, ret=False, focus=0.7)
            e = "%s.fold(%s, |%s, %s| %s)" % (it.code, self.m7_lit(at), acc, pat, body)
        elif c == "sum":
            # bounded: std-lite's overflow panic is at its own location, not core's
            st = self.pick(["i64", "u64"])
            e = "%s.map(|%s| (%s as %s) & 0xffff).sum::<%s>()" % (it.code, xa, self.m7_val(it) % xn, st, st)
        elif c == "product":
            xa = xn + ": " + self.m7_item_ty(it.item) if self.chance(0.3) else xn
            e = "%s.take(4).map(|%s| (%s as u64) & 7 | 1).product::<u64>()" % (it.code, xa, self.m7_val(it) % xn)
        elif c == "collect":
            if k == "m":
                return None
            e = "%s.collect::<Vec<%s>>()" % (it.code, "_" if self.chance(0.5) else ("&" + t if k == "r" else t))
        elif c == "string":
            e = "%s.map(|%s| (b'a' + ((%s as u8) %% 26)) as char).collect::<String>()" % (it.code, xa, self.m7_val(it) % xn)
        elif c == "hashmap":
            m, ps = ctx.fresh("hm"), ctx.fresh("w")
            out.append("%slet %s: HashMap<u8, %s> = %s.map(|%s| (((%s as u8) & 7), %s)).collect();" % (
                pad, m, t, it.code, xa, self.m7_val(it) % xn, self.m7_val(it) % xn))
            out.append("%slet mut %s: Vec<(u8, %s)> = %s.iter().map(|(a, b)| (*a, *b)).collect();" % (pad, ps, t, m))
            out.append("%s%s.sort();" % (pad, ps))
            out.append('%sprintln!("%s hm {} {:?}", %s.len(), %s);' % (pad, fname, m, ps))
            return out
        elif c == "hashset":
            s, ps = ctx.fresh("hs"), ctx.fresh("w")
            out.append("%slet %s: HashSet<%s> = %s.map(|%s| %s).collect();" % (pad, s, t, it.code, xa, self.m7_val(it) % xn))
            out.append("%slet mut %s: Vec<%s> = %s.into_iter().collect();" % (pad, ps, t, s))
            out.append("%s%s.sort();" % (pad, ps))
            out.append('%sprintln!("%s hs {:?}", %s);' % (pad, fname, ps))
            return out
        elif c == "for_each":
            if not self.m6_say(ctx, it.n):
                return None
            pat, ps = self.m7_param(it.item, False, ctx, direct=it.direct)
            body, _ = self.m6_body(self.m7_ty(), env, ctx, 2, ps, mult=n, ret=False, focus=0.7)
            out.append('%s%s.for_each(|%s| println!("%s fe {:?}", %s));' % (pad, it.code, pat, fname, body))
            return out
        elif c == "find_map":
            t2 = self.m7_ty()
            pat, ps = self.m7_param(it.item, False, ctx)
            cnd, _ = self.m6_body("bool", env, ctx, 2, ps, mult=n, ret=False, focus=0.7)
            v, _ = self.m6_body(t2, env, ctx, 2, ps, mult=n, ret=False, focus=0.7)
            e = "%s.find_map(|%s| if %s { Some(%s) } else { None })" % (it.code, pat, cnd, v)
        elif c == "try_fold":
            if self.chance(0.5):
                e = "%s.try_fold(%di64, |a, %s| a.checked_add((%s as i64) & 0xffff))" % (
                    it.code, self.r.randint(-5, 5), xa, self.m7_val(it) % xn)
            else:
                ps = [(xn, it.item[1] if k == "v" else ("ref" if k == "r" else "mut", t))]
                cnd, _ = self.m6_body("bool", env, ctx, 2, ps, mult=n, ret=False, focus=0.7)
                e = "%s.try_fold(0u32, |a, %s| if %s { Err(a) } else { Ok(a + 1) })" % (it.code, xa, cnd)
                e = "{ let r: Result<u32, u32> = %s; r }" % e
        elif c == "mapsome":
            e = "%s.map(Some).collect::<Vec<Option<%s>>>()" % (it.code, self.m7_item_ty(it.item))
        elif c == "join":
            e = "%s.map(|%s| (%s).to_string()).collect::<Vec<String>>().join(%s)" % (
                it.code, xa, self.m7_val(it) % xn, self.pick(['","', '""', '" - "', '"\\n"']))
        else:  # byref: part of it through by_ref(), then the rest
            if k == "m":
                return None
            i = ctx.fresh("it")
            out.append("%slet mut %s = %s;" % (pad, i, it.code))
            out.append("%slet %s: Vec<_> = %s.by_ref().take(%d).collect();" % (pad, i + "a", i, self.r.randint(0, 3)))
            out.append('%sprintln!("%s br {:?} {}", %s, %s.count());' % (pad, fname, i + "a", i))
            return out
        out.append('%sprintln!("%s it {:?}", %s);' % (pad, fname, e))
        return out

    def m7_s_rangei(self, env, ctx, pad, ind):
        """a..=b as a value: Debug, contains, is_empty, start/end, then consumed."""
        if not self.m6_say(ctx, 3):
            return None
        t = self.pick(self.M7_INTS)
        a, _ = self.expr(t, env, ctx, 2, True)
        b, _ = self.expr(t, env, ctx, 2, True)
        k, _ = self.expr(t, env, ctx, 2, True)
        r, fname = ctx.fresh("r"), ctx.fn.name
        lo = "(%s & 15)" % a if not signed(t) else "(%s & 15)" % a
        masked = self.chance(0.7)
        out = ["%slet %s = %s..=(%s + (%s & 7));" % (pad, r, lo, lo, b) if masked else
               "%slet %s = %s..=%s;" % (pad, r, a, b)]
        out.append('%sprintln!("%s ri {:?} {} {} {:?} {:?}", %s, %s.contains(&%s), %s.is_empty(), %s.start(), %s.end());' % (
            pad, fname, r, r, k, r, r, r))
        c = self.r.randint(0, 3)
        if c == 0:
            # count, last and nth are O(1) since G106 (b52272e4): spans up to MAX unmasked
            w = self.r.randint(0, 2)
            if w == 0 and not masked and bits(t) > 16:
                # a 32/64-bit span can overflow usize: core panics in core/src/iter/range.rs
                # (count isn't track_caller), a location rsc's std can't match
                w = 1
            if w == 0:
                out.append('%sprintln!("%s ri {}", %s.clone().count());' % (pad, fname, r))
            elif w == 1:
                out.append('%sprintln!("%s ri {:?}", %s.clone().last());' % (pad, fname, r))
            else:
                out.append('%sprintln!("%s ri {:?}", %s.clone().nth(%s));' % (
                    pad, fname, r, self.r.choice(["0", "1", "7", "1000", "65535", "4000000000"])))
        elif c == 1:
            out.append('%sprintln!("%s ri {:?}", %s.clone().rev().take(4).collect::<Vec<%s>>());' % (pad, fname, r, t))
        elif c == 2:
            out.append('%sprintln!("%s ri {:?}", %s.clone().step_by(3).take(4).collect::<Vec<%s>>());' % (pad, fname, r, t))
        else:
            out.append('%sprintln!("%s ri {}", %s.clone().take(5).map(|v| (v as i64) & 0xff).sum::<i64>());' % (pad, fname, r))
        out.append('%sprintln!("%s ri {:?}", %s);' % (pad, fname, r))
        return out

    STRS7 = ['" a b\\n c\\r\\nd "', '""', '"one"', '"x,y,,z"', '"\\n\\n"', '"caf\\u{e9} \\u{4e2d}x"', '"  "',
             '"a\\tb c"', '"line1\\nline2"', '"k=v;k2=v2"']

    def m7_s_str(self, env, ctx, pad, ind):
        """str iteration and splitting (3.7): lines, split_whitespace, split, chars, char_indices, bytes."""
        if not self.m6_say(ctx, 2):
            return None
        sv, fname = ctx.fresh("st"), ctx.fn.name
        out = ["%slet %s: String = String::from(%s);" % (pad, sv, self.pick(self.STRS7))]
        for _ in range(self.r.randint(1, 3)):
            c = self.r.randint(0, 8)
            if c == 0:
                out.append('%sprintln!("%s sl {:?}", %s.lines().collect::<Vec<&str>>());' % (pad, fname, sv))
            elif c == 1:
                out.append('%sprintln!("%s sw {:?}", %s.split_whitespace().collect::<Vec<&str>>());' % (pad, fname, sv))
            elif c == 2:
                out.append('%sprintln!("%s sp {:?}", %s.split(%s).collect::<Vec<&str>>());' % (pad, fname, sv, self.pick(['","', '" "', '";"', '"="', "','", "' '"])))
            elif c == 3:
                out.append('%sprintln!("%s ch {:?}", %s.chars().rev().collect::<String>());' % (pad, fname, sv))
            elif c == 4:
                out.append('%sprintln!("%s ci {:?}", %s.char_indices().filter(|(_, c)| !c.is_whitespace()).map(|(i, _)| i).collect::<Vec<usize>>());' % (pad, fname, sv))
            elif c == 5:
                out.append('%sprintln!("%s by {}", %s.bytes().map(|b| b as u32).sum::<u32>());' % (pad, fname, sv))
            elif c == 6:
                out.append("%sfor (i, w) in %s.split_whitespace().enumerate() {" % (pad, sv))
                out.append('%s    println!("%s w {} {:?} {}", i, w, w.len());' % (pad, fname))
                out.append("%s}" % pad)
            elif c == 7:
                out.append('%sprintln!("%s cc {} {}", %s.chars().count(), %s.lines().count());' % (pad, fname, sv, sv))
            else:  # join (G38)
                sep = self.pick(['"-"', '""', '", "', "\"\\n\""])
                src = self.pick(["%s.split_whitespace()", "%s.lines()", "%s.split(',')"]) % sv
                out.append('%sprintln!("%s jn {:?}", %s.collect::<Vec<&str>>().join(%s));' % (pad, fname, src, sep))
        return out

    def m7_s_deque(self, env, ctx, pad, ind):
        """VecDeque: push/pop at both ends, front/back, get, iter (and rev), len, Debug."""
        if not self.m6_say(ctx, 3):
            return None
        t = self.m7_ty()
        q, fname = ctx.fresh("dq"), ctx.fn.name
        out = ["%slet mut %s: VecDeque<%s> = VecDeque::new();" % (pad, q, t)]
        for _ in range(self.r.randint(2, 8)):
            c = self.wpick([(3, "push_back"), (3, "push_front"), (2, "pop_back"), (2, "pop_front"), (1, "peek"), (1, "get")])
            if c.startswith("push"):
                out.append("%s%s.%s(%s);" % (pad, q, c, self.m7_lit(t)))
            elif c.startswith("pop"):
                out.append('%sprintln!("%s dq {:?}", %s.%s());' % (pad, fname, q, c))
            elif c == "peek":
                out.append('%sprintln!("%s dq {:?} {:?} {}", %s.front(), %s.back(), %s.len());' % (pad, fname, q, q, q))
            else:
                out.append('%sprintln!("%s dq {:?}", %s.get(%d));' % (pad, fname, q, self.r.randint(0, 4)))
        c = self.r.randint(0, 3)
        if c == 0:
            out.append('%sprintln!("%s dq {:?}", %s.iter().rev().collect::<Vec<&%s>>());' % (pad, fname, q, t))
        elif c == 1:
            out.append('%sprintln!("%s dq {:?}", %s.iter().map(|x| (*x as i64) & 0xffff).sum::<i64>());' % (pad, fname, q))
        elif c == 2:
            # by value (G111, fixed by d4cd7ebe): into_iter, or a for loop over the deque
            if self.chance(0.5):
                out.append('%sprintln!("%s dq {:?}", %s.into_iter().collect::<Vec<%s>>());' % (pad, fname, q, t))
            else:
                x = ctx.fresh("x")
                out.append('%sfor %s in %s {' % (pad, x, q))
                out.append('%s    println!("%s dq {:?}", %s);' % (pad, fname, x))
                out.append('%s}' % pad)
            return out
        out.append('%sprintln!("%s dq {:?} {} {}", %s, %s.is_empty(), %s.contains(&%s));' % (pad, fname, q, q, q, self.m7_lit(t)))
        return out

    PARSE_F = ['"3.5"', '"-0"', '"1e3"', '"inf"', '"-inf"', '"NaN"', '"abc"', '"1."', '".5"', '"  2"', '"2.5e-3"', '""',
               '"0x10"', '"+7.25"', '"1e400"']
    PARSE_I = ['"12"', '"-7"', '"x"', '"007"', '"+5"', '""', '"99999999999"', '" 3"']

    def m7_s_parse(self, env, ctx, pad, ind):
        """f64 parse, collect into Result/Option, as_deref."""
        if not self.m6_say(ctx, 2):
            return None
        fname = ctx.fn.name
        out = []
        c = self.r.randint(0, 3)
        if c == 0:
            s = self.pick(self.PARSE_F)
            out.append('%smatch %s.parse::<f64>() { Ok(v) => println!("%s pf {} {:?}", v, v), Err(e) => println!("%s pf err {}", e) }' % (
                pad, s, fname, fname))
        elif c == 1:
            ws = ", ".join(self.pick(self.PARSE_I) for _ in range(self.r.randint(0, 4)))
            out.append('%smatch [%s].iter().map(|s: &&str| s.parse::<i32>()).collect::<Result<Vec<i32>, _>>() {' % (pad, ws) if ws else
                       '%smatch [""; 0].iter().map(|s: &&str| s.parse::<i32>()).collect::<Result<Vec<i32>, _>>() {' % pad)
            out.append('%s    Ok(v) => println!("%s cr {:?}", v),' % (pad, fname))
            out.append('%s    Err(e) => println!("%s cr err {}", e),' % (pad, fname))
            out.append("%s}" % pad)
        elif c == 2:
            t = self.m7_ty()
            v, _ = self.m7_vec(t, env, ctx, out, pad, self.r.randint(0, 5))
            m = self.m7_lit(t)
            out.append('%sprintln!("%s co {:?}", %s.iter().map(|x| if *x != %s { Some(*x) } else { None }).collect::<Option<Vec<%s>>>());' % (
                pad, fname, v, m, t))
        else:
            o = ctx.fresh("os")
            val = 'Some(String::from(%s))' % self.pick(['"a b"', '""', '"x"']) if self.chance(0.7) else "None"
            out.append("%slet %s: Option<String> = %s;" % (pad, o, val))
            out.append('%sprintln!("%s ad {:?} {}", %s.as_deref(), %s.as_deref().unwrap_or("none").len());' % (pad, fname, o, o))
        return out

    def m7_s_xit(self, env, ctx, pad, ind):
        """impl Iterator returns (G35), ctor-as-fn (G48), fn-parameter patterns (G77), #[cfg] items (G83)."""
        if not self.m6_say(ctx, 2):
            return None
        fname = ctx.fn.name
        out = []
        c = self.r.randint(0, 4)
        if c == 0:
            n, _ = self.expr("u32", env, ctx, 2, True)
            out.append('%sprintln!("%s ev {:?}", evens((%s) & 15).map(Some).collect::<Vec<Option<u32>>>());' % (pad, fname, n))
        elif c == 1:
            a = ctx.fresh("w")
            k = self.r.randint(1, 4)
            out.append("%slet %s: [i32; %d] = [%s];" % (pad, a, k, ", ".join(self.m7_lit("i32") for _ in range(k))))
            m, _ = self.expr("i32", env, ctx, 2, True)
            out.append('%sprintln!("%s sc {:?}", scaled(&%s, %s).filter(|x| x %% 2 == 0).collect::<Vec<i32>>());' % (pad, fname, a, m))
        elif c == 2:
            n, _ = self.expr("u8", env, ctx, 2, True)
            cd = ctx.fresh("cd")
            out.append("%slet %s = countdown((%s) & 7);" % (pad, cd, n))
            out.append('%sprintln!("%s cd {} {:?}", %s.clone().count(), %s.map(Ok::<u8, ()>).collect::<Vec<Result<u8, ()>>>());' % (
                pad, fname, cd, cd))
        elif c == 3:
            a, _ = self.expr("i32", env, ctx, 2, True)
            b, _ = self.expr("i32", env, ctx, 2, True)
            e, _ = self.expr("u16", env, ctx, 2, True)
            out.append('%sprintln!("%s pp {}", pp(((%s) & 0xffff, (%s) & 0xffff), [%d, %d], &(%s)));' % (
                pad, fname, a, b, self.r.randint(0, 255), self.r.randint(0, 255), e))
        else:
            out.append('%sprintln!("%s cfg {} {} {}", cfg_os(), PW, cfg_arch());' % (pad, fname))
        return out

    M7X_SRC = """fn evens(n: u32) -> impl Iterator<Item = u32> {
    (0..n).filter(|x| x % 2 == 0)
}

fn scaled<'a>(v: &'a [i32], k: i32) -> impl Iterator<Item = i32> + 'a {
    v.iter().map(move |x| x.wrapping_mul(k))
}

fn countdown(n: u8) -> impl Iterator<Item = u8> + Clone {
    (0..n).rev()
}

fn pp((a, b): (i32, i32), [c, d]: [u8; 2], &e: &u16) -> i64 {
    a as i64 * 3 + b as i64 - c as i64 * d as i64 + e as i64
}

#[cfg(target_os = "linux")]
fn cfg_os() -> u32 {
    1
}

#[cfg(not(target_os = "linux"))]
fn cfg_os() -> u32 {
    2
}

#[cfg(target_pointer_width = "32")]
const PW: u32 = 32;

#[cfg(not(target_pointer_width = "32"))]
const PW: u32 = 64;

#[cfg(any())]
fn gone() -> u32 {
    missing_fn()
}

#[cfg(all(target_arch = "arm", not(test)))]
fn cfg_arch() -> &'static str {
    "arm"
}

#[cfg(not(all(target_arch = "arm", not(test))))]
fn cfg_arch() -> &'static str {
    "other"
}
"""

    def m7_s_dyn(self, env, ctx, pad, ind):
        """--dyn (3.4): Box<dyn Trait>, &dyn and &mut dyn calls (default, overridden and
        supertrait methods), a T: ?Sized generic, Drop through Box<dyn> (truncate, pop, remove,
        reassign, Option::take), Box<dyn Fn>, &dyn Fn, &mut dyn FnMut, Box<dyn> fields."""
        if not self.m6_say(ctx, 3):
            return None
        fname = ctx.fn.name
        out = []

        def iv():  # a small i64 in a fresh local (no overflow in area/bump)
            e, _ = self.expr("i64", env, ctx, 2, True)
            d = ctx.fresh("dv")
            out.append("%slet %s: i64 = (%s) & 0xfff;" % (pad, d, e))
            return d

        def kk():
            return "%du32" % self.r.randint(0, 40)

        def ctor():
            c = self.r.randint(0, 4)
            if c == 0:
                return "DySq { s: %s }" % iv()
            if c == 1:
                return "DyRect { w: %s, h: %s }" % (iv(), iv())
            if c == 2:
                return "DyDot"
            if c == 3:
                self.tkid += 1
                return "DyLoud { id: %d, v: %s }" % (1000 + self.tkid, iv())
            # a generic ADT with its argument inferred (G122, fixed in b90a62a3)
            return self.pick(["DyWr { v: %s as i32 }", "DyWr { v: (%s & 0xff) as u8 }", "DyWr::<i16> { v: (%s & 0x7ff) as i16 }"]) % iv()

        c = self.r.randint(0, 8)
        if c == 0:
            v = ctx.fresh("dy")
            out.append("%slet mut %s: Vec<Box<dyn DyShape>> = Vec::new();" % (pad, v))
            for _ in range(self.r.randint(0, 5)):
                if self.chance(0.5):
                    out.append("%s%s.push(dy_mk(%s, %s));" % (pad, v, kk(), iv()))
                else:
                    out.append("%s%s.push(Box::new(%s));" % (pad, v, ctor()))
            for _ in range(self.r.randint(1, 3)):
                o = self.r.randint(0, 7)
                if o == 0:
                    out.append('%sprintln!("%s dy {}", dy_total(&%s));' % (pad, fname, v))
                elif o == 1:
                    s = ctx.fresh("s")
                    out.append('%sfor %s in &%s {' % (pad, s, v))
                    out.append('%s    println!("%s dy {}", dy_show(&**%s));' % (pad, fname, s))
                    out.append('%s}' % pad)
                elif o == 2:
                    s = ctx.fresh("s")
                    k = iv()
                    out.append('%sfor %s in %s.iter_mut() {' % (pad, s, v))
                    out.append('%s    %s.bump(%s);' % (pad, s, k))
                    out.append('%s}' % pad)
                elif o == 3:
                    out.append('%sprintln!("%s dy {:?}", %s.pop().map(|b| b.area()));' % (pad, fname, v))
                elif o == 4:
                    out.append('%s%s.truncate(%d);' % (pad, v, self.r.randint(0, 3)))
                    out.append('%sprintln!("%s dy {}", %s.len());' % (pad, fname, v))
                elif o == 5:
                    out.append('%sif !%s.is_empty() {' % (pad, v))
                    out.append('%s    let b = %s.remove(0);' % (pad, v))
                    out.append('%s    println!("%s dy {}", dy_via(&*b));' % (pad, fname))
                    out.append('%s}' % pad)
                elif o == 6:
                    out.append('%s%s.insert(0, dy_mk(%s, %s));' % (pad, v, kk(), iv()))
                else:
                    out.append('%s%s.sort_by_key(|b| b.area());' % (pad, v))
                    out.append('%sprintln!("%s dy {:?}", %s.iter().map(|b| b.name()).collect::<Vec<String>>());' % (pad, fname, v))
        elif c == 1:
            q = ctx.fresh("dq")
            t = self.pick(["DySq", "DyRect", "DyLoud"])
            ini = {"DySq": lambda: "DySq { s: %s }" % iv(), "DyRect": lambda: "DyRect { w: %s, h: %s }" % (iv(), iv())}
            if t == "DyLoud":
                self.tkid += 1
                ini["DyLoud"] = lambda: "DyLoud { id: %d, v: %s }" % (1000 + self.tkid, iv())
            out.append("%slet mut %s = %s;" % (pad, q, ini[t]()))
            k = iv()
            out.append("%s{" % pad)
            out.append("%s    let r: &mut dyn DyShape = &mut %s;" % (pad, q))
            out.append('%s    println!("%s dm {}", dy_poke(r, %s));' % (pad, fname, k))
            out.append("%s}" % pad)
            out.append('%sprintln!("%s dm {} {} {}", dy_via(&%s), %s.twice(), dy_show(&%s));' % (pad, fname, q, q, q))
        elif c == 2:
            refs = []
            for _ in range(self.r.randint(0, 4)):
                a = ctx.fresh("dt")
                if self.chance(0.5):
                    out.append("%slet %s = DySq { s: %s };" % (pad, a, iv()))
                else:
                    self.tkid += 1
                    out.append("%slet %s = DyLoud { id: %d, v: %s };" % (pad, a, 1000 + self.tkid, iv()))
                refs.append(a)
            arr = "[%s]" % ", ".join("&" + a for a in self.r.sample(refs + refs, len(refs) + self.r.randint(0, len(refs))))
            if not refs:
                arr = "[]"
            out.append('%sprintln!("%s dt {}", dy_tags(&%s));' % (pad, fname, arr))
        elif c == 3:
            k = iv()
            f = ctx.fresh("df")
            op = self.pick(["x.wrapping_mul(%s).wrapping_add(3)", "x.wrapping_sub(%s)", "(x ^ %s) & 0xff", "if x > %s { x } else { -x }"]) % k
            # x typed from the dyn Fn signature (G124, fixed by d4cd7ebe), or written out
            xa = "x" if self.chance(0.6) else "x: i64"
            out.append("%slet %s: Box<dyn Fn(i64) -> i64> = Box::new(move |%s| %s);" % (pad, f, xa, op))
            g = self.pick(["x - %s", "x.wrapping_mul(%s)", "x.rotate_left((%s & 7) as u32)", "x.max(%s).min(0x7fff)"]) % k
            out.append('%sprintln!("%s df {} {} {}", dy_apply(&*%s, %s), dy_apply(&|x| %s, %s), dy_adder(%s)(%s));' % (
                pad, fname, f, iv(), g, iv(), iv(), iv()))
            if self.chance(0.5):
                g = ctx.fresh("dg")
                out.append("%slet %s: &dyn Fn(i64) -> i64 = &%s;" % (pad, g, f))
                out.append('%sprintln!("%s df {}", %s(%s));' % (pad, fname, g, iv()))
        elif c == 4:
            xs = "[%s]" % ", ".join(str(self.r.randint(-50, 50)) for _ in range(self.r.randint(0, 5)))
            if self.chance(0.5):
                a = ctx.fresh("da")
                out.append("%slet mut %s = %s;" % (pad, a, iv()))
                out.append("%sdy_run_mut(&mut |x| %s = %s.wrapping_mul(3).wrapping_add(x.rotate_right(%d)), &%s);" % (
                    pad, a, a, self.r.randint(0, 9), xs))
                out.append('%sprintln!("%s dr {}", %s);' % (pad, fname, a))
            else:
                a = ctx.fresh("da")
                out.append("%slet mut %s: Vec<i64> = Vec::new();" % (pad, a))
                out.append("%sdy_run_mut(&mut |x| %s.push(x * 2), &%s);" % (pad, a, xs))
                out.append('%sprintln!("%s dr {:?}", %s);' % (pad, fname, a))
        elif c == 5:
            h = ctx.fresh("dh")
            out.append("%slet %s = DyHolder { s: Box::new(%s), f: dy_adder(%s) };" % (pad, h, ctor(), iv()))
            out.append('%sprintln!("%s dh {}", (%s.f)(%s.s.area()));' % (pad, fname, h, h))
            if self.chance(0.5):
                out.append("%slet DyHolder { s, f } = %s;" % (pad, h))
                out.append('%sprintln!("%s dh {} {}", f(1), s.name());' % (pad, fname))
        elif c == 6:
            o = ctx.fresh("do")
            out.append("%slet mut %s: Option<Box<dyn DyShape>> = %s;" % (
                pad, o, "Some(Box::new(%s))" % ctor() if self.chance(0.7) else "None"))
            if self.chance(0.6):
                out.append("%s%s = Some(dy_mk(%s, %s));" % (pad, o, kk(), iv()))
            out.append('%sif let Some(b) = &%s {' % (pad, o))
            out.append('%s    println!("%s do {}", dy_show(&**b));' % (pad, fname))
            out.append('%s}' % pad)
            if self.chance(0.5):
                out.append('%sprintln!("%s do {}", %s.take().map(|b| b.area()).unwrap_or(-1));' % (pad, fname, o))
            out.append('%sprintln!("%s do {}", %s.is_some());' % (pad, fname, o))
        elif c == 7:
            w = ctx.fresh("dw")
            out.append("%slet mut %s: Box<dyn DyShape> = Box::new(%s);" % (pad, w, ctor()))
            out.append("%s%s.bump(%s);" % (pad, w, iv()))
            out.append('%sprintln!("%s dw {}", %s.area());' % (pad, fname, w))
            out.append("%s%s = %s;" % (pad, w, "dy_mk(%s, %s)" % (kk(), iv()) if self.chance(0.5) else "Box::new(%s)" % ctor()))
            out.append('%sprintln!("%s dw {}", %s.name());' % (pad, fname, w))
        else:
            # dyn Iterator (G122, fixed in b90a62a3): boxed from a fn, &mut of a local, boxed adapters
            it = ctx.fresh("di")
            n, _ = self.expr("u32", env, ctx, 2, True)
            w = self.r.randint(0, 3)
            if w == 0:
                out.append("%slet mut %s = dy_boxed((%s) & 15, %s);" % (pad, it, n, self.pick(["true", "false"])))
            elif w == 1:
                r = ctx.fresh("dr")
                out.append("%slet mut %s = 0..((%s) & 15);" % (pad, r, n))
                out.append("%slet %s: &mut dyn Iterator<Item = u32> = &mut %s;" % (pad, it, r))
            elif w == 2:
                v = ctx.fresh("dv")
                out.append("%slet %s: Vec<u32> = (0..((%s) & 7)).collect();" % (pad, v, n))
                out.append("%slet mut %s: Box<dyn Iterator<Item = u32>> = Box::new(%s.into_iter().map(|x| x + 1).rev());" % (pad, it, v))
            else:
                k = iv()
                out.append("%slet mut %s: Box<dyn Iterator<Item = u32>> = Box::new((1..((%s) & 15)).filter(move |x| (*x as i64) %% 3 != %s %% 3));" % (
                    pad, it, n, k))
            if self.known_triggers and self.chance(0.5):
                # known gap dyn-iterator-adapters: std-lite has no Iterator for Box<I: ?Sized>
                # (nor &mut I: ?Sized), so an adapter or consumer on the dyn is "unsupported"
                out.append('%sprintln!("%s di {:?} {:?}", %s.next(), %s.map(|x| x * 3).collect::<Vec<u32>>());' % (pad, fname, it, it))
            else:
                t = ctx.fresh("dt")
                x = ctx.fresh("x")
                out.append('%sprintln!("%s di {:?}", %s.next());' % (pad, fname, it))
                out.append("%slet mut %s = 0u32;" % (pad, t))
                out.append("%swhile let Some(%s) = %s.next() {" % (pad, x, it))
                out.append('%s    println!("%s di {}", %s);' % (pad, fname, x))
                out.append("%s    %s = %s.wrapping_mul(7).wrapping_add(%s);" % (pad, t, t, x))
                out.append("%s}" % pad)
                out.append('%sprintln!("%s di {} {:?}", %s, %s.next());' % (pad, fname, t, it))
        return out

    DYN_KT_SRC = """fn dy_boxed(n: u32, odd: bool) -> Box<dyn Iterator<Item = u32>> {
    if odd {
        Box::new((0..n).filter(|x| x % 2 == 1))
    } else {
        Box::new(0..n)
    }
}
"""

    DYN_SRC = """trait DyShape {
    fn area(&self) -> i64;
    fn name(&self) -> String {
        String::from("shape")
    }
    fn bump(&mut self, k: i64);
    fn twice(&self) -> i64
    where
        Self: Sized,
    {
        self.area() * 2
    }
}

trait DyTagged: DyShape {
    fn tag(&self) -> u32;
    fn both(&self) -> i64 {
        self.area() + self.tag() as i64
    }
}

struct DySq {
    s: i64,
}

struct DyRect {
    w: i64,
    h: i64,
}

struct DyDot;

struct DyLoud {
    id: u32,
    v: i64,
}

struct DyWr<T> {
    v: T,
}

impl DyShape for DySq {
    fn area(&self) -> i64 {
        self.s * self.s
    }
    fn bump(&mut self, k: i64) {
        self.s += k;
    }
}

impl DyShape for DyRect {
    fn area(&self) -> i64 {
        self.w * self.h
    }
    fn name(&self) -> String {
        format!("rect {}x{}", self.w, self.h)
    }
    fn bump(&mut self, k: i64) {
        self.w += k;
        self.h -= k;
    }
}

impl DyShape for DyDot {
    fn area(&self) -> i64 {
        0
    }
    fn name(&self) -> String {
        String::from("dot")
    }
    fn bump(&mut self, _k: i64) {}
}

impl DyShape for DyLoud {
    fn area(&self) -> i64 {
        self.v
    }
    fn bump(&mut self, k: i64) {
        self.v = self.v.wrapping_add(k);
    }
}

impl Drop for DyLoud {
    fn drop(&mut self) {
        println!("dy drop {} {}", self.id, self.v);
    }
}

impl<T: Copy + Into<i64>> DyShape for DyWr<T> {
    fn area(&self) -> i64 {
        self.v.into()
    }
    fn name(&self) -> String {
        format!("wr {}", self.area())
    }
    fn bump(&mut self, _k: i64) {}
}

impl DyTagged for DySq {
    fn tag(&self) -> u32 {
        7
    }
}

impl DyTagged for DyLoud {
    fn tag(&self) -> u32 {
        self.id
    }
}

fn dy_show(s: &dyn DyShape) -> String {
    format!("{} {}", s.name(), s.area())
}

fn dy_poke(s: &mut dyn DyShape, k: i64) -> i64 {
    s.bump(k);
    s.area()
}

fn dy_total(v: &[Box<dyn DyShape>]) -> i64 {
    v.iter().map(|s| s.area()).fold(0i64, |a, b| a.wrapping_add(b))
}

fn dy_via<T: DyShape + ?Sized>(x: &T) -> i64 {
    x.area()
}

fn dy_tags(v: &[&dyn DyTagged]) -> i64 {
    let mut t = 0i64;
    for x in v {
        t = t.wrapping_add(x.both());
    }
    t
}

fn dy_mk(k: u32, v: i64) -> Box<dyn DyShape> {
    match k % 5 {
        0 => Box::new(DySq { s: v }),
        1 => Box::new(DyRect { w: v, h: v + 1 }),
        2 => Box::new(DyDot),
        3 => Box::new(DyLoud { id: k, v }),
        _ => Box::new(DyWr { v: v as i32 }),
    }
}

fn dy_apply(f: &dyn Fn(i64) -> i64, x: i64) -> i64 {
    f(x)
}

fn dy_run_mut(f: &mut dyn FnMut(i64), xs: &[i64]) {
    for x in xs {
        f(*x);
    }
}

fn dy_adder(k: i64) -> Box<dyn Fn(i64) -> i64> {
    Box::new(move |x| x.wrapping_add(k))
}

struct DyHolder {
    s: Box<dyn DyShape>,
    f: Box<dyn Fn(i64) -> i64>,
}
"""

    NICHE_TYS = ["Option<&u8>", "Option<Box<u8>>", "Option<bool>", "Option<char>", "Option<NzC3>",
                 "Option<Option<bool>>", "Option<NzPr>", "NzB", "NzC", "Option<NzB>", "Option<Option<NzC3>>",
                 "Option<(u8, char)>", "Result<bool, NzC3>", "Option<&[u8]>", "Option<NzC>", "Result<NzC3, bool>",
                 "Option<Result<bool, NzC3>>", "Option<u8>", "Option<u32>"]

    def m7_s_niche(self, env, ctx, pad, ind):
        """G57 (niche layout, d4cd7ebe): size_of of niche-bearing Options and enums, and values of
        them built from expressions, matched, mapped and printed."""
        if not self.m6_say(ctx, 2):
            return None
        fname = ctx.fn.name
        out = []
        c = self.r.randint(0, 4)
        if c == 0:
            ts = self.r.sample(self.NICHE_TYS, self.r.randint(1, 4))
            out.append('%sprintln!("%s nz %s", %s);' % (pad, fname, " ".join("{}" for _ in ts),
                                                        ", ".join("std::mem::size_of::<%s>()" % t for t in ts)))
        elif c == 1:
            v = ctx.fresh("nz")
            es = []
            for _ in range(self.r.randint(0, 5)):
                b, _ = self.expr("bool", env, ctx, 2, True)
                k, _ = self.expr("u8", env, ctx, 2, True)
                es.append("if (%s) & 3 == 0 { None } else if (%s) & 3 == 1 { Some(None) } else { Some(Some(%s)) }" % (k, k, b))
            out.append("%slet %s: Vec<Option<Option<bool>>> = vec![%s];" % (pad, v, ", ".join(es)))
            o = ctx.fresh("o")
            out.append("%sfor %s in &%s {" % (pad, o, v))
            out.append('%s    println!("%s nz {:?} {}", %s, match %s { Some(Some(true)) => 2, Some(Some(false)) => 1, Some(None) => 0, None => -1 });' % (
                pad, fname, o, o))
            out.append("%s}" % pad)
            out.append('%sprintln!("%s nz {:?}", %s.iter().flatten().flatten().count());' % (pad, fname, v))
        elif c == 2:
            k, _ = self.expr("u32", env, ctx, 2, True)
            ch, _ = self.expr("char", env, ctx, 2, True)
            a = ctx.fresh("nz")
            out.append("%slet %s: [Option<NzC3>; 3] = [nz_c3(%s), nz_c3((%s).wrapping_add(1)), None];" % (pad, a, k, k))
            out.append('%sprintln!("%s nz {:?} {:?}", %s, %s.iter().flatten().collect::<Vec<&NzC3>>());' % (pad, fname, a, a))
            b = ctx.fresh("nz")
            out.append("%slet %s: [NzC; 2] = [NzC::P(%s), NzC::Q];" % (pad, b, ch))
            out.append('%sprintln!("%s nz {:?} {}", %s, matches!(%s[0], NzC::P(c) if c.is_alphabetic()));' % (pad, fname, b, b))
            r = ctx.fresh("nz")
            out.append("%slet %s: Result<bool, NzC3> = if (%s) %% 2 == 0 { Ok((%s) > 7) } else { Err(NzC3::B) };" % (pad, r, k, k))
            out.append('%sprintln!("%s nz {:?} {:?} {:?}", %s, %s.ok(), %s.err());' % (pad, fname, r, r, r))
        elif c == 3:
            ob = ctx.fresh("nz")
            k, _ = self.expr("u8", env, ctx, 2, True)
            out.append("%slet mut %s: Option<Box<u8>> = if (%s) > 100 { None } else { Some(Box::new(%s)) };" % (pad, ob, k, k))
            out.append('%sprintln!("%s nz {:?} {:?}", %s, %s.as_deref().map(|x| x / 2));' % (pad, fname, ob, ob))
            out.append("%slet old = %s.replace(Box::new(%d));" % (pad, ob, self.r.randint(0, 255)))
            out.append('%sprintln!("%s nz {:?} {:?} {:?}", old, %s.take(), %s.is_none());' % (pad, fname, ob, ob))
            x = ctx.fresh("nx")
            out.append("%slet %s: u8 = %s;" % (pad, x, k))
            r = ctx.fresh("nz")
            out.append("%slet %s: Option<&u8> = if %s %% 3 == 0 { None } else { Some(&%s) };" % (pad, r, x, x))
            out.append('%sprintln!("%s nz {:?} {}", %s, %s.copied().unwrap_or(255));' % (pad, fname, r, r))
        else:
            b, _ = self.expr("bool", env, ctx, 2, True)
            k, _ = self.expr("u8", env, ctx, 2, True)
            w = ctx.fresh("nz")
            out.append("%slet %s: Vec<Option<NzB>> = (0..((%s) & 7)).map(|i: u8| match i %% 4 { 0 => None, 1 => Some(NzB::U), 2 => Some(NzB::T(%s)), _ => Some(NzB::V) }).collect();" % (
                pad, w, k, b))
            out.append('%sprintln!("%s nz {:?}", %s);' % (pad, fname, w))
            p = ctx.fresh("nz")
            out.append("%slet %s: Option<NzPr> = if %s.len() > 2 { Some(NzPr { a: %s.len() as u8, b: %s }) } else { None };" % (pad, p, w, w, b))
            out.append('%sprintln!("%s nz {:?} {:?}", %s, %s.map(|q| q.b));' % (pad, fname, p, p))
        return out

    NICHE_SRC = """#[derive(Clone, Copy, Debug, PartialEq)]
enum NzC3 {
    A,
    B,
    C,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum NzB {
    T(bool),
    U,
    V,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum NzC {
    P(char),
    Q,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct NzPr {
    a: u8,
    b: bool,
}

fn nz_c3(k: u32) -> Option<NzC3> {
    match k % 4 {
        0 => Some(NzC3::A),
        1 => Some(NzC3::B),
        2 => Some(NzC3::C),
        _ => None,
    }
}
"""

    FM_STRS = ['"ab"', '""', '"x"', '"h\\u{e9}llo"', '"ab\\u{4e2d}c"', '"a b"', '"0123456789"']

    def fm_spec(self, args, named):
        """A random {..} spec: fill and align, flags, width (literal or named), precision
        (literal, named or .*, whose argument goes into args first)."""
        sp = ""
        if self.chance(0.4):
            sp += self.pick(["", "*", "-", "_", "0"]) + self.pick(["<", ">", "^"])
        if self.chance(0.2):
            sp += self.pick(["+", "#", "0", "+#"])
        if self.chance(0.6):
            if self.chance(0.25):
                n = "w%d" % len(named)
                named.append("%s = %d" % (n, self.r.randint(0, 12)))
                sp += n + "$"
            else:
                sp += str(self.r.randint(0, 12))
        if self.chance(0.4):
            c = self.r.randint(0, 2)
            if c == 0:
                sp += ".%d" % self.r.randint(0, 6)
            elif c == 1:
                n = "p%d" % len(named)
                named.append("%s = %d" % (n, self.r.randint(0, 6)))
                sp += ".%s$" % n
            else:
                sp += ".*"
                args.append(str(self.r.randint(0, 6)))
        return sp

    def m7_s_fmt(self, env, ctx, pad, ind):
        """User Display/Debug impls through the Formatter (G147's area): f.pad, f.width(),
        f.precision(), the flags, debug_tuple/debug_struct; formatted with fill, alignment,
        width and precision (literal, named, .*), under {}, {:?}, format! and a Vec's {:?}."""
        if not self.m6_say(ctx, 2):
            return None
        fname = ctx.fn.name
        out = []
        args, named, specs = [], [], []
        for _ in range(self.r.randint(1, 4)):
            c = self.r.randint(0, 4)
            tr = ""
            if c == 0:
                v = "FmNm(%s)" % self.pick(self.FM_STRS)
            elif c == 1:
                e, _ = self.expr("i64", env, ctx, 2, True)
                v = "FmWd(%s)" % e
            elif c == 2:
                e, _ = self.expr("i32", env, ctx, 2, True)
                v = "FmAl((%s) & 0xffff)" % e
            elif c == 3:
                e, _ = self.expr("u8", env, ctx, 2, True)
                v = "FmDt(%s, %s)" % (e, self.pick(self.FM_STRS))
                tr = "?"
            else:
                # Formatter::pad from a user Debug impl (G147, fixed)
                v = "FmDp(%s)" % self.pick(self.FM_STRS)
                tr = "?"
            sp = self.fm_spec(args, named)
            specs.append("[{%s}]" % ((":" + sp + tr) if sp or tr else ""))
            args.append(v)
        fs = " ".join(specs)
        al = ", ".join(args + named)
        if self.chance(0.3):
            s = ctx.fresh("fm")
            out.append('%slet %s = format!("%s", %s);' % (pad, s, fs, al))
            out.append('%sprintln!("%s fm {} {}", %s, %s.len());' % (pad, fname, s, s))
        else:
            out.append('%sprintln!("%s fm %s", %s);' % (pad, fname, fs, al))
        if self.chance(0.3):
            k = self.r.randint(0, 3)
            if self.chance(0.5):
                items = ", ".join("FmDp(%s)" % self.pick(self.FM_STRS) for _ in range(k))
                vt = "FmDp"
            else:
                items = ", ".join("FmDt(%d, %s)" % (self.r.randint(0, 255), self.pick(self.FM_STRS)) for _ in range(k))
                vt = "FmDt"
            out.append('%sprintln!("%s fm {:?} {:?}", vec![%s] as Vec<%s>, FmDs { v: %d, n: FmNm(%s) });' % (
                pad, fname, items, vt, self.r.randint(0, 255), self.pick(self.FM_STRS)))
        return out

    FM_SRC = """struct FmNm(&'static str);

impl std::fmt::Display for FmNm {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.pad(self.0)
    }
}

struct FmWd(i64);

impl std::fmt::Display for FmWd {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "w{:?}p{:?}a{}+{}0{}<{}>", f.width(), f.precision(), f.alternate(), f.sign_plus(),
               f.sign_aware_zero_pad(), self.0)
    }
}

struct FmAl(i32);

impl std::fmt::Display for FmAl {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if f.alternate() {
            return write!(f, "#{}", self.0);
        }
        match (f.width(), f.precision()) {
            (Some(w), _) => write!(f, "{:>w$}", self.0, w = w),
            (None, Some(p)) => write!(f, "{:0p$}", self.0, p = p),
            _ => write!(f, "{}", self.0),
        }
    }
}

struct FmDt(u8, &'static str);

impl std::fmt::Debug for FmDt {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_tuple("FmDt").field(&self.0).field(&self.1).finish()
    }
}

struct FmDs {
    v: u8,
    n: FmNm,
}

impl std::fmt::Debug for FmDs {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("FmDs").field("v", &self.v).field("n", &format!("{:>4}", self.n)).finish()
    }
}

struct FmDp(&'static str);

impl std::fmt::Debug for FmDp {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.pad(self.0)
    }
}
"""

    CG_TYS = ["u8", "i8", "i16", "u16", "i32", "u32", "i64"]

    def m7_s_cgen(self, env, ctx, pad, ind):
        """G3 (5e200eb0): user `impl<T, const N: usize> Tr for [T; N]` (N only as a length),
        called on arrays of several lengths (0 too), through a generic fn, a trait argument
        `[T; N]` picking its impl; and `{}` of a `&dyn Tr` / `Box<dyn Tr>` with `Tr: Display`
        (G136). A const-generic struct and fn (out of G3's scope) only with --known-triggers."""
        if not self.m6_say(ctx, 2):
            return None
        fname = ctx.fn.name
        out = []
        c = self.r.randint(0, 5 if self.known_triggers else 4)
        if c == 0:
            t = self.pick(self.CG_TYS)
            n = self.r.randint(0, 7)
            a = ctx.fresh("cg")
            if n and self.chance(0.3):
                e, _ = self.expr(t, env, ctx, 2, True)
                out.append("%slet %s: [%s; %d] = [%s; %d];" % (pad, a, t, n, e, n))
            else:
                es = [self.expr(t, env, ctx, 2, True)[0] for _ in range(n)]
                out.append("%slet %s: [%s; %d] = [%s];" % (pad, a, t, n, ", ".join(es)))
            out.append('%sprintln!("%s cg {} {} {} {}", %s.total(), %s.width(), %s.mean(), cg_tot(&%s));' % (
                pad, fname, a, a, a, a))
        elif c == 1:
            n = self.r.randint(0, 6)
            a = ctx.fresh("cg")
            es = [self.expr("u8", env, ctx, 2, True)[0] for _ in range(n)]
            out.append("%slet %s: [u8; %d] = [%s];" % (pad, a, n, ", ".join(es)))
            out.append('%sprintln!("%s cg {} {}", %s.tag(), [%d; %d].tag());' % (pad, fname, a, self.r.randint(0, 255), self.r.randint(0, 5)))
        elif c == 2:
            n = self.r.randint(0, 4)
            if self.chance(0.5):
                items = ", ".join("String::from(%s)" % self.pick(self.FM_STRS) for _ in range(n))
                out.append('%sprintln!("%s cg {:?}", <Vec<String> as CgFrom<[String; %d]>>::from_arr([%s]));' % (pad, fname, n, items))
            else:
                t = self.pick(self.CG_TYS)
                es = [self.expr(t, env, ctx, 2, True)[0] for _ in range(n)]
                v = ctx.fresh("cg")
                out.append("%slet %s: Vec<%s> = Vec::from_arr([%s] as [%s; %d]);" % (pad, v, t, ", ".join(es), t, n))
                out.append('%sprintln!("%s cg {:?} {}", %s, %s.len());' % (pad, fname, v, v))
        elif c == 3:
            x, _ = self.expr("i32", env, ctx, 2, True)
            y, _ = self.expr("i32", env, ctx, 2, True)
            q = ctx.fresh("cg")
            out.append("%slet %s = CgPt(%s, %s);" % (pad, q, x, y))
            d = ctx.fresh("cg")
            out.append("%slet %s: &dyn CgNamed = &%s;" % (pad, d, q))
            out.append('%sprintln!("%s cg {} | {} | {}", %s, cg_show(%s), format!("{:<9}|", %s));' % (pad, fname, d, d, d))
        elif c == 4:
            v = ctx.fresh("cg")
            k = self.r.randint(0, 3)
            items = ", ".join("Box::new(CgPt(%d, %d))" % (self.r.randint(-99, 99), self.r.randint(-99, 99)) for _ in range(k))
            out.append("%slet %s: Vec<Box<dyn CgNamed>> = vec![%s];" % (pad, v, items))
            x = ctx.fresh("x")
            out.append('%sfor %s in &%s {' % (pad, x, v))
            out.append('%s    println!("%s cg {} {}", %s, %s.id());' % (pad, fname, x, x))
            out.append('%s}' % pad)
            out.append('%sprintln!("%s cg {}", %s.iter().map(|b| b.to_string()).collect::<Vec<String>>().join(";"));' % (pad, fname, v))
        else:
            # out of G3's scope ("unsupported" in rsc): a const-generic struct and fn
            b = ctx.fresh("cg")
            out.append("%slet mut %s: CgBuf<3> = CgBuf::new();" % (pad, b))
            out.append('%sprintln!("%s cg {} {} {:?}", %s.push(4), %s.cap(), cg_first([1u8, 2]));' % (pad, fname, b, b))
        return out

    NX_STRS = ['"a,b,,c,"', '","', '""', '"abcabc"', '"x;;y;"', '"\\u{e9},\\u{e9}"', '"aaaa"', '"ab, cd, "']

    def m7_s_nx(self, env, ctx, pad, ind):
        """Landed late in M6 (from d456bf54): const-generic fns (G209: N as a value, turbofish,
        N = 0), [T; N]::map (G158), slice == array (G197), TryFrom<&[T]> for [T; N] and
        &[T; N] (G152, G204), Wrapping (G174), Vec rotate_left/right and splice (G174),
        str split_terminator and match_indices (G174), a static mut counter (G169)."""
        if not self.m6_say(ctx, 2):
            return None
        fname = ctx.fn.name
        out = []
        c = self.r.randint(0, 7)
        t = self.pick(self.CG_TYS)
        n = self.r.randint(0, 6)
        lits = [self.m7_lit(t) for _ in range(n)]
        a = ctx.fresh("nx")
        if c == 0:
            if self.chance(0.5):
                es = [self.expr(t, env, ctx, 2, True)[0] for _ in range(n)]
            else:
                es = lits
            out.append("%slet %s: [%s; %d] = [%s];" % (pad, a, t, n, ", ".join(es)))
            f = "nx_fill::<%d>(%s)" % (self.r.randint(0, 4), self.expr("i32", env, ctx, 2, True)[0])
            tf = "nx_first::<%s, %d>(%s)" % (t, n, a) if self.chance(0.3) else "nx_first(%s)" % a
            out.append('%sprintln!("%s nx {:?} {} {:?}", %s, nx_len(&%s), %s);' % (pad, fname, tf, a, f))
        elif c == 1:
            out.append("%slet %s: [%s; %d] = [%s];" % (pad, a, t, n, ", ".join(lits)))
            k = self.m7_lit(t, small=True)
            x = ctx.fresh("x")
            m = self.pick(["%s.wrapping_mul(%s)" % (x, k), "%s ^ %s" % (x, k), "%s.wrapping_add(%s)" % (x, k),
                           "(%s as i64).wrapping_mul(3)" % x, "%s.count_ones()" % x])
            # (a wrapping sum: an overflow in core's Sum panics at core's location, std-lite's at its own)
            out.append('%sprintln!("%s nx {:?} {}", %s.map(|%s| %s), %s.map(|%s| %s as i64).iter().fold(0i64, |s, v| s.wrapping_add(*v)));' % (
                pad, fname, a, x, m, a, x, x))
        elif c == 2:
            out.append("%slet %s: [%s; %d] = [%s];" % (pad, a, t, n, ", ".join(lits)))
            k = self.r.randint(0, n)
            same = lits[:k] if self.chance(0.6) else [self.m7_lit(t) for _ in range(k)]
            rhs = "[%s]" % ", ".join(same) if k else "[0%s; 0]" % t
            v = ctx.fresh("nx")
            out.append("%slet %s: Vec<%s> = %s.to_vec();" % (pad, v, t, a))
            out.append('%sprintln!("%s nx {} {} {}", &%s[..%d] == %s, %s[..%d] == %s, &%s[%d..] == %s);' % (
                pad, fname, a, k, rhs, v, k, rhs, a, n - k, rhs))
        elif c == 3:
            out.append("%slet %s: [%s; %d] = [%s];" % (pad, a, t, n, ", ".join(lits)))
            i = self.r.randint(0, n)
            k = self.r.randint(0, 4)
            out.append('%sprintln!("%s nx {:?} {:?} {}", <[%s; %d]>::try_from(&%s[%d..]), <&[%s; %d]>::try_from(&%s[..]).ok(), <[%s; %d]>::try_from(&%s[..]).is_ok());' % (
                pad, fname, t, k, a, i, t, n if self.chance(0.6) else k, a, t, k, a))
        elif c == 4:
            ops = ["+", "-", "*"]
            x, y = self.expr(t, env, ctx, 2, True)[0], self.expr(t, env, ctx, 2, True)[0]
            w = ctx.fresh("nx")
            out.append("%slet %s = std::num::Wrapping(%s) %s std::num::Wrapping(%s);" % (pad, w, x, self.pick(ops), y))
            out.append('%sprintln!("%s nx {} {} {:?}", %s, (%s %s std::num::Wrapping(%s)).0, %s);' % (
                pad, fname, w, w, self.pick(ops), self.m7_lit(t), w))
        elif c == 5:
            out.append("%slet mut %s: Vec<%s> = vec![%s];" % (pad, a, t, ", ".join(lits)))
            out.append("%s%s.%s(%d);" % (pad, a, self.pick(["rotate_left", "rotate_right"]), self.r.randint(0, n)))
            lo = self.r.randint(0, n)
            hi = self.r.randint(lo, n)
            rep = [self.m7_lit(t) for _ in range(self.r.randint(0, 3))]
            g = ctx.fresh("nx")
            out.append("%slet %s: Vec<%s> = %s.splice(%d..%d, [%s]).collect();" % (pad, g, t, a, lo, hi, ", ".join(rep) if rep else ""))
            if not rep:
                out[-1] = out[-1].replace(", [])", ", Vec::<%s>::new())" % t)
            out.append('%sprintln!("%s nx {:?} {:?}", %s, %s);' % (pad, fname, a, g))
        elif c == 6:
            st = self.pick(self.NX_STRS)
            sep = self.pick(["','", "\";\"", "\"bc\"", "\"aa\"", "' '", "\", \""])
            out.append('%sprintln!("%s nx {:?} {:?}", %s.split_terminator(%s).collect::<Vec<&str>>(), %s.match_indices(%s).collect::<Vec<(usize, &str)>>());' % (
                pad, fname, st, sep, st, sep))
        else:
            k = self.r.randint(0, 9)
            out.append('%sprintln!("%s nx {} {}", nx_bump(%d), nx_bump(%s & 7));' % (pad, fname, k, self.expr("u32", env, ctx, 2, True)[0]))
        return out

    def m7_s_th(self, env, ctx, pad, ind):
        """std threads (in scope from M6's end): scoped threads over chunks (join in order,
        chunks_mut), commutative atomic ops (32-bit: the board has no 64-bit atomics),
        Arc<Mutex<Vec>> with spawn and join, mpsc (one ordered producer, or many collected and
        sorted), a moved Vec into spawn and its JoinHandle's result. Values come from the main
        thread; the threads only do wrapping arithmetic, so the output is deterministic."""
        if ctx.mult > 3 or not self.m6_say(ctx, 1):
            return None
        fname = ctx.fn.name
        out = []
        c = self.r.randint(0, 5)
        t = self.pick(self.CG_TYS)
        v, n = self.m7_vec(t, env, ctx, out, pad, n=self.r.randint(0, 6))
        k = self.r.randint(1, 4)
        x = ctx.fresh("x")
        f = self.pick(["%s.wrapping_mul(%s)" % (x, self.m7_lit(t, small=True)), "%s ^ %s" % (x, self.m7_lit(t, small=True)),
                       "%s.wrapping_add(%s)" % (x, self.m7_lit(t, small=True)), "%s.rotate_left(%d)" % (x, self.r.randint(0, 9))])
        sc = "std::thread::scope"
        if c == 0:
            r = ctx.fresh("th")
            out.append("%slet %s: Vec<i64> = %s(|s| {" % (pad, r, sc))
            out.append("%s    let hs: Vec<_> = %s.chunks(%d).map(|c| s.spawn(move || c.iter().fold(%s, |a, %s| a.wrapping_add((%s) as i64)))).collect();" % (
                pad, v, k, "0i64", x, re.sub(r"\b%s\b" % x, "(*%s)" % x, f)))
            out.append("%s    hs.into_iter().map(|h| h.join().unwrap()).collect()" % pad)
            out.append("%s});" % pad)
            out.append('%sprintln!("%s th {:?}", %s);' % (pad, fname, r))
        elif c == 1:
            at = self.pick(["i32", "u32"])
            a, b = ctx.fresh("th"), ctx.fresh("th")
            op1 = self.pick(["fetch_add", "fetch_sub", "fetch_xor", "fetch_or"])
            op2 = self.pick(["fetch_max", "fetch_min", "fetch_and", "fetch_add"])
            A = "std::sync::atomic::Atomic" + at[0].upper() + at[1:]
            o = "std::sync::atomic::Ordering::" + self.pick(["SeqCst", "Relaxed", "AcqRel"])
            out.append("%slet %s = %s::new(%s);" % (pad, a, A, self.m7_lit(at)))
            out.append("%slet %s = %s::new(%s);" % (pad, b, A, self.m7_lit(at)))
            out.append("%s%s(|s| {" % (pad, sc))
            out.append("%s    for %s in %s.iter() {" % (pad, x, v))
            out.append("%s        let (%s, %s) = (&%s, &%s);" % (pad, a, b, a, b))
            out.append("%s        s.spawn(move || {" % pad)
            out.append("%s            %s.%s((%s) as %s, %s);" % (pad, a, op1, re.sub(r"\b%s\b" % x, "(*%s)" % x, f), at, o))
            out.append("%s            %s.%s(*%s as %s, %s);" % (pad, b, op2, x, at, o))
            out.append("%s        });" % pad)
            out.append("%s    }" % pad)
            out.append("%s});" % pad)
            out.append('%sprintln!("%s th {} {:?}", %s.load(std::sync::atomic::Ordering::SeqCst), %s.into_inner());' % (pad, fname, a, b))
        elif c == 2:
            m = ctx.fresh("th")
            out.append("%slet %s = std::sync::Arc::new(std::sync::Mutex::new(Vec::<%s>::new()));" % (pad, m, t))
            out.append("%slet hs: Vec<_> = %s.iter().map(|%s| {" % (pad, v, x))
            out.append("%s    let (%s, %s) = (std::sync::Arc::clone(&%s), *%s);" % (pad, m, x, m, x))
            out.append("%s    std::thread::spawn(move || %s.lock().unwrap().push(%s))" % (pad, m, f))
            out.append("%s}).collect();" % pad)
            out.append("%sfor h in hs {" % pad)
            out.append("%s    h.join().unwrap();" % pad)
            out.append("%s}" % pad)
            g = ctx.fresh("th")
            out.append("%slet mut %s = %s.lock().unwrap().clone();" % (pad, g, m))
            out.append("%s%s.sort();" % (pad, g))
            out.append('%sprintln!("%s th {:?} {} {:?}", %s, std::sync::Arc::strong_count(&%s), %s.lock().unwrap().len());' % (pad, fname, g, m, m))
        elif c == 3:
            tx, rx = ctx.fresh("th"), ctx.fresh("th")
            out.append("%slet (%s, %s) = std::sync::mpsc::%s;" % (pad, tx, rx, self.pick(["channel::<%s>()" % t, "sync_channel::<%s>(%d)" % (t, self.r.randint(0, 3))])))
            if self.chance(0.5):
                out.append("%sfor %s in %s.iter() {" % (pad, x, v))
                out.append("%s    let (%s, %s) = (%s.clone(), *%s);" % (pad, tx, x, tx, x))
                out.append("%s    std::thread::spawn(move || %s.send(%s).unwrap());" % (pad, tx, f))
                out.append("%s}" % pad)
                out.append("%sdrop(%s);" % (pad, tx))
                g = ctx.fresh("th")
                out.append("%slet mut %s: Vec<%s> = %s.iter().collect();" % (pad, g, t, rx))
                out.append("%s%s.sort();" % (pad, g))
            else:
                w = ctx.fresh("th")
                out.append("%slet %s = %s.clone();" % (pad, w, v))
                out.append("%slet h = std::thread::spawn(move || {" % pad)
                out.append("%s    for %s in %s {" % (pad, x, w))
                out.append("%s        %s.send(%s).unwrap();" % (pad, tx, f))
                out.append("%s    }" % pad)
                out.append("%s});" % pad)
                g = ctx.fresh("th")
                out.append("%slet %s: Vec<%s> = %s.iter().collect();" % (pad, g, t, rx))
                out.append("%sh.join().unwrap();" % pad)
            out.append('%sprintln!("%s th {:?} {:?}", %s, %s.try_recv().is_err());' % (pad, fname, g, rx))
        elif c == 4:
            w = ctx.fresh("th")
            out.append("%slet %s = %s.clone();" % (pad, w, v))
            nm = self.chance(0.4)
            sp = 'std::thread::Builder::new().name(String::from("t%d")).spawn' % self.r.randint(0, 9) if nm else "std::thread::spawn"
            out.append("%slet h = %s(move || {" % (pad, sp))
            if nm:
                out.append("%s    let nm = std::thread::current().name().map(String::from);" % pad)
            else:
                out.append("%s    let nm: Option<String> = None;" % pad)
            out.append("%s    (%s.iter().map(|%s| %s).collect::<Vec<%s>>(), %s.len(), nm)" % (pad, w, x, re.sub(r"\b%s\b" % x, "(*%s)" % x, f), t, w))
            out.append("%s})%s;" % (pad, ".unwrap()" if nm else ""))
            out.append('%sprintln!("%s th {:?}", h.join().unwrap());' % (pad, fname))
        else:
            out.append("%s%s(|s| {" % (pad, sc))
            out.append("%s    for c in %s.chunks_mut(%d) {" % (pad, v, k))
            body = self.pick(["c.sort()", "c.reverse()", "for %s in c.iter_mut() { *%s = { let %s = *%s; %s }; }" % (x, x, x, x, f),
                              "c.rotate_left(c.len() / 2)"])
            out.append("%s        s.spawn(move || %s);" % (pad, body if not body.startswith("for") else "{ " + body + " }"))
            out.append("%s    }" % pad)
            out.append("%s});" % pad)
            out.append('%sprintln!("%s th {:?}", %s);' % (pad, fname, v))
        return out

    PA_STRS = ['""', '"/"', '"a"', '"a/"', '"a//b//"', '"./a"', '"."', '".."', '"a/.."', '"/a/./b/."', '".bashrc"',
               '"a.tar.gz"', '"a."', '"../x.y/"', '"//x"', '"dir/name.rs"', '"/usr/lib/libc.so.6"', '"x/y/"']

    def m7_pa_str(self, env, ctx):
        if self.chance(0.3):
            return 'format!("%s{}%s{}%s", %s, %s)' % (self.pick(["", "/", "d", "./"]), self.pick(["/", ".", "/f.", "//"]),
                                                     self.pick(["", ".rs", "/", ".a.b"]),
                                                     self.expr(self.pick(["u8", "i32"]), env, ctx, 2, True)[0],
                                                     self.expr(self.pick(["u8", "i16"]), env, ctx, 2, True)[0])
        return self.pick(self.PA_STRS)

    def m7_s_pa(self, env, ctx, pad, ind):
        """std::path (in scope from M6's end): Path's queries, components, PathBuf's push, pop,
        set_extension and set_file_name, with_*, comparisons and prefixes, collecting a PathBuf."""
        if not self.m6_say(ctx, 1):
            return None
        fname = ctx.fn.name
        out = []
        c = self.r.randint(0, 4)
        s, s2 = ctx.fresh("pa"), ctx.fresh("pa")
        out.append("%slet %s = %s;" % (pad, s, self.m7_pa_str(env, ctx)))
        out.append("%slet %s = %s;" % (pad, s2, self.m7_pa_str(env, ctx)))
        p = "std::path::Path::new(&%s)" % s
        q = "std::path::Path::new(&%s)" % s2
        if c == 0:
            out.append('%sprintln!("%s pa {:?} {:?} {:?} {:?} {} {} {:?}", %s.file_name(), %s.extension(), %s.file_stem(), %s.parent(), %s.is_absolute(), %s.components().count(), %s.has_root());' % (
                pad, fname, p, p, p, p, p, p, p))
        elif c == 1:
            out.append('%sprintln!("%s pa {:?} {:?}", %s.components().collect::<Vec<_>>(), %s.components().rev().map(|c| c.as_os_str()).collect::<Vec<_>>());' % (
                pad, fname, p, q))
        elif c == 2:
            b = ctx.fresh("pa")
            out.append("%slet mut %s = std::path::PathBuf::from(&%s);" % (pad, b, s))
            ops = []
            for _ in range(self.r.randint(1, 4)):
                o = self.r.randint(0, 3)
                if o == 0:
                    ops.append("%s.push(&%s);" % (b, s2))
                elif o == 1:
                    ops.append("let _ = %s.pop();" % b)
                elif o == 2:
                    ops.append('let _ = %s.set_extension("%s");' % (b, self.pick(["", "o", "tar.gz", "x"])))
                else:
                    ops.append('%s.set_file_name("%s");' % (b, self.pick(["z", "f.txt", ".e"])))
            out += [pad + o for o in ops]
            out.append('%sprintln!("%s pa {} {:?} {:?} {:?}", %s.display(), %s, %s.with_extension("md"), %s.with_file_name("w"));' % (pad, fname, b, b, b, b))
        elif c == 3:
            # (Path::strip_prefix: not in rsc's std yet, G265)
            sp = "%s.strip_prefix(&%s).ok()" % (p, s2) if self.known_triggers else "%s.parent()" % q
            out.append('%sprintln!("%s pa {} {} {} {:?} {:?} {:?}", %s == %s, %s.starts_with(&%s), %s.ends_with(&%s), %s.partial_cmp(%s), %s, %s.join(&%s));' % (
                pad, fname, p, q, p, s2, p, s2, p, q, sp, p, s2))
        else:
            ws = [self.pick(['"a"', '"b.c"', '"/"', '"usr"', '".."', '""']) for _ in range(self.r.randint(0, 4))]
            b = ctx.fresh("pa")
            out.append("%slet %s: std::path::PathBuf = [%s].iter().collect();" % (pad, b, ", ".join(ws) if ws else ""))
            if not ws:
                out[-1] = "%slet %s: std::path::PathBuf = Vec::<&str>::new().iter().collect();" % (pad, b)
            out.append('%sprintln!("%s pa [{:>12}] {:?} {:?} {}", %s.display(), %s.to_str(), %s.to_string_lossy(), %s.as_os_str().len());' % (pad, fname, b, b, b, b))
        return out

    RC_INTS = ["u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "usize"]

    def rc_types_get(self):
        """The program's layout types (made on first use): repr(C) structs over integers,
        bool, char, arrays, earlier repr(C) structs and repr-int enums; a repr(C) union of
        integer fields; repr(u8/i8/u16/i16/u32/i32) enums with explicit discriminants; a
        repr(transparent) newtype. Each struct has `mk(k: u8)` building a value from k."""
        if getattr(self, "rc_types", None) is not None:
            return self.rc_types
        ts = []
        for i in range(self.r.randint(1, 3)):
            rt = self.pick(["u8", "i8", "u16", "i16", "u32", "i32"])
            vs, v = [], None
            for j in range(self.r.randint(1, 4)):
                if v is None or self.chance(0.5):
                    lo, hi = max(imin(rt), -300), min(imax(rt) - 4, 70000)
                    v = self.r.randint(lo, hi)
                    while v in [x for _, x, _ in vs]:
                        v = self.r.randint(lo, hi)
                    vs.append(("V%d" % j, v, True))
                else:
                    v += 1
                    if v > imax(rt) or v in [x for _, x, _ in vs]:
                        break
                    vs.append(("V%d" % j, v, False))
            ts.append({"k": "enum", "name": "Re%d" % i, "rt": rt, "vs": vs})
        enums = [t["name"] for t in ts]
        for i in range(self.r.randint(1, 3)):
            fs = []
            for j in range(self.r.randint(1, 6)):
                c = self.r.randint(0, 9)
                prev = [t["name"] for t in ts if t["k"] == "struct"]
                if c <= 4:
                    ft = self.pick(self.RC_INTS)
                elif c == 5:
                    ft = self.pick(["bool", "char"])
                elif c == 6:
                    ft = "[%s; %d]" % (self.pick(["u8", "u16", "i32", "u64"]), self.r.randint(0, 5))
                elif c == 7 and prev:
                    ft = self.pick(prev)
                elif c == 8:
                    ft = self.pick(enums)
                else:
                    ft = self.pick(self.RC_INTS)
                fs.append(("f%d" % j, ft))
            ts.append({"k": "struct", "name": "Rc%d" % i, "fs": fs})
        ufs = [("u%d" % j, self.pick(["u32", "[u8; 4]", "u16", "i8", "[u16; 2]", "i32", "u64", "[u8; 3]"])) for j in range(self.r.randint(2, 4))]
        ts.append({"k": "union", "name": "Ru0", "fs": ufs})
        ts.append({"k": "tr", "name": "Rt0", "inner": self.pick(["u32", "i16", "u64", "[u8; 3]", "Rc0"])})
        self.rc_types = ts
        return ts

    def rc_get(self, name):
        return next(t for t in self.rc_types if t["name"] == name)

    def rc_mk(self, ft, k):
        """An expression of field type ft from the u8 expression k."""
        if ft in self.RC_INTS:
            return "(%s as %s).wrapping_mul(%d)" % (k, ft, self.r.randint(1, min(imax(ft), 300)))
        if ft == "bool":
            return "%s %% %d == 0" % (k, self.r.randint(2, 3))
        if ft == "char":
            return "char::from(%s)" % k
        if ft.startswith("["):
            et, n = ft[1:-1].split("; ")
            return "[%s as %s; %s]" % (k, et, n)
        t = self.rc_get(ft)
        if t["k"] == "enum":
            vs = t["vs"]
            return "match %s %% %d { %s }" % (k, len(vs), " ".join("%s => %s::%s," % (i if i < len(vs) - 1 else "_", ft, v[0]) for i, v in enumerate(vs)))
        return "%s::mk(%s.wrapping_add(%d))" % (ft, k, self.r.randint(1, 9))

    def rc_source(self):
        o = ["fn rc_off<T, F>(base: &T, f: &F) -> usize {\n    f as *const F as usize - base as *const T as usize\n}\n"]
        for t in self.rc_types:
            n = t["name"]
            if t["k"] == "enum":
                body = ", ".join("%s = %d" % (v, x) if ex else v for v, x, ex in t["vs"])
                o.append("#[repr(%s)]\n#[derive(Clone, Copy, Debug, PartialEq)]\nenum %s { %s }\n" % (t["rt"], n, body))
            elif t["k"] == "struct":
                o.append("#[repr(C)]\n#[derive(Clone, Copy, Debug)]\nstruct %s { %s }\n" % (n, ", ".join("%s: %s" % f for f in t["fs"])))
                o.append("impl %s {\n    fn mk(k: u8) -> %s {\n        %s { %s }\n    }\n}\n" % (
                    n, n, n, ", ".join("%s: %s" % (f, self.rc_mk(ft, "k")) for f, ft in t["fs"])))
            elif t["k"] == "union":
                o.append("#[repr(C)]\n#[derive(Clone, Copy)]\nunion %s { %s }\n" % (n, ", ".join("%s: %s" % f for f in t["fs"])))
            else:
                o.append("#[repr(transparent)]\n#[derive(Clone, Copy, Debug)]\nstruct %s(%s);\n" % (n, t["inner"]))
        return "\n".join(o)

    def m7_s_rc(self, env, ctx, pad, ind):
        """Layout (repr(C), repr(int) enums, a union, repr(transparent)): sizes, alignments,
        field offsets by pointer arithmetic, array strides, a union written through one field
        and read through the others, discriminant casts and back."""
        if not self.m6_say(ctx, 1):
            return None
        ts = self.rc_types_get()
        fname = ctx.fn.name
        out = []
        sz = lambda t: "std::mem::size_of::<%s>()" % t
        al = lambda t: "std::mem::align_of::<%s>()" % t
        k = self.expr("u8", env, ctx, 2, True)[0]
        structs = [t for t in ts if t["k"] == "struct"]
        c = self.r.randint(0, 5)
        v = ctx.fresh("rc")
        if c <= 1:
            t = self.pick(structs)
            n = t["name"]
            out.append("%slet mut %s = %s::mk(%s);" % (pad, v, n, k))
            if c == 0:
                offs = ", ".join("rc_off(&%s, &%s.%s)" % (v, v, f) for f, _ in t["fs"])
                out.append('%sprintln!("%s rc {} {} {:?} {:?}", %s, %s, %s, [%s]);' % (pad, fname, sz(n), al(n), v, offs))
            else:
                f, ft = self.pick(t["fs"])
                out.append("%s%s.%s = %s;" % (pad, v, f, self.rc_mk(ft, self.expr("u8", env, ctx, 2, True)[0])))
                out.append('%sprintln!("%s rc {:?} {:?}", %s, %s.%s);' % (pad, fname, v, v, f))
        elif c == 2:
            u = self.rc_get("Ru0")
            last, lt = self.pick(u["fs"])
            out.append("%slet mut %s = Ru0 { %s: %s };" % (pad, v, last, self.rc_mk(lt, k)))
            if self.chance(0.4):
                last, lt = self.pick(u["fs"])
                out.append("%s%s.%s = %s;" % (pad, v, last, self.rc_mk(lt, self.expr("u8", env, ctx, 2, True)[0])))
            # only fields no wider than the last write: their bytes are all initialized
            same = [h for h, ht in u["fs"] if self.rc_bytes(ht) <= self.rc_bytes(lt)]
            out.append('%sprintln!("%s rc {} {} {:?}", %s, %s, unsafe { (%s,) });' % (
                pad, fname, sz("Ru0"), al("Ru0"), ", ".join("%s.%s" % (v, h) for h in same)))
        elif c == 3:
            e = self.pick([t for t in ts if t["k"] == "enum"])
            n, rt = e["name"], e["rt"]
            ct = self.pick([rt, "i64"])
            vals = ", ".join("%s::%s as %s" % (n, vn, ct) for vn, _, _ in e["vs"])
            back = "match %s %% %d { %s }" % (k, len(e["vs"]) + 1, " ".join("%d => Some(%s::%s)," % (i, n, vn) for i, (vn, _, _) in enumerate(e["vs"])) + " _ => None,")
            out.append('%sprintln!("%s rc {} {} {} {:?} {:?}", %s, %s, %s, [%s], %s);' % (
                pad, fname, sz(n), sz("Option<%s>" % n), sz("[%s; 3]" % n), vals, back))
        elif c == 4:
            t = self.pick(structs)
            n = t["name"]
            m = self.r.randint(2, 4)
            out.append("%slet %s = [%s::mk(%s); %d];" % (pad, v, n, k, m))
            out.append('%sprintln!("%s rc {} {} {:?}", rc_off(&%s, &%s[%d]), %s, %s[%d]);' % (
                pad, fname, v, v, m - 1, sz("[%s; %d]" % (n, m)), v, self.r.randint(0, m - 1)))
        else:
            tr = self.rc_get("Rt0")
            inner = tr["inner"]
            iv = self.rc_mk(inner, k) if inner in self.RC_INTS or inner.startswith("[") else "Rc0::mk(%s)" % k
            out.append("%slet %s = Rt0(%s);" % (pad, v, iv))
            out.append('%sprintln!("%s rc {} {} {} {:?}", %s, %s, rc_off(&%s, &%s.0), %s);' % (
                pad, fname, sz("Rt0") + " == " + sz(inner), al("Rt0") + " == " + al(inner), v, v, v))
        return out

    def rc_bytes(self, t):
        if t.startswith("["):
            et, n = t[1:-1].split("; ")
            return bits(et) // 8 * int(n)
        return bits(t) // 8

    NX_SRC = """fn nx_first<T: Copy, const N: usize>(a: [T; N]) -> Option<(T, T)> {
    if N == 0 { None } else { Some((a[0], a[N - 1])) }
}

fn nx_len<T, const N: usize>(a: &[T; N]) -> usize {
    a.len() * 10 + N
}

fn nx_fill<const N: usize>(x: i32) -> [i32; N] {
    [x; N]
}

static mut NX_COUNT: u32 = 0;

fn nx_bump(k: u32) -> u32 {
    unsafe {
        NX_COUNT += k;
        NX_COUNT
    }
}
"""

    CG_SRC = """trait CgSum {
    fn total(&self) -> i64;
    fn width(&self) -> usize;
    fn mean(&self) -> i64 {
        if self.width() == 0 { 0 } else { self.total() / self.width() as i64 }
    }
}

impl<T: Copy + Into<i64>, const N: usize> CgSum for [T; N] {
    fn total(&self) -> i64 {
        let mut t = 0i64;
        for x in self.iter() {
            t = t.wrapping_add((*x).into());
        }
        t
    }
    fn width(&self) -> usize {
        self.len()
    }
}

trait CgTag {
    fn tag(&self) -> String;
}

impl<const N: usize> CgTag for [u8; N] {
    fn tag(&self) -> String {
        format!("b{}:{}", self.len(), self.total())
    }
}

trait CgFrom<A> {
    fn from_arr(a: A) -> Self;
}

impl<T: Clone, const N: usize> CgFrom<[T; N]> for Vec<T> {
    fn from_arr(a: [T; N]) -> Vec<T> {
        let mut v = Vec::new();
        for x in a.iter() {
            v.push(x.clone());
        }
        v
    }
}

fn cg_tot<T: CgSum>(x: &T) -> i64 {
    x.total().wrapping_add(x.mean())
}

trait CgNamed: std::fmt::Display {
    fn id(&self) -> u32;
}

struct CgPt(i32, i32);

impl std::fmt::Display for CgPt {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "({}, {})", self.0, self.1)
    }
}

impl CgNamed for CgPt {
    fn id(&self) -> u32 {
        (self.0 as u32) ^ 7
    }
}

fn cg_show(n: &dyn CgNamed) -> String {
    format!("{} #{} [{:>12}]", n, n.id(), n)
}
"""

    CG_KT_SRC = """struct CgBuf<const N: usize> {
    d: [u8; N],
    n: usize,
}

impl<const N: usize> CgBuf<N> {
    fn new() -> Self {
        CgBuf { d: [0; N], n: 0 }
    }
    fn push(&mut self, x: u8) -> bool {
        if self.n < N {
            self.d[self.n] = x;
            self.n += 1;
            true
        } else {
            false
        }
    }
    fn cap(&self) -> usize {
        N
    }
}

fn cg_first<T: Copy, const N: usize>(a: [T; N]) -> Option<(T, T)> {
    if N == 0 { None } else { Some((a[0], a[N - 1])) }
}
"""

    def m7_s_peek(self, env, ctx, pad, ind):
        if not self.m6_say(ctx, 3):
            return None
        out = []
        it = self.m7_chain(env, ctx, out, pad, 2)
        if it.item[0] == "m":
            return None
        p = ctx.fresh("it")
        out.append("%slet mut %s = %s.peekable();" % (pad, p, self.m7_fix(it.code, False)))
        out.append('%sprintln!("%s pk {:?}", %s.peek());' % (pad, ctx.fn.name, p))
        out.append('%sprintln!("%s pk {:?} {:?}", %s.next(), %s.peek());' % (pad, ctx.fn.name, p, p))
        out.append('%sprintln!("%s pk {}", %s.count());' % (pad, ctx.fn.name, p))
        return out

    def m7_s_for(self, env, ctx, pad, ind):
        """for over an iterator, &v, &mut v or v; the body is ordinary statements, with every
        outer local read only (the iterator's closures may borrow them)."""
        out = []
        c = self.wpick([(4, "chain"), (2, "ref"), (2, "mut"), (2, "val"), (1, "enum")])
        lab = self.loop_label(ctx)
        x = ctx.fresh("x")
        t = self.m7_ty()
        v = None
        pre = []
        head = None
        if c in ("chain", "enum"):
            it = self.m7_chain(env, ctx, out, pad, 3 if c == "chain" else 2)
            if it.item[0] == "m":
                return None
            it.code, n = self.m7_fix(it.code, False), it.n
            var = Var(x, it.item[1] if it.item[0] == "v" else ("ref", it.item[1]), False, True)
            pat, ty = x, self.m7_item_ty(it.item)
            if c == "enum":
                i = ctx.fresh("i")
                env.add(Var(i, "usize", False, True))
                it.code += ".enumerate()"
                pat, ty = "(%s, %s)" % (i, x), "(usize, %s)" % ty
            if self.chance(0.25):
                # a while let over next() in place of the for
                j = ctx.fresh("it")
                out.append("%slet mut %s = %s;" % (pad, j, it.code))
                head = "%s%swhile let Some(%s) = %s.next() {" % (pad, (lab + ": ") if lab else "", pat, j)
            else:
                x, src = pat, it.code
        else:
            if self.chance(0.35):  # an array: IntoIterator by value, &a, &mut a
                n = self.r.randint(1, 6)
                v = ctx.fresh("w")
                out.append("%slet mut %s: [%s; %d] = [%s];" % (pad, v, t, n, ", ".join(self.m7_lit(t) for _ in range(n))))
            else:
                v, n = self.m7_vec(t, env, ctx, out, pad)
            src = {"ref": "&%s", "mut": "&mut %s", "val": "%s"}[c] % v
            if c == "mut" and self.chance(0.25):  # through a &mut local
                rv = ctx.fresh("r")
                out.append("%slet %s = &mut %s;" % (pad, rv, v))
                src = rv
            var = Var(x, {"ref": ("ref", t), "mut": ("mut", t), "val": t}[c], False, True)
        env.frozen |= set(w.name for w in env.vars())
        head = head or "%s%sfor %s in %s {" % (pad, (lab + ": ") if lab else "", x, src)
        if c == "mut":
            pre.append("%s    *%s = %s;" % (pad, var.name, self.m6_body(t, env, ctx, 2, [(var.name, ("mut", t))], mult=max(1, n),
                                                                    ret=False, focus=0.7)[0]))
        out += self.loop_body(env, ctx, ind, head, n, var, lab, "for", pre)
        if v and c != "val" and self.m6_say(ctx):
            out.append('%sprintln!("%s fv {:?}", %s);' % (pad, ctx.fn.name, v))
        return out

    def m7_s_sort(self, env, ctx, pad, ind):
        """sort, sort_unstable, sort_by, sort_by_key, retain, dedup, reverse on a Vec."""
        if not self.m6_say(ctx, 2):
            return None
        out = []
        t = self.m7_ty()
        v, n = self.m7_vec(t, env, ctx, out, pad, self.r.randint(0, 12))
        # sort_unstable_by/_by_key: rsc forwards them to the stable sort; past 20 elements the
        # order of equal keys may differ from rustc's ipnsort (unspecified, a known difference)
        assert n <= 20, n
        a, b = ctx.fresh("x"), ctx.fresh("x")
        for _ in range(self.r.randint(1, 3)):
            c = self.wpick([(2, "sort"), (1, "unstable"), (2, "by"), (2, "bykey"), (2, "retain"), (1, "dedup"),
                            (1, "reverse"), (1, "count"), (1, "unstable_by"), (1, "unstable_bykey")])
            unst = c.startswith("unstable_")
            if unst:
                c = c[len("unstable_"):]
            srt = "sort_unstable" if unst else "sort"
            if c == "sort":
                out.append("%s%s.sort();" % (pad, v))
            elif c == "unstable":
                out.append("%s%s.sort_unstable();" % (pad, v))
            elif c == "by":
                kt = self.m7_ty()
                ka, _ = self.m6_body(kt, env, ctx, 2, [(a, ("ref", t))], mult=n * 4, ret=False, focus=0.7)
                # the variable, not a field of that name (`.x2`, `x2: ..` in a struct literal)
                kb = re.sub(r"(?<![.\w])%s\b(?!\s*:(?!:))" % a, b, ka)
                if self.chance(0.4):
                    out.append("%s%s.%s_by(|%s, %s| %s.cmp(%s));" % (pad, v, srt, a, b, self.pick([a, b]), b if self.chance(0.5) else a))
                else:
                    out.append("%s%s.%s_by(|%s, %s| (%s).cmp(&(%s)));" % (pad, v, srt, a, b, ka, kb))
            elif c == "bykey":
                kt = self.m7_ty()
                out.append("%s%s.%s_by_key(%s);" % (pad, v, srt, self.m7_cl(kt, ("r", t), False, env, ctx, n * 4, direct=True)))
            elif c == "retain":
                out.append("%s%s.retain(%s);" % (pad, v, self.m7_bool_cl(("v", t), True, env, ctx, n, direct=True)))
            elif c == "dedup":
                out.append("%s%s.dedup();" % (pad, v))
            elif c == "reverse":
                out.append("%s%s.reverse();" % (pad, v))
            elif n <= 20:
                # comparisons as rustc's, in its order, up to 20 elements (std/README.md)
                cn = ctx.fresh("x")
                out.append("%slet mut %s = 0u32;" % (pad, cn))
                out.append("%s%s.sort_by(|%s, %s| { %s += 1; %s.cmp(%s) });" % (pad, v, a, b, cn, b, a))
                out.append('%sprintln!("%s cmp {}", %s);' % (pad, ctx.fn.name, cn))
        out.append('%sprintln!("%s so {:?}", %s);' % (pad, ctx.fn.name, v))
        return out

    def m7_s_map(self, env, ctx, pad, ind):
        """A HashMap filled by insert, entry().or_insert(_with), and_modify, read by get,
        contains_key, remove and iteration; printed only sorted or as order-free sums."""
        if not self.m6_say(ctx, 4):
            return None
        out = []
        fname = ctx.fn.name
        kt = self.pick(["u8", "i32", "u32", "usize"])
        vt = self.pick(["i32", "u64", "u16"])
        msk = {"i32": "0x3fff_ffff", "u64": "0x3fff_ffff_ffff_ffff", "u16": "0x3fff"}[vt]  # (rsc has no wrapping_add)
        m = ctx.fresh("hm")
        out.append("%slet mut %s: HashMap<%s, %s> = HashMap::new();" % (pad, m, kt, vt))
        it = self.m7_chain(env, ctx, out, pad, 2)
        if it.item[0] == "m":
            return None
        x = ctx.fresh("x")
        xv = Var(x, it.item[1] if it.item[0] == "v" else ("ref", it.item[1]), False, True)
        key = "((%s as u8) & 7) as %s" % (self.m7_val(it) % x, kt)
        it.code = self.m7_fix(it.code, False)
        if self.chance(0.75):
            out.append("%sfor %s in %s {" % (pad, x, it.code))
        else:  # a while let over next()
            j = ctx.fresh("it")
            out.append("%slet mut %s = %s;" % (pad, j, it.code))
            out.append("%swhile let Some(%s) = %s.next() {" % (pad, x, j))
        env.push()
        env.loopdepth += 1  # a loop body: nothing from outside it moves in it
        env.add(xv)
        ctx.mult *= max(1, it.n)
        for _ in range(self.r.randint(1, 3)):
            c = self.wpick([(2, "insert"), (2, "entry"), (1, "with"), (1, "modify"), (1, "remove")])
            val, _ = self.expr(vt, env, ctx, 2, True)
            if c == "insert":
                if self.m6_say(ctx):
                    out.append('%s    println!("%s ins {:?}", %s.insert(%s, %s));' % (pad, fname, m, key, val))
            elif c == "entry":
                e = ctx.fresh("x")
                out.append("%s    let %s = %s.entry(%s).or_insert(%s);" % (pad, e, m, key, self.m7_lit(vt)))
                out.append("%s    *%s = (*%s & %s) + ((%s) & %s);" % (pad, e, e, msk, val, msk))
            elif c == "with":
                body, _ = self.m6_body(vt, env, ctx, 2, [], ret=False, focus=0.7)
                out.append("%s    %s.entry(%s).or_insert_with(|| %s);" % (pad, m, key, body))
            elif c == "modify":
                y = ctx.fresh("x")
                out.append("%s    %s.entry(%s).and_modify(|%s| *%s = (*%s & (%s >> 2)) * 3).or_insert(%s);" % (
                    pad, m, key, y, y, y, msk, val))
            else:
                if self.m6_say(ctx):
                    out.append('%s    println!("%s rm {:?}", %s.remove(&(%s)));' % (pad, fname, m, key))
        ctx.mult //= max(1, it.n)
        env.loopdepth -= 1
        env.pop()
        out.append("%s}" % pad)
        q = self.int_lit(kt, self.r.randint(0, 7))
        out.append('%sprintln!("%s hm {} {:?} {}", %s.len(), %s.get(&%s), %s.contains_key(&%s));' % (pad, fname, m, m, q, m, q))
        ps = ctx.fresh("w")
        c = self.r.randint(0, 3)
        if c == 0:
            out.append("%slet mut %s: Vec<(%s, %s)> = %s.iter().map(|(a, b)| (*a, *b)).collect();" % (pad, ps, kt, vt, m))
        elif c == 1:
            out.append("%sfor (_, v) in %s.iter_mut() {" % (pad, m))
            out.append("%s    *v = (*v & %s) + 1;" % (pad, msk))
            out.append("%s}" % pad)
            out.append("%slet mut %s: Vec<(%s, %s)> = %s.into_iter().collect();" % (pad, ps, kt, vt, m))
        elif c == 2:
            out.append("%slet mut %s: Vec<%s> = %s.keys().copied().collect();" % (pad, ps, kt, m))
        else:
            s = ctx.fresh("x")
            out.append("%slet mut %s = 0u64;" % (pad, s))
            out.append("%sfor (k, v) in &%s {" % (pad, m))
            out.append("%s    %s += *k as u64 * 1000 + (*v as u64 & 0xffff);" % (pad, s))
            out.append("%s}" % pad)
            out.append("%slet mut %s: Vec<u64> = vec![%s, %s.values().map(|v| *v as u64 & 0xffff).sum::<u64>()];" % (pad, ps, s, m))
        out.append("%s%s.sort();" % (pad, ps))
        out.append('%sprintln!("%s hm {:?}", %s);' % (pad, fname, ps))
        return out

    def m7_s_drop(self, env, ctx, pad, ind):
        """Tk (and Tw) values in a Vec, consumed partway through adapters: which drop when."""
        if not self.m6_say(ctx, 14):
            return None
        out = []
        fname = ctx.fn.name
        n = self.r.randint(0, 6)
        v = ctx.fresh("w")
        if self.chance(0.15):
            ws = ["Tw { a: Tk { id: %d }, b: Tk { id: %d }, n: %d }" % (self.m6_tk(), self.m6_tk(), self.r.randint(0, 9))
                  for _ in range(n)]
            out.append("%slet %s: Vec<Tw> = vec![%s];" % (pad, v, ", ".join(ws)))
            f = self.pick(["a", "b"])
            out.append("%slet %s: Vec<Tk> = %s.into_iter().map(|w| w.%s).collect();" % (pad, v + "k", v, f))
            out.append('%sprintln!("%s tw {:?}", %s.iter().map(|t| t.id).collect::<Vec<u32>>());' % (pad, fname, v + "k"))
            return out
        if self.chance(0.5):
            base = self.m6_tk()
            self.tkid += n
            out.append("%slet mut %s: Vec<Tk> = (%du32..%du32).map(|i| Tk { id: i }).collect();" % (pad, v, base, base + n))
        else:
            out.append("%slet mut %s: Vec<Tk> = vec![%s];" % (pad, v, ", ".join(self.m6_tk_lit() for _ in range(n))))
        j = self.r.randint(0, 4)
        m = self.r.randint(0, 4)
        c = self.r.randint(0, 18)
        cnd = "t.id %% %d == %d" % (self.r.randint(2, 3), self.r.randint(0, 1))
        if c == 0:
            i = ctx.fresh("it")
            out.append("%slet mut %s = %s.into_iter();" % (pad, i, v))
            out.append('%sprintln!("%s dr {:?}", %s.next().map(|t| t.id));' % (pad, fname, i))
            out.append("%sdrop(%s);" % (pad, i))
        elif c == 1:
            out.append('%sprintln!("%s dr {}", %s.into_iter().filter(|t| %s).count());' % (pad, fname, v, cnd))
        elif c == 2:
            out.append("%slet f = %s.into_iter().find(|t| %s);" % (pad, v, cnd))
            out.append('%sprintln!("%s dr {:?}", match &f { Some(t) => t.id, None => 0 });' % (pad, fname))
        elif c == 3:
            out.append('%sprintln!("%s dr {:?}", %s.into_iter().nth(%d).map(|t| t.id));' % (pad, fname, v, j))
        elif c == 4:
            out.append('%sprintln!("%s dr {:?}", %s.into_iter().skip(%d).take(%d).map(|t| t.id).collect::<Vec<u32>>());' % (
                pad, fname, v, j, m))
        elif c == 5:
            out.append('%s%s.into_iter().rev().take(%d).for_each(|t| println!("%s dr {}", t.id));' % (pad, v, j, fname))
        elif c == 6:
            out.append("%s%s.retain(|t| %s);" % (pad, v, cnd))
            out.append('%sprintln!("%s dr {}", %s.len());' % (pad, fname, v))
        elif c == 7:
            out.append("%s%s.sort_by_key(|t| (t.id * 7) %% 5);" % (pad, v))
            out.append('%sprintln!("%s dr {:?}", %s.iter().map(|t| t.id).collect::<Vec<u32>>());' % (pad, fname, v))
        elif c == 8:
            w = ctx.fresh("w")
            out.append("%slet %s: Vec<Tk> = vec![%s];" % (pad, w, ", ".join(self.m6_tk_lit() for _ in range(self.r.randint(0, 4)))))
            out.append('%sprintln!("%s dr {}", %s.into_iter().zip(%s.into_iter()).take(%d).count());' % (pad, fname, v, w, j))
        elif c == 9:
            w = ctx.fresh("w")
            out.append("%slet %s: Vec<Tk> = vec![%s];" % (pad, w, ", ".join(self.m6_tk_lit() for _ in range(self.r.randint(0, 4)))))
            out.append('%sprintln!("%s dr {}", %s.into_iter().chain(%s.into_iter()).skip(%d).take(%d).map(|t| t.id).sum::<u32>());' % (
                pad, fname, v, w, j, m))
        elif c == 10:
            i = ctx.fresh("it")
            out.append("%slet mut %s = %s.into_iter().peekable();" % (pad, i, v))
            out.append('%sprintln!("%s dr {:?}", %s.peek().map(|t| t.id));' % (pad, fname, i))
            out.append("%sdrop(%s);" % (pad, i))
        elif c == 11:
            out.append("%sfor t in %s {" % (pad, v))
            out.append("%s    if %s {" % (pad, cnd))
            out.append("%s        break;" % pad)
            out.append("%s    }" % pad)
            out.append('%s    println!("%s dr {}", t.id);' % (pad, fname))
            out.append("%s}" % pad)
        elif c == 12:
            out.append('%sprintln!("%s dr {:?}", %s.into_iter().last().map(|t| t.id));' % (pad, fname, v))
        elif c == 13:
            out.append('%sprintln!("%s dr {:?}", %s.into_iter().%s(|t| t.id %% 3).map(|t| t.id));' % (
                pad, fname, v, self.pick(["max_by_key", "min_by_key"])))
        elif c == 14:
            out.append('%sprintln!("%s dr {:?}", %s.into_iter().map(|t| t.id + 1).collect::<Vec<u32>>());' % (pad, fname, v))
        elif c == 15:
            w = ctx.fresh("w")
            out.append("%slet %s: Vec<Tk> = %s.into_iter().filter_map(|t| if %s { Some(t) } else { None }).collect();" % (
                pad, w, v, cnd))
            out.append('%sprintln!("%s dr {}", %s.len());' % (pad, fname, w))
        elif c in (17, 18):
            # an array of Tk by value: the rest drops with the array's IntoIter
            ta = ctx.fresh("ta")
            out.append("%slet %s: [Tk; %d] = [%s];" % (pad, ta, n, ", ".join(self.m6_tk_lit() for _ in range(n))))
            if c == 17:
                out.append("%sfor t in %s {" % (pad, ta))
                out.append("%s    if %s {" % (pad, cnd))
                out.append("%s        break;" % pad)
                out.append("%s    }" % pad)
                out.append('%s    println!("%s da {}", t.id);' % (pad, fname))
                out.append("%s}" % pad)
            else:
                out.append('%sprintln!("%s da {:?}", %s.into_iter().skip(%d).take(%d).map(|t| t.id).collect::<Vec<u32>>());' % (
                    pad, fname, ta, j, m))
        else:
            i = ctx.fresh("it")
            out.append("%slet mut %s = %s.into_iter();" % (pad, i, v))
            out.append("%slet %s: Vec<Tk> = %s.by_ref().take(%d).collect();" % (pad, i + "a", i, j))
            out.append('%sprintln!("%s dr {} {}", %s.len(), %s.count());' % (pad, fname, i + "a", i))
        out.append('%sprintln!("%s dr end");' % (pad, fname))
        return out

    def gen_globals(self):
        """consts and statics of literal values: read-only, not parameter-derived."""
        self.globals = []
        self.global_src = []
        self.const_mode = True
        for i in range(self.r.randint(0, 4)):
            t = self.value_ty(1) if self.chance(0.6) else ("arr", self.scalar_ty(), self.r.randint(2, 40))
            if not self.const_ok(t):
                continue
            name = ("C%d" if self.chance(0.6) else "G%d") % i
            e = self.lit_expr(t, Env(), None, False) if not isinstance(t, str) else self.lit(t, False)
            self.global_src.append("%s %s: %s = %s;" % ("const" if name[0] == "C" else "static", name, self.p.rs(t), e))
            self.globals.append(Var(name, t, False, False))
        # associated consts: impl S { const KN: T = ..; }, used as S::KN
        for sname in sorted(self.p.structs):
            if self.chance(0.3):
                t = self.scalar_ty() if self.chance(0.7) else self.value_ty(1)
                if not self.const_ok(t):
                    continue
                name = "K%d" % len(self.globals)
                e = self.lit_expr(t, Env(), None, False) if not isinstance(t, str) else self.lit(t, False)
                self.global_src += ["impl %s {" % sname, "    const %s: %s = %s;" % (name, self.p.rs(t), e), "}"]
                self.globals.append(Var("%s::%s" % (sname, name), t, False, False))
        self.const_mode = False
        if self.global_src:
            self.global_src.append("")

    def const_ok(self, t):
        """No enum without a non-struct variant (struct variants are out of consts)."""
        k = kind(t)
        if k == "en":
            return any(vk != "rec" for _, vk, _ in self.p.enums[t[1]]) and all(
                self.const_ok(x) for _, vk, p in self.p.enums[t[1]] if vk != "rec" for _, x in p)
        if k == "tup":
            return all(self.const_ok(x) for x in t[1:])
        if k in ("arr", "opt", "pair"):
            return self.const_ok(t[1])
        if k == "res":
            return self.const_ok(t[1]) and self.const_ok(t[2])
        if k == "st":
            return all(self.const_ok(ft) for _, ft in self.p.structs[t[1]][1])
        return True

    def emit_types(self):
        o = []
        for name in sorted(self.p.structs):
            ts, fields = self.p.structs[name]
            o.append(self.value_derives(name, True))
            if ts:
                o.append("struct %s(%s);" % (name, ", ".join(self.p.rs(t) for _, t in fields)))
            else:
                o.append("struct %s {" % name)
                for f, t in fields:
                    o.append("    %s: %s," % (f, self.p.rs(t)))
                o.append("}")
            o.append("")
        for name in sorted(self.p.enums):
            o.append(self.value_derives(name, False))
            o.append("enum %s {" % name)
            ds = self.p.discs.get(name)
            dflt = name in self.default_types
            for j, (v, k, payload) in enumerate(self.p.enums[name]):
                if k == "unit":
                    o.append("    %s%s%s," % ("#[default] " if dflt else "", v, " = %d" % ds[j] if ds and ds[j] is not None else ""))
                    dflt = False
                elif k == "tup":
                    o.append("    %s(%s)," % (v, ", ".join(self.p.rs(t) for _, t in payload)))
                else:
                    o.append("    %s { %s }," % (v, ", ".join("%s: %s" % (f, self.p.rs(t)) for f, t in payload)))
            o.append("}")
            o.append("")
        return o

    # -- literals ------------------------------------------------------
    def int_value(self, t):
        lo, hi = imin(t), imax(t)
        c = self.r.randint(0, 9)
        if c == 0:
            v = self.pick([lo, hi, lo + 1, hi - 1, 0, 1, -1 if signed(t) else 2])
        elif c == 1:
            b = self.r.randint(0, bits(t) - 1)
            v = (1 << b) + self.pick([-1, 0, 1])
            if signed(t) and self.chance(0.4):
                v = -v
        elif c <= 5:
            v = self.r.randint(-20 if signed(t) else 0, 100)
        else:
            v = self.r.randint(lo, hi)
        return max(lo, min(hi, v))

    def int_lit(self, t, v=None, suffix=True):
        if v is None:
            v = self.int_value(t)
        if v == imin(t) and signed(t) and self.chance(0.5):
            return "%s::MIN" % t
        if v == imax(t) and self.chance(0.4):
            return "%s::MAX" % t
        sfx = t if suffix or self.chance(0.2) else ""
        if v >= 0 and self.chance(0.15):
            s = "0x%x" % v if self.chance(0.7) else "0b%s" % bin(v)[2:]
            if sfx:
                s += sfx
            return s
        s = str(abs(v))
        if len(s) > 4 and self.chance(0.3):
            # 1_000_000
            rev = s[::-1]
            s = "_".join(rev[i:i + 3] for i in range(0, len(rev), 3))[::-1]
        s += sfx
        return "-" + s if v < 0 else s

    def float_lit(self, t, suffix=True):
        if self.ord and self.chance(0.04):
            return "%s::NAN" % t  # partial_cmp gives None, every < false
        c = self.r.randint(0, 6)
        if c == 0:
            s = self.pick(["0.0", "-0.0", "1.0", "-1.0", "0.5", "0.1", "2.0", "100.0", "1e10", "1e-7",
                           "3.14159", "-2.5e3", "65536.0", "0.3", "1.5e-3", "16777217.0", "4294967296.0"])
        elif c <= 3:
            s = "%d.%d" % (self.r.randint(-100, 100), self.r.randint(0, 999))
        elif c <= 5:
            s = repr(round(self.r.uniform(-1e6, 1e6), self.r.randint(0, 6)))
        else:
            s = "%d.%de%d" % (self.r.randint(1, 9), self.r.randint(0, 99), self.r.randint(-30 if t == "f32" else -200, 30 if t == "f32" else 200))
        if "e" not in s and "." not in s:
            s += ".0"
        if suffix or (t == "f32" and self.chance(0.5)):
            s += t
        return s

    CHARS = ["'a'", "'z'", "'A'", "'Q'", "'0'", "'9'", "' '", "'_'", "'\\n'", "'\\t'", "'\\''", "'\\\\'", "'\"'",
             "'\\u{e9}'", "'\\u{3bb}'", "'\\u{1F600}'", "'\\0'", "'~'", "'\\u{7f}'", "'\\u{ff}'", "'\\u{10ffff}'", "'\\r'"]
    STRS = ['"hello"', '""', '"a"', '"rsc"', '"tab\\there"', '"quote\\"q"', '"caf\\u{e9}"', '"line\\nbreak"',
            '"0123456789"', '"x y z"', '"\\u{1F600}!"', '"back\\\\slash"', '"ABCdef"']

    def lit(self, t, suffix=True):
        k = kind(t)
        if is_int(t):
            return self.int_lit(t, suffix=suffix)
        if is_float(t):
            return self.float_lit(t, suffix=suffix)
        if t == "bool":
            return self.pick(["true", "false"])
        if t == "char":
            return self.pick(self.CHARS)
        if t == "str":
            return self.pick(self.STRS)
        raise ValueError(t)

    # -- expressions ---------------------------------------------------
    # expr(t, env, ctx, d) returns (code, opaque). opaque: depends on a parameter or a call,
    # so that rustc's const lints can't evaluate it.

    def vars_of(self, env, t, mutable=False):
        out = []
        for v in env.vars():
            if mutable and (not v.mut or v.name in env.frozen):
                continue
            if v.ty == t:
                out.append(v)
        return out

    def places(self, env, t, ctx, mutable=False, depth=0):
        """Readable (or assignable) places of type t: (code, opaque)."""
        res = []
        for v in env.vars():
            if mutable and (v.name in env.frozen):
                continue
            self._places_from(v.name, v.ty, v, t, res, mutable, env, ctx, 0)
        return res

    def _places_from(self, code, vt, v, t, res, mutable, env, ctx, d):
        k = kind(vt)
        base_ok = not mutable or v.mut
        if vt == t and base_ok and d > 0 or (vt == t and base_ok and k not in ("ref", "mut", "sl", "msl")):
            res.append((code, v.opaque))
        if d > 3:
            return
        if k == "ref" or k == "mut":
            if mutable and k == "ref":
                return
            inner = vt[1]
            dcode = "(*%s)" % code if d == 0 and self.chance(0.3) else code
            if inner == t:
                res.append(("*" + code if d == 0 else "(*%s)" % code, v.opaque))
            if kind(inner) in ("st", "tup", "arr", "d", "h", "pair"):
                self._fields(dcode, inner, v, t, res, mutable or k == "mut", env, ctx, d + 1, through_ref=True, can_write=(k == "mut"))
            return
        if k in ("sl", "msl"):
            if mutable and k == "sl":
                return
            if vt[1] == t or kind(vt[1]) in ("st", "tup", "arr"):
                idx = self.index_expr(env, ctx, "%s.len()" % code, None)
                if idx is not None:
                    ic = "%s[%s]" % (code, idx)
                    if vt[1] == t:
                        res.append((ic, True))
                    if d < 2:
                        self._fields(ic, vt[1], v, t, res, mutable, env, ctx, d + 1, through_ref=True, can_write=(k == "msl"))
            return
        if k in ("st", "tup", "arr", "d", "h", "pair"):
            self._fields(code, vt, v, t, res, mutable, env, ctx, d + 1, through_ref=False, can_write=v.mut)

    def _fields(self, code, vt, v, t, res, mutable, env, ctx, d, through_ref, can_write):
        if mutable and not can_write:
            return
        k = kind(vt)
        subs = []
        if k == "st":
            ts, fields = self.p.structs[vt[1]]
            subs = [("%s.%s" % (code, f), ft) for f, ft in fields]
        elif k == "tup":
            subs = [("%s.%d" % (code, i), ft) for i, ft in enumerate(vt[1:])]
        elif k in ("d", "h"):
            subs = [("%s.%s" % (code, f), ft) for f, ft in self.p.ncs[vt[1]][1]]
        elif k == "pair":
            subs = [("%s.a" % code, vt[1]), ("%s.b" % code, vt[1])]
        elif k == "arr":
            if d > 2:
                return
            idx = self.index_expr(env, ctx, None, vt[2], exclude=v.name)
            if idx is None:
                return
            subs = [("%s[%s]" % (code, idx), vt[1])]
        for sc, st in subs:
            if st == t:
                res.append((sc, v.opaque))
            if kind(st) in ("st", "tup", "arr", "d", "h", "pair") and d < 3:
                self._fields(sc, st, v, t, res, mutable, env, ctx, d + 1, through_ref, can_write)

    def index_expr(self, env, ctx, len_code, n, exclude=None):
        """An in-bounds index: (OPAQUE as usize) % len, or a literal below n."""
        cands = [v for v in env.vars() if is_int(v.ty) and v.name != exclude]
        if n is not None and (not cands or self.chance(0.3)):
            return str(self.r.randint(0, n - 1))
        if not cands:
            return None
        v = self.pick(cands)
        m = len_code if len_code is not None else str(n)
        if v.ty == "usize":
            return "%s %% %s" % (v.name, m)
        return "(%s as usize) %% %s" % (v.name, m)

    def leaf(self, t, env, ctx, suffix):
        ps = self.places(env, t, ctx)
        if ps and self.chance(0.75):
            return self.pick(ps)
        return self.lit_expr(t, env, ctx, suffix), False

    def lit_expr(self, t, env, ctx, suffix=True):
        """A literal (or constructor of literals) of any value type."""
        k = kind(t)
        if isinstance(t, str):
            return self.lit(t, suffix)
        if is_nc(t):
            return self.nc_lit(t, env, ctx)
        if k == "pair":
            a, b = self.expr(t[1], env, ctx, 3, True)[0], self.expr(t[1], env, ctx, 3, True)[0]
            return "Pair::new(%s, %s)" % (a, b) if self.chance(0.4) and not self.const_mode else "Pair { a: %s, b: %s }" % (a, b)
        if k == "tup":
            items = [self.expr(x, env, ctx, 3, True)[0] for x in t[1:]]
            return "(" + items[0] + ",)" if len(items) == 1 else "(" + ", ".join(items) + ")"
        if k == "arr":
            if self.chance(0.4) or t[2] > 8:
                return "[%s; %d]" % (self.expr(t[1], env, ctx, 3, True)[0], t[2])
            return "[" + ", ".join(self.expr(t[1], env, ctx, 3, True)[0] for _ in range(t[2])) + "]"
        if k == "st":
            ts, fields = self.p.structs[t[1]]
            if ts:
                return "%s(%s)" % (t[1], ", ".join(self.expr(ft, env, ctx, 3, False)[0] for _, ft in fields))
            bases = [] if self.const_mode or len(fields) < 2 else [c for c, _ in self.places(env, t, ctx)]
            if bases and self.chance(0.3):
                # struct update: some fields, the rest from a place
                some = [fd for fd in fields if self.chance(0.5)][:len(fields) - 1]
                return "%s { %s..%s }" % (t[1], "".join("%s: %s, " % (f, self.expr(ft, env, ctx, 3, False)[0]) for f, ft in some), self.pick(bases))
            return "%s { %s }" % (t[1], ", ".join("%s: %s" % (f, self.expr(ft, env, ctx, 3, False)[0]) for f, ft in fields))
        if k == "en":
            return self.enum_lit(t, env, ctx)
        if k == "opt":
            if self.chance(0.3):
                return "None"
            return "Some(%s)" % self.expr(t[1], env, ctx, 3, True)[0]
        if k == "res":
            if self.chance(0.4):
                return "Err(%s)" % self.expr(t[2], env, ctx, 3, True)[0]
            return "Ok(%s)" % self.expr(t[1], env, ctx, 3, True)[0]
        raise ValueError(t)

    def enum_lit(self, t, env, ctx):
        vs = self.p.enums[t[1]]
        vname, vk, payload = self.pick(vs)
        if vk == "unit":
            return "%s::%s" % (t[1], vname)
        if vk == "tup":
            return "%s::%s(%s)" % (t[1], vname, ", ".join(self.expr(pt, env, ctx, 3, False)[0] for _, pt in payload))
        return "%s::%s { %s }" % (t[1], vname, ", ".join("%s: %s" % (f, self.expr(pt, env, ctx, 3, False)[0]) for f, pt in payload))

    def opaque_operand(self, t, env, ctx):
        """A parameter-derived operand of type t, or None."""
        ps = [p for p in self.places(env, t, ctx) if p[1]]
        if ps:
            return self.pick(ps)[0]
        return None

    NEST_MAX = 24
    # nodes in one outermost expression: past it only leaves (seed 5933826996 --m5 had
    # 600 KB lines, a 1.6 MB program; NEST_MAX bounds the depth, not the breadth)
    NODE_MAX = 400
    # nodes in the whole program (expr and bool_expr), past it only leaves: --node-max 0
    # stays a few hundred KB (compile scale), and no ordinary program comes near it
    TOTAL_MAX = 20000

    def expr(self, t, env, ctx, d=0, suffix=True):
        """An expression of type t. suffix: literal leaves need a type suffix."""
        # d restarts in literal fields and call arguments, so the nesting of expr calls
        # is bounded on its own: past NEST_MAX only leaves (rsc allows 256 levels)
        if self.outer == 0:
            self.nodes = 0
        self.nest += 1
        self.outer += 1
        try:
            return self._expr(t, env, ctx, d, suffix)
        finally:
            self.nest -= 1
            self.outer -= 1

    def bool_expr(self, env, ctx, d):
        if self.outer == 0:
            self.nodes = 0
        self.outer += 1
        try:
            return self._bool_expr(env, ctx, d)
        finally:
            self.outer -= 1

    def _expr(self, t, env, ctx, d, suffix):
        if self.const_mode:
            return self.lit_expr(t, env, ctx, suffix), False
        if is_nc(t):
            return self.nc_expr(t, env, ctx, d), True
        self.nodes += 1
        self.total += 1
        if self.nest > self.NEST_MAX or self.nodes > self.NODE_MAX or self.total > self.TOTAL_MAX:
            return self.leaf(t, env, ctx, suffix)
        if d < self.edepth - 1 and self.chance(0.03):
            lab = ctx.fresh("'b")
            cnd, co = self.bool_expr(env, ctx, d + 1)
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, True)
            return "(%s: { if %s { break %s %s; } %s })" % (lab, cnd, lab, a, b), co or ao or bo
        if self.m5 and d < self.edepth and self.chance(0.12):
            r = self.m5_expr(t, env, ctx, d)
            if r:
                return r
        if self.m6 and d < self.edepth and self.chance(0.08):
            r = self.m6_expr(t, env, ctx, d)
            if r:
                return r
        if d >= self.edepth or self.chance(0.25 + 0.15 * d * 3 / self.edepth):
            return self.leaf(t, env, ctx, suffix)
        if is_int(t):
            return self.int_expr(t, env, ctx, d, suffix)
        if is_float(t):
            return self.float_expr(t, env, ctx, d, suffix)
        if t == "bool":
            return self.bool_expr(env, ctx, d)
        if t == "char":
            return self.char_expr(env, ctx, d)
        return self.compound_expr(t, env, ctx, d, suffix)

    def call_expr(self, t, env, ctx, d):
        """A call of a function (or method) returning t, or None."""
        # calls that take &mut (or &mut self) stay at statement level: inside an
        # expression, an earlier operand may hold a borrow of the same root
        cands = [f for f in self.callable() if f.ret == t and not self.takes_mut(f)]
        if not cands:
            return None
        f = self.pick(cands)
        c = self.call(f, env, ctx)
        return c

    def takes_mut(self, f):
        return any(kind(t) in ("mut", "msl") for _, t in f.params)

    def callable(self):
        lim = 2e4 / max(1, self.cur_ctx.mult)
        return [f for f in self.fns + self.cur_ctx.local_fns if f.cost < lim and self.cur_ctx.budget[0] + f.cost * self.cur_ctx.mult < self.cost_cap
                and self.cur_ctx.budget[1] + f.lines * self.cur_ctx.mult < self.line_cap]

    def int_expr(self, t, env, ctx, d, suffix):
        n = bits(t)
        sg = signed(t)
        if self.wide and d <= 1 and self.chance(0.15):
            # many operands live at once: register pressure
            ops = [self.expr(t, env, ctx, d + 2, suffix) for _ in range(self.r.randint(6, 12))]
            return "(" + " ^ ".join(o for o, _ in ops) + ")", any(o for _, o in ops)
        c = self.wpick([(4, "bin_safe"), (3, "bit"), (2, "shift"), (2, "cast"), (2, "divrem"), (2, "constdiv"), (1 if self.ord else 0, "ordx"), (2 if self.heap else 0, "heapx"), (2 if self.conv else 0, "conv"), (1, "neg"),
                        (1, "if"), (1, "match"), (2, "call"), (1, "helper"), (1, "block"), (1, "len"), (2, "hazard"),
                        (4 if self.num else 0, "num")])
        if c == "num":
            return self.num_int_expr(t, env, ctx, d)
        if c == "hazard":
            if self.chance(self.hazard * 10):
                h = self.hazard_expr(t, env, ctx, d)
                if h:
                    return h, True
            c = "bin_safe"
        if c == "call":
            r = self.call_expr(t, env, ctx, d)
            if r:
                return r, True
            c = "bit"
        if c == "len" and t == "u8":
            strs = [v for v in env.vars() if v.ty == "str"]
            if strs:
                sv = self.pick(strs).name
                ix = self.index_expr(env, ctx, "%s.len()" % sv, None)
                if ix:
                    return "(if %s.is_empty() { 0u8 } else { %s.as_bytes()[%s] })" % (sv, sv, ix), True
        if c == "len" and t == "usize":
            arrs = [v for v in env.vars() if kind(v.ty) in ("arr", "sl", "msl")]
            if arrs:
                return "%s.len()" % self.pick(arrs).name, True
            strs = [v for v in env.vars() if v.ty == "str"]
            if strs:
                return "%s.len()" % self.pick(strs).name, True
        if c == "bin_safe":
            op = self.pick(["+", "-", "*"])
            a, ao = self.expr(t, env, ctx, d + 1, suffix)
            b, bo = self.expr(t, env, ctx, d + 1, suffix)
            if op == "+":
                m = (1 << (n - 2)) - 1 if sg else (1 << (n - 1)) - 1
                return "((%s & %s) + (%s & %s))" % (a, self.mask(t, m), b, self.mask(t, m)), ao or bo
            if op == "-":
                if sg:
                    m = (1 << (n - 2)) - 1
                    return "((%s & %s) - (%s & %s))" % (a, self.mask(t, m), b, self.mask(t, m)), ao or bo
                h = 1 << (n - 1)
                return "((%s | %s) - (%s & %s))" % (a, self.mask(t, h), b, self.mask(t, h - 1)), ao or bo
            hb = (n - 1) // 2
            m = (1 << hb) - 1
            return "((%s & %s) * (%s & %s))" % (a, self.mask(t, m), b, self.mask(t, m)), ao or bo
        if c == "bit":
            op = self.pick(["&", "|", "^"])
            a, ao = self.expr(t, env, ctx, d + 1, suffix)
            b, bo = self.expr(t, env, ctx, d + 1, suffix)
            if self.chance(0.2) and sg:
                return "(!%s)" % a, ao
            return "(%s %s %s)" % (a, op, b), ao or bo
        if c == "shift":
            a, ao = self.expr(t, env, ctx, d + 1, suffix)
            st = self.pick(list(INTS))
            b, bo = self.expr(st, env, ctx, d + 1, True)
            op = self.pick(["<<", ">>"])
            return "(%s %s (%s & %d))" % (a, op, b, n - 1), ao or bo
        if c == "divrem":
            op = self.pick(["/", "%"])
            a, ao = self.expr(t, env, ctx, d + 1, suffix)
            b, bo = self.expr(t, env, ctx, d + 1, suffix)
            if sg:
                m = (1 << (n - 2)) - 1
                return "(%s %s ((%s & %s) + 1))" % (a, op, b, self.mask(t, m)), ao or bo
            return "(%s %s (%s | 1))" % (a, op, b), ao or bo
        if c == "ordx":
            return self.ord_scalar_expr(t, env, ctx, d)
        if c == "conv":
            return self.conv_int_expr(t, env, ctx, d)
        if c == "heapx":
            r = self.heap_scalar(t, env, ctx)
            if r:
                return r, True
            c = "bit"
        if c == "constdiv":
            if self.chance(0.2):
                # a remainder only matched against 0 (a mask in rsc)
                e, eo = self.constdiv_expr(self.pick(list(INTS)), env, ctx, d, "%")
                a, ao = self.expr(t, env, ctx, d + 1, True)
                b, bo = self.expr(t, env, ctx, d + 1, True)
                return "(match %s { 0 => %s, _ => %s })" % (e, a, b), eo or ao or bo
            return self.constdiv_expr(t, env, ctx, d, self.pick(["/", "%"]))
        if c == "neg" and sg:
            a, ao = self.expr(t, env, ctx, d + 1, suffix)
            return "(-(%s >> 1))" % a, ao
        if c == "cast" and self.chance(0.3):
            return self.lit_cast(t, env, ctx, d)
        if c == "cast":
            ks = [v for v in env.vars() if kind(v.ty) == "en" and v.ty[1] in self.p.discs]
            if ks and self.chance(0.3):
                v = self.pick(ks)
                return "(%s as %s)" % (v.name, t), v.opaque
            st = self.pick(SCALARS)
            if st == t:
                st = "bool"
            a, ao = self.expr(st, env, ctx, d + 1, True)
            return "(%s as %s)" % (a, t), ao
        if c == "if":
            cnd, co = self.bool_expr(env, ctx, d + 1)
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, True)
            return "(if %s { %s } else { %s })" % (cnd, a, b), co or ao or bo
        if c == "match":
            return self.match_expr(t, env, ctx, d)
        if c == "helper":
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, True)
            op = self.pick(["add", "sub", "mul", "div"])
            return "%s(%s, %s)" % (self.helper(op, t), a, b), ao or bo
        if c == "block":
            v = ctx.fresh("b")
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, True)
            return "{ let %s: %s = %s; (%s ^ %s) }" % (v, t, a, v, b), ao or bo
        return self.leaf(t, env, ctx, suffix)

    ODD_DIVISORS = [3, 5, 7, 9, 10, 11, 13, 15, 17, 25, 31, 100, 127, 255, 1000, 65535]

    def const_divisor(self, t):
        """A nonzero constant divisor: 2^k (and -2^k), small odd ones, -1, MIN."""
        n, sg = bits(t), signed(t)
        c = self.wpick([(5, "pow2"), (3, "odd"), (1, "m1" if sg else "pow2"), (1, "min" if sg else "top")])
        if c == "pow2":
            v = 1 << self.r.randint(0, n - 2 if sg else n - 1)
            return -v if sg and self.chance(0.3) else v
        if c == "odd":
            v = self.pick([x for x in self.ODD_DIVISORS if x <= imax(t)])
            return -v if sg and self.chance(0.25) else v
        if c == "m1":
            return -1
        if c == "min":
            return imin(t)
        return 1 << (n - 1)

    def constdiv_expr(self, t, env, ctx, d, op):
        """x / C or x % C, C a constant (strength-reduced by rsc: shifts, masks, no zero check);
        x from a parameter where there is one, so the edges come at run time."""
        x = self.opaque_operand(t, env, ctx)
        xo = True
        if x is None:
            x, xo = self.expr(t, env, ctx, d + 1, True)
        v = self.const_divisor(t)
        if v == -1 and (not xo or self.chance(0.9)):
            x = "(%s >> 1)" % x  # MIN / -1 panics: now and then only, and never where rustc can see it
        return "(%s %s %s)" % (x, op, self.int_lit(t, v, suffix=True)), xo

    def mask(self, t, m):
        return self.int_lit(t, m, suffix=False) if self.chance(0.5) else str(m)

    def hazard_expr(self, t, env, ctx, d):
        """A raw operation that may panic; an operand is parameter-derived."""
        x = self.opaque_operand(t, env, ctx)
        if x is None:
            return None
        y, _ = self.expr(t, env, ctx, d + 1, True)
        c = self.pick(["+", "-", "*", "/", "%", "<<", "neg", "idx"])
        if c == "neg":
            if not signed(t):
                c = "-"
            else:
                return "(-%s)" % x
        if c == "<<":
            sv = self.opaque_operand("u32", env, ctx) or self.opaque_operand("i32", env, ctx) or x
            return "(%s %s %s)" % (y, self.pick(["<<", ">>"]), sv)
        if c == "idx":
            arrs = [p for p in self.places_kind(env, ctx, ("arr", "sl", "msl"), t)]
            if arrs:
                a = self.pick(arrs)
                ix = x if t == "usize" else "(%s as usize)" % x
                return "%s[%s]" % (a, ix)
            c = "+"
        if c in ("/", "%"):
            # a constant divisor (zero, or -1 under MIN) is a const-lint error; MIN over a
            # parameter: the zero and MIN / -1 checks rsc keeps for a variable divisor
            if signed(t) and self.chance(0.3):
                y = "%s::MIN" % t
            return "(%s %s %s)" % (y, c, x)
        if self.chance(0.5):
            return "(%s %s %s)" % (x, c, y)
        return "(%s %s %s)" % (y, c, x)

    # ---- --num: the primitive types' methods (plan 3.6) ----
    # Not generated: what panics inside core (pow and abs overflow, from_digit/to_digit/is_digit
    # with a radix over 36): rustc reports core's location, std-lite its own.
    NUM_CHARS = ["'a'", "'Z'", "'0'", "'7'", "'f'", "'G'", "' '", "'\\t'", "'\\n'", "'_'", "'~'", "'\\u{7f}'",
                 "'\\u{0}'", "'ß'", "'Σ'", "'σ'", "'ǅ'", "'Ⅻ'", "'ⅻ'", "'①'", "'٣'", "'\\u{a0}'", "'\\u{2028}'",
                 "'\\u{3000}'", "'İ'", "'é'", "'中'", "'\\u{1F600}'", "'\\u{10FFFF}'", "'ᾈ'", "'\\u{2160}'"]

    def num_recv(self, t, env, ctx, d):
        a, ao = self.expr(t, env, ctx, d + 1, True)
        return "(%s)" % a, ao

    def num_int_expr(self, t, env, ctx, d):
        n, sg = bits(t), signed(t)
        a, ao = self.num_recv(t, env, ctx, d)
        b, bo = self.expr(t, env, ctx, d + 1, True)
        o = ao or bo
        c = self.wpick([(3, "wrapping"), (2, "saturating"), (3, "checked"), (2, "overflowing"), (2, "pow"),
                        (1, "abs_diff"), (2, "euclid"), (2, "bits"), (2 if sg else 0, "abs"), (1 if sg else 0, "signum")])
        if c in ("wrapping", "saturating"):
            return "%s.%s_%s(%s)" % (a, c, self.pick(["add", "sub", "mul"]), b), o
        if c == "checked":
            op = self.pick(["add", "sub", "mul", "div", "rem"])
            if self.chance(self.hazard * 5):  # None: a panic at the unwrap, the user's line
                return "%s.checked_%s(%s).unwrap()" % (a, op, b), o
            if self.chance(0.3):
                return "(match %s.checked_%s(%s) { Some(x) => x, None => %s })" % (a, op, b, self.int_lit(t)), o
            return "%s.checked_%s(%s).unwrap_or(%s)" % (a, op, b, self.int_lit(t)), o
        if c == "overflowing":
            return "%s.overflowing_%s(%s).0" % (a, self.pick(["add", "sub", "mul"]), b), o
        if c == "pow":
            # in range for every base and exponent (an overflow panics in core)
            m, em = {8: (3, 3), 16: (15, 3), 32: (255, 3), 64: (255, 7)}[n]
            e, eo = self.expr("u32", env, ctx, d + 1, True)
            return "(%s & %s).pow((%s) & %d)" % (a, self.mask(t, m), e, em), o or eo
        if c == "abs_diff":
            return "(%s.abs_diff(%s) as %s)" % (a, b, t), o
        if c == "euclid":
            op = self.pick(["div_euclid", "rem_euclid"])
            if self.chance(self.hazard * 10):
                x = self.opaque_operand(t, env, ctx)
                if x:  # zero, or MIN by -1: the panic is at the call (track_caller)
                    return "%s.%s(%s)" % ("%s::MIN" % t if sg and self.chance(0.3) else a, op, x), True
            if sg:
                return "%s.%s((%s & %s) + 1)" % (a, op, b, self.mask(t, (1 << (n - 2)) - 1)), o
            return "%s.%s(%s | 1)" % (a, op, b), o
        if c == "bits":
            return "(%s.%s() as %s)" % (a, self.pick(["count_ones", "leading_zeros", "trailing_zeros"]), t), o
        if c == "abs":
            return "(%s >> 1).abs()" % a, ao
        return "%s.signum()" % a, ao

    def num_float_expr(self, t, env, ctx, d):
        c = self.wpick([(4, "round"), (2, "minmax"), (1, "powi"), (1, "special")])
        if c == "special":
            return "%s::%s" % (t, self.pick(["NAN", "INFINITY", "NEG_INFINITY", "NAN"])), False
        a, ao = self.num_recv(t, env, ctx, d)
        if c == "round":
            return "%s.%s()" % (a, self.pick(["abs", "floor", "ceil", "round", "trunc", "signum"])), ao
        if c == "minmax":
            b, bo = self.expr(t, env, ctx, d + 1, True)
            return "%s.%s(%s)" % (a, self.pick(["min", "max"]), b), ao or bo
        e, eo = self.expr("i32", env, ctx, d + 1, True)
        return "%s.powi(((%s) %% 5))" % (a, e), ao or eo

    def num_radix(self):
        return self.pick([2, 8, 10, 16, 36, self.r.randint(2, 36)])

    def num_char_leaf(self, env, ctx, d):
        if self.chance(0.5):
            ch = self.pick(self.NUM_CHARS)
            if ch == "'中'" and not self.known_triggers:
                # known bug wide-char-column: rustc counts a wide char as two columns in a panic's
                # location, rsc one; written as an escape the line has none
                ch = "'\\u{4e2d}'"
            return ch, False
        return self.num_recv("char", env, ctx, d)

    def num_char_expr(self, env, ctx, d):
        c = self.wpick([(3, "case"), (2, "from_digit")])
        if c == "case":
            a, ao = self.num_char_leaf(env, ctx, d)
            return "%s.%s()" % (a, self.pick(["to_ascii_uppercase", "to_ascii_lowercase"])), ao
        r = self.num_radix()
        x, xo = self.expr("u32", env, ctx, d + 1, True)
        return "char::from_digit((%s) %% %d, %d).unwrap_or('?')" % (x, r + self.pick([0, 0, 2]), r), xo

    CHAR_PREDS = ["is_alphabetic", "is_numeric", "is_alphanumeric", "is_whitespace", "is_uppercase", "is_lowercase",
                  "is_ascii", "is_ascii_alphabetic", "is_ascii_digit", "is_ascii_hexdigit", "is_ascii_uppercase",
                  "is_ascii_lowercase", "is_ascii_alphanumeric", "is_ascii_whitespace", "is_ascii_punctuation",
                  "is_ascii_graphic", "is_ascii_control"]

    def num_bool_expr(self, env, ctx, d):
        c = self.wpick([(4, "char"), (2, "int"), (1, "float"), (1, "digit")])
        if c == "char":
            a, ao = self.num_char_leaf(env, ctx, d)
            return "%s.%s()" % (a, self.pick(self.CHAR_PREDS)), ao
        if c == "digit":
            a, ao = self.num_char_leaf(env, ctx, d)
            r = self.num_radix()
            if self.chance(0.5):
                return "%s.is_digit(%d)" % (a, r), ao
            return "(%s.to_digit(%d) == Some(%d))" % (a, r, self.r.randint(0, r - 1)), ao
        if c == "float":
            t = self.pick(list(FLOATS))
            a, ao = self.num_recv(t, env, ctx, d)
            return "%s.is_nan()" % a, ao
        t = self.pick(list(INTS))
        a, ao = self.num_recv(t, env, ctx, d)
        if signed(t) and self.chance(0.4):
            return "%s.%s()" % (a, self.pick(["is_positive", "is_negative"])), ao
        if not signed(t) and self.chance(0.3):
            return "%s.is_power_of_two()" % a, ao
        b, bo = self.expr(t, env, ctx, d + 1, True)
        if self.chance(0.5):
            return "%s.overflowing_%s(%s).1" % (a, self.pick(["add", "sub", "mul"]), b), ao or bo
        return "%s.checked_%s(%s).is_some()" % (a, self.pick(["add", "sub", "mul", "div", "rem"]), b), ao or bo

    def lit_cast(self, t, env, ctx, d):
        """`(LIT op x) as t`, LIT unsuffixed: its type comes from x (G34), never overflowing."""
        st = self.pick(list(INTS))
        a, ao = self.expr(st, env, ctx, d + 1, True)
        n, sg = bits(st), signed(st)
        op = self.pick(["&", "|", "^", "+", "-", "*"])
        if op in ("&", "|", "^"):
            lo = -(1 << (n - 1)) if sg else 0
            v = self.r.randint(max(lo, -100000), min((1 << (n - 1)) - 1 if sg else (1 << n) - 1, 1 << 20))
            lit = str(v) if v >= 0 else "(%d)" % v
            return "((%s %s %s) as %s)" % (lit, op, a, t), ao
        m = 255 if n > 8 else 15
        top = ((1 << (n - 1)) - 1 if sg else (1 << n) - 1)
        if op == "+":
            return "((%d + (%s & %d)) as %s)" % (self.r.randint(0, top - m), a, m, t), ao
        if op == "-":
            return "((%d - (%s & %d)) as %s)" % (self.r.randint(m, top), a, m, t), ao
        return "((%d * (%s & %d)) as %s)" % (self.r.randint(0, top // m), a, m, t), ao

    def places_kind(self, env, ctx, kinds, elem):
        out = []
        for v in env.vars():
            k = kind(v.ty)
            if k in kinds and v.ty[1] == elem:
                out.append(v.name)
            if k in ("ref", "mut") and kind(v.ty[1]) == "arr" and v.ty[1][1] == elem:
                out.append(v.name)
        return out

    def float_expr(self, t, env, ctx, d, suffix):
        if self.wide and d <= 1 and self.chance(0.15):
            ops = [self.expr(t, env, ctx, d + 2, suffix) for _ in range(self.r.randint(6, 12))]
            return "(" + " + ".join(o for o, _ in ops) + ")", any(o for _, o in ops)
        c = self.wpick([(5, "bin"), (2, "cast"), (1, "neg"), (1, "if"), (2, "call"), (1, "match"),
                        (1 if self.ord else 0, "ordx"), (3 if self.num else 0, "num")])
        if c == "num":
            return self.num_float_expr(t, env, ctx, d)
        if c == "ordx":
            # f64::max/min ignore a NaN; largest (PartialOrd) doesn't
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, True)
            if self.chance(0.5):
                return "largest(%s, %s)" % (a, b), ao or bo
            return "(%s).%s(%s)" % (a, self.pick(["max", "min"]), b), ao or bo
        if c == "call":
            r = self.call_expr(t, env, ctx, d)
            if r:
                return r, True
            c = "bin"
        if c == "bin":
            a, ao = self.expr(t, env, ctx, d + 1, suffix)
            b, bo = self.expr(t, env, ctx, d + 1, suffix)
            return "(%s %s %s)" % (a, self.pick(["+", "-", "*", "/", "%", "+", "*"]), b), ao or bo
        if c == "cast":
            st = self.pick(SCALARS)
            if st in ("bool", "char"):
                st = "u8"
            a, ao = self.expr(st, env, ctx, d + 1, True)
            return "(%s as %s)" % (a, t), ao
        if c == "neg":
            a, ao = self.expr(t, env, ctx, d + 1, suffix)
            return "(-%s)" % a, ao
        if c == "if":
            cnd, co = self.bool_expr(env, ctx, d + 1)
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, True)
            return "(if %s { %s } else { %s })" % (cnd, a, b), co or ao or bo
        return self.match_expr(t, env, ctx, d)

    def cmp_ty(self):
        return self.wpick([(10, "s"), (1, "c")])

    def _bool_expr(self, env, ctx, d):
        self.nodes += 1
        self.total += 1
        if d >= self.edepth or self.nodes > self.NODE_MAX or self.total > self.TOTAL_MAX:
            return self.leaf("bool", env, ctx, True)
        c = self.wpick([(5, "cmp"), (2, "logic"), (1, "not"), (1, "eq_compound"), (1, "call"), (1, "leaf"), (1, "matches"),
                        (1, "remzero"), (2 if self.ord else 0, "ord"), (3 if self.num else 0, "num")])
        if c == "num":
            return self.num_bool_expr(env, ctx, d)
        if c == "call":
            r = self.call_expr("bool", env, ctx, d)
            if r:
                return r, True
            c = "cmp"
        if c == "cmp":
            t = self.scalar_ty()
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, False)
            return "(%s %s %s)" % (a, self.pick(["<", "<=", ">", ">=", "==", "!="]), b), ao or bo
        if c == "logic":
            a, ao = self.bool_expr(env, ctx, d + 1)
            b, bo = self.bool_expr(env, ctx, d + 1)
            return "(%s %s %s)" % (a, self.pick(["&&", "||", "&", "|", "^", "==", "!="]), b), ao or bo
        if c == "not":
            a, ao = self.bool_expr(env, ctx, d + 1)
            return "(!%s)" % a, ao
        if c == "eq_compound" and self.chance(0.3):
            strs = [v for v in env.vars() if v.ty == "str"]
            if strs:
                sv = self.pick(strs).name
                if self.chance(0.3):
                    return "%s.is_empty()" % sv, True
                return "(%s %s %s)" % (sv, self.pick(["==", "!="]), self.pick(self.STRS + [v.name for v in strs])), True
        if c == "eq_compound" and self.eq and self.chance(0.5):
            r = self.eq_expr(env, ctx, d)
            if r:
                return r, True
        if c == "eq_compound":
            vs = [v for v in env.vars() if kind(v.ty) in ("tup", "arr", "st", "en", "opt", "res", "pair") and self.eq_ok(v.ty)]
            if vs:
                v = self.pick(vs)
                b, bo = self.expr(v.ty, env, ctx, d + 1, True)
                return "(%s %s %s)" % (v.name, self.pick(["==", "!="]), b), True
        if c == "ord":
            r = self.ord_expr(env, ctx, d)
            if r:
                return r, True
            c = "cmp"
        if c == "remzero":
            t = self.pick(list(INTS))
            e, eo = self.constdiv_expr(t, env, ctx, d, "%")
            return "(%s %s 0)" % (e, self.pick(["==", "!=", "==", "<", ">"] if signed(t) else ["==", "!="])), eo
        if c == "matches":
            vs = [v for v in env.vars() if kind(v.ty) in ("en", "opt", "res") or is_int(v.ty)]
            if vs:
                v = self.pick(vs)
                p, _, _ = self.pattern(v.ty, env, ctx, bind=False)
                if self.chance(0.5):
                    if self.chance(0.3):
                        g, _ = self.guard(env, ctx, [])
                        return "matches!(%s, %s if %s)" % (v.name, p, g), True
                    return "matches!(%s, %s)" % (v.name, p), True
                return "(match %s { %s => true, _ => false })" % (v.name, p), True
        return self.leaf("bool", env, ctx, True)

    def char_expr(self, env, ctx, d):
        c = self.wpick([(2, "leaf"), (2, "u8cast"), (1, "if"), (1, "call"), (3 if self.num else 0, "num")])
        if c == "num":
            return self.num_char_expr(env, ctx, d)
        if c == "u8cast":
            a, ao = self.expr("u8", env, ctx, d + 1, True)
            return "(%s as char)" % a, ao
        if c == "if":
            cnd, co = self.bool_expr(env, ctx, d + 1)
            a, ao = self.expr("char", env, ctx, d + 1)
            b, bo = self.expr("char", env, ctx, d + 1)
            return "(if %s { %s } else { %s })" % (cnd, a, b), co or ao or bo
        if c == "call":
            r = self.call_expr("char", env, ctx, d)
            if r:
                return r, True
        return self.leaf("char", env, ctx, True)

    def compound_expr(self, t, env, ctx, d, suffix):
        if self.conv and kind(t) == "st" and self.chance(0.3):
            r = self.conv_struct_expr(t, env, ctx, d)
            if r:
                return r
        c = self.wpick([(3, "leaf"), (2, "lit"), (2, "call"), (1, "if"), (1, "match")])
        if c == "call":
            r = self.call_expr(t, env, ctx, d)
            if r:
                return r, True
        if c == "lit":
            return self.lit_expr(t, env, ctx, suffix), False
        if c == "if":
            cnd, co = self.bool_expr(env, ctx, d + 1)
            a, ao = self.expr(t, env, ctx, d + 1, True)
            b, bo = self.expr(t, env, ctx, d + 1, True)
            return "(if %s { %s } else { %s })" % (cnd, a, b), co or ao or bo
        if c == "match" and t != "str":
            return self.match_expr(t, env, ctx, d)
        if t == "str" and c == "match":
            strs = [v for v in env.vars() if v.ty == "str"]
            x = self.opaque_operand("usize", env, ctx)
            if strs and x and self.chance(self.hazard * 10):
                # may split a character: a panic in str indexing
                sv = self.pick(strs).name
                return "&%s[..%s %% (%s.len() + 1)]" % (sv, x, sv), True
            if strs:
                sv = self.pick(strs).name
                return self.pick(["&%s[..]" % sv, "&%s[%s.len()..]" % (sv, sv), "&%s[..0]" % sv]), True
        return self.leaf(t, env, ctx, suffix)

    def match_expr(self, t, env, ctx, d):
        """match SCRUT { arms } as an expression (one line)."""
        vs = [v for v in env.vars() if self.matchable(v.ty)]
        if not vs:
            return self.leaf(t, env, ctx, True)
        v = self.pick(vs)
        arms = []
        st = env.copy_state()
        opaque = False
        first_irref = None
        # a one-variant fieldless enum: its unguarded variant pattern always matches
        # (seed 32301016: `match G0 { K1::V0 => 30, .. }`, an index by it was linted)
        vs1 = self.p.enums.get(v.ty[1]) if kind(v.ty) == "en" else None
        one = vs1 is not None and len(vs1) == 1 and vs1[0][1] == "unit"
        for pat, binds, irref in self.arms(v.ty, env, ctx):
            if first_irref is None:
                first_irref = irref or (one and " if " not in pat)
            env.push()
            for b in binds:
                b.opaque = v.opaque  # a binding is as opaque as its scrutinee
                env.add(b)
            e, eo = self.expr(t, env, ctx, d + 2, True)
            env.pop()
            if not arms:
                first_eo = eo
            opaque = opaque or eo
            arms.append("%s => %s" % (pat, e))
        env.restore(st)
        if first_irref:
            # the first arm is always taken: the others' opacity (a call in an unreachable
            # arm, seed 32301016) doesn't reach the value
            return "(match %s { %s })" % (v.name, ", ".join(arms)), first_eo
        # opaque if an arm's value is, or if the arm taken depends on an opaque scrutinee;
        # not when the first arm always matches (rustc then knows the value: seed 730011),
        # nor when there is only one arm, an exhaustive one (`E0::V0` of a one-variant enum:
        # seed 30703397, an unmasked shift by it was linted)
        opaque = opaque or (v.opaque and not first_irref and len(arms) > 1)
        return "(match %s { %s })" % (v.name, ", ".join(arms)), opaque

    def matchable(self, t):
        k = kind(t)
        return is_int(t) or t in ("bool", "char") or k in ("en", "opt", "res", "tup")

    # -- patterns ------------------------------------------------------
    def arms(self, t, env, ctx, n=None):
        """Match arms for a value of type t: [(pattern, bindings, irrefutable)], exhaustive."""
        out = []
        n = n or self.r.randint(1, 5)
        k = kind(t)
        if t == "bool" and self.chance(0.5):
            return [("true", [], False), ("false", [], False)]
        if k == "en" and self.chance(0.6):
            # every variant once, payloads bound or wildcarded: exhaustive with no `_`
            for vname, vk, payload in self.p.enums[t[1]]:
                p, b = self.variant_pat(t[1], vname, vk, payload, env, ctx, full=True)
                guard = ""
                out.append((p, b, False))
            self.r.shuffle(out)
            return out
        for _ in range(n):
            p, b, irr = self.pattern(t, env, ctx, bind=True)
            if self.chance(0.25):
                g, _ = self.guard(env, ctx, b)
                p = "%s if %s" % (p, g)
                irr = False
            out.append((p, b, irr))
            if irr:
                return out
        last = self.pick(["_", ctx.fresh("w")])
        if last == "_":
            out.append(("_", [], True))
        else:
            out.append((last, [Var(last, t, False, True)], True))
        return out

    def guard(self, env, ctx, binds):
        env.push()
        for b in binds:
            env.add(b)
        ctx.no_move += 1
        g = self.bool_expr(env, ctx, 2)
        ctx.no_move -= 1
        env.pop()
        return g

    def variant_pat(self, en, vname, vk, payload, env, ctx, full):
        if vk == "unit":
            return "%s::%s" % (en, vname), []
        binds = []
        parts = []
        for f, pt in payload:
            if full:
                if self.chance(0.6):
                    b = ctx.fresh("p")
                    binds.append(Var(b, pt, False, True))
                    parts.append(b)
                else:
                    parts.append("_")
            else:
                p, bs, _ = self.pattern(pt, env, ctx, bind=True, d=1)
                parts.append(p)
                binds += bs
        if vk == "tup":
            if full and self.chance(0.2):
                return "%s::%s(..)" % (en, vname), []
            return "%s::%s(%s)" % (en, vname, ", ".join(parts)), binds
        fs = []
        for (f, _), p in zip(payload, parts):
            if p == f:
                fs.append(f)
            else:
                fs.append("%s: %s" % (f, p))
        if full and self.chance(0.2):
            return "%s::%s { .. }" % (en, vname), []
        return "%s::%s { %s }" % (en, vname, ", ".join(fs)), binds

    def pattern(self, t, env, ctx, bind=True, d=0):
        """A pattern for type t: (code, bindings, irrefutable)."""
        k = kind(t)
        if d > 2 or self.chance(0.1 + 0.2 * d):
            if bind and self.chance(0.5):
                b = ctx.fresh("p")
                return b, [Var(b, t, False, True)], True
            return "_", [], True
        if is_int(t):
            c = self.r.randint(0, 5)
            if c <= 1:
                return self.int_lit(t, suffix=False), [], False
            if c == 2:
                a, b = sorted([self.int_value(t), self.int_value(t)])
                return "%s..=%s" % (self.int_lit(t, a, False), self.int_lit(t, b, False)), [], False
            if c == 3:
                vals = sorted(set(self.int_value(t) for _ in range(self.r.randint(2, 4))))
                return " | ".join(self.int_lit(t, v, False) for v in vals), [], False
            if c == 4 and bind:
                a, b = sorted([self.int_value(t), self.int_value(t)])
                nm = ctx.fresh("p")
                return "%s @ %s..=%s" % (nm, self.int_lit(t, a, False), self.int_lit(t, b, False)), [Var(nm, t, False, True)], False
            a = self.int_value(t)
            if a > imin(t):
                return "%s..%s" % (self.int_lit(t, imin(t) if self.chance(0.3) else max(imin(t), a - self.r.randint(1, 50)), False), self.int_lit(t, a, False)), [], False
            return self.int_lit(t, a, False), [], False
        if t == "bool":
            return self.pick(["true", "false"]), [], False
        if t == "char":
            c = self.r.randint(0, 2)
            if c == 0:
                return self.pick(self.CHARS), [], False
            if c == 1:
                return self.pick(["'a'..='z'", "'A'..='Z'", "'0'..='9'", "'\\0'..=' '", "'\\u{80}'..='\\u{10ffff}'"]), [], False
            return "%s | %s" % (self.pick(self.CHARS[:8]), self.pick(self.CHARS[8:])), [], False
        if is_float(t) or t == "str":
            if t == "str" and self.chance(0.5):
                return self.pick(self.STRS), [], False
            b = ctx.fresh("p")
            return (b, [Var(b, t, False, True)], True) if bind else ("_", [], True)
        if k == "tup":
            parts, binds, irr = [], [], True
            for x in t[1:]:
                p, b, i = self.pattern(x, env, ctx, bind, d + 1)
                parts.append(p)
                binds += b
                irr = irr and i
            if len(parts) == 1:
                return "(%s,)" % parts[0], binds, irr
            if self.chance(0.15) and len(parts) > 1:
                return "(%s, ..)" % parts[0], binds[:0] if parts[0].startswith("p") and False else self._binds_in(parts[0], binds), irr if self.is_irr(parts[0]) else False
            return "(%s)" % ", ".join(parts), binds, irr
        if k == "opt":
            if self.chance(0.3):
                return "None", [], False
            p, b, _ = self.pattern(t[1], env, ctx, bind, d + 1)
            return "Some(%s)" % p, b, False
        if k == "res":
            if bind and t[1] == t[2] and self.chance(0.2):
                b = ctx.fresh("p")
                return "Ok(%s) | Err(%s)" % (b, b), [Var(b, t[1], False, True)], True
            if self.chance(0.5):
                p, b, _ = self.pattern(t[1], env, ctx, bind, d + 1)
                return "Ok(%s)" % p, b, False
            p, b, _ = self.pattern(t[2], env, ctx, bind, d + 1)
            return "Err(%s)" % p, b, False
        if k == "en":
            vname, vk, payload = self.pick(self.p.enums[t[1]])
            p, b = self.variant_pat(t[1], vname, vk, payload, env, ctx, full=(not bind) or self.chance(0.5))
            if not bind:
                b = []
                p = self.strip_binds(p)
            return p, b, len(self.p.enums[t[1]]) == 1 and False
        if k == "pair":
            pa, ba, _ = self.pattern(t[1], env, ctx, bind, d + 1)
            pb, bb, _ = self.pattern(t[1], env, ctx, bind, d + 1)
            return "Pair { a: %s, b: %s }" % (pa, pb), ba + bb, False
        if k == "st":
            ts, fields = self.p.structs[t[1]]
            parts, binds = [], []
            for f, ft in fields:
                p, b, _ = self.pattern(ft, env, ctx, bind, d + 1)
                parts.append(p)
                binds += b
            if ts:
                return "%s(%s)" % (t[1], ", ".join(parts)), binds, False
            return "%s { %s }" % (t[1], ", ".join("%s: %s" % (f, p) for (f, _), p in zip(fields, parts))), binds, False
        if k == "arr":
            parts, binds = [], []
            for _ in range(t[2]):
                p, b, _ = self.pattern(t[1], env, ctx, bind, d + 1)
                parts.append(p)
                binds += b
            return "[%s]" % ", ".join(parts), binds, False
        return "_", [], True

    def _binds_in(self, p, binds):
        return [b for b in binds if b.name in p.replace("(", " ").replace(")", " ").replace(",", " ").split()]

    def is_irr(self, p):
        return p == "_" or (p.startswith("p") and p[1:].isdigit())

    def strip_binds(self, p):
        import re
        return re.sub(r"\bp\d+\b", "_", p)

    # -- calls ---------------------------------------------------------
    def call(self, f, env, ctx):
        """f(args) or recv.f(args): &mut args with distinct roots no other argument mentions."""
        ctx.budget[0] += f.cost * ctx.mult
        ctx.budget[1] += f.lines * ctx.mult
        params = list(f.params)
        recv = None
        st = env.copy_state()
        mut_roots = []
        argv = [None] * len(params)
        # &mut arguments first: choose their roots
        # (moves of non-Copy values next: no later argument can mention what they move)
        order = sorted(range(len(params)), key=lambda i: 0 if kind(params[i][1]) in ("mut", "msl") else 1 if is_nc(params[i][1]) else 2)
        for i in order:
            pn, pt = params[i]
            k = kind(pt)
            # only the by-value non-Copy arguments move (in source order, so a read in
            # one of them comes before a move in a later one); the others can't
            ctx.no_move += 0 if is_nc(pt) else 1
            try:
                ok = self._arg(f, i, pn, pt, k, env, ctx, argv)
            finally:
                ctx.no_move -= 0 if is_nc(pt) else 1
            if not ok:
                env.restore(st)
                ctx.budget[0] -= f.cost * ctx.mult
                ctx.budget[1] -= f.lines * ctx.mult
                return None
        env.restore(st)
        if f.method_of:
            return "%s.%s(%s)" % (argv[0], f.name, ", ".join(argv[1:]))
        return "%s(%s)" % (f.name, ", ".join(argv))

    def _arg(self, f, i, pn, pt, k, env, ctx, argv):
        """argv[i] for parameter pn: pt; False when there is none."""
        if True:
            if pn == "self":
                a, root = self.recv_arg(f, env, ctx)
                if a is None:
                    return False
                if root:
                    env.locked.add(root)
                argv[i] = a
            elif k in ("mut", "msl"):
                a, root = self.mut_arg(pt, env, ctx)
                if a is None:
                    return False
                env.locked.add(root)
                argv[i] = a
            elif k in ("ref", "sl"):
                a = self.ref_arg(pt, env, ctx)
                if a is None:
                    return False
                argv[i] = a
            elif pn == "n" and getattr(f, "recursive", False):
                if ctx.fn is f:
                    argv[i] = "n - 1"
                else:
                    x = self.opaque_operand("u32", env, ctx)
                    argv[i] = "(%s %% 8)" % x if x and self.chance(0.5) else str(self.r.randint(0, 7))
            else:
                argv[i] = self.expr(pt, env, ctx, 2, False)[0]
        return True


    def recv_arg(self, f, env, ctx):
        """(receiver code, root to lock) for a method call."""
        st = ("st", f.method_of)
        cands = []
        for v in env.vars():
            if f.self_kind == "&mut self":
                if v.name in env.frozen:
                    continue
                if v.ty == ("mut", st) or (v.ty == st and v.mut):
                    cands.append((v.name, v.name))
                elif v.mut and kind(v.ty) in ("st", "tup", "arr") or kind(v.ty) == "mut" and kind(v.ty[1]) in ("st", "tup", "arr"):
                    res = []
                    base = v.ty if kind(v.ty) != "mut" else v.ty[1]
                    self._fields(v.name, base, v, st, res, True, env, ctx, 1, kind(v.ty) == "mut", True)
                    cands += [(c, v.name) for c, _ in res]
            else:
                if v.ty in (st, ("ref", st), ("mut", st)):
                    cands.append((v.name, v.name if f.self_kind == "&self" and kind(v.ty) == "mut" else None))
        if f.self_kind != "&mut self":
            cands += [(c, None) for c, _ in self.places(env, st, ctx) if not c.startswith("*")]
            if f.self_kind == "self" and (not cands or self.chance(0.2)):
                cands.append(("(%s)" % self.lit_expr(st, env, ctx, True), None))
        if not cands:
            return None, None
        return self.pick(cands)

    def mut_arg(self, pt, env, ctx):
        """(code, root) for a &mut T or &mut [T] argument."""
        k = kind(pt)
        inner = pt[1]
        cands = []
        for v in env.vars():
            if v.name in env.frozen:
                continue
            vk = kind(v.ty)
            if k == "mut":
                if v.ty == pt:
                    cands.append(("%s" % v.name if self.chance(0.6) else "&mut *%s" % v.name, v.name))
                elif v.mut and v.ty == inner:
                    cands.append(("&mut %s" % v.name, v.name))
                elif v.mut and vk in ("st", "tup", "arr", "h"):
                    res = []
                    self._fields(v.name, v.ty, v, inner, res, True, env, ctx, 1, False, True)
                    for c, _ in res:
                        cands.append(("&mut " + c, v.name))
                elif vk == "mut" and kind(v.ty[1]) in ("st", "tup", "arr", "h"):
                    res = []
                    self._fields(v.name, v.ty[1], v, inner, res, True, env, ctx, 1, True, True)
                    for c, _ in res:
                        cands.append(("&mut " + c, v.name))
            else:
                if v.ty == pt:
                    cands.append((v.name if self.chance(0.5) else "&mut %s[..]" % v.name, v.name))
                elif v.mut and vk == "arr" and v.ty[1] == inner:
                    n = v.ty[2]
                    if self.chance(0.5):
                        cands.append(("&mut %s" % v.name, v.name))
                    else:
                        lo = self.r.randint(0, n - 1)
                        hi = self.r.randint(lo + 1, n)
                        cands.append(("&mut %s[%s..%s]" % (v.name, lo or "", hi), v.name))
                elif vk == "mut" and kind(v.ty[1]) == "arr" and v.ty[1][1] == inner:
                    cands.append(("&mut %s[..]" % v.name, v.name))
        if not cands:
            return None, None
        return self.pick(cands)

    def ref_arg(self, pt, env, ctx):
        k = kind(pt)
        inner = pt[1]
        if k == "ref":
            ps = []
            for v in env.vars():
                if v.ty == pt or v.ty == ("mut", inner):
                    ps.append(v.name if v.ty == pt else "&*%s" % v.name)
            ps += ["&" + c for c, _ in self.places(env, inner, ctx) if not c.startswith("*")]
            if ps and self.chance(0.85):
                return self.pick(ps)
            if is_nc(inner):
                return "&%s" % self.nc_lit(inner, env, ctx)
            return "&%s" % self.expr(inner, env, ctx, 2, True)[0] if kind(inner) not in ("en", "opt", "res", "st", "tup", "arr") \
                else "&%s" % self.lit_expr(inner, env, ctx, True)
        # &[T]
        cands = []
        for v in env.vars():
            vk = kind(v.ty)
            if v.ty == pt or v.ty == ("msl", inner):
                cands.append(v.name if v.ty == pt else "&%s[..]" % v.name)
            elif vk == "arr" and v.ty[1] == inner:
                n = v.ty[2]
                if self.chance(0.4):
                    cands.append("&%s" % v.name)
                else:
                    lo = self.r.randint(0, n - 1)
                    hi = self.r.randint(lo + 1, n)
                    cands.append("&%s[%s..%s]" % (v.name, lo, hi) if self.chance(0.7) else "&%s[%s..=%s]" % (v.name, lo, hi - 1))
            elif vk in ("ref", "mut") and kind(v.ty[1]) == "arr" and v.ty[1][1] == inner:
                cands.append("&%s[..]" % v.name)
            elif vk == "hv" and v.ty[1] == inner:
                cands.append(self.pick(["&%s[..]", "&%s", "&*%s"]) % v.name)  # Index / deref coercion / Deref
        if cands and self.chance(0.9):
            return self.pick(cands)
        n = self.r.randint(1, 4)
        return "&[%s]" % ", ".join(self.expr(inner, env, ctx, 3, True)[0] for _ in range(n))

    # -- statements ----------------------------------------------------
    def block(self, env, ctx, n, ind):
        lines = []
        env.push()
        for _ in range(n):
            if ctx.budget[2] > self.stmt_cap:
                break
            lines += self.stmt(env, ctx, ind)
        env.pop()
        return lines

    def stmt(self, env, ctx, ind):
        ctx.budget[2] += 1
        ctx.budget[0] += ctx.mult
        pad = "    " * ind
        deep = ctx.depth >= self.sdepth
        c = self.wpick([(6, "let"), (4, "assign"), (3, "print"), (2, "if"), (0 if deep else 2, "for"),
                        (0 if deep else 1, "while"), (0 if deep else 1, "loop"), (2, "match"),
                        (1, "iflet"), (1, "letelse"), (2, "callstmt"), (1, "brk"), (1, "ret"), (1, "q"),
                        (1, "assert"), (1, "slice_match"), (0 if deep else 1, "whilelet"), (1 if ctx.depth == 0 else 0, "nested_fn"),
                        (1, "rem"), (1, "rangehaz"), (2 if self.conv else 0, "into")] +
                       ([(4, "nc_let"), (4, "nc_use")] if self.drop else []) + ([(4, "m6")] if self.m6 else []) + ([(6, "m7")] if self.m7 else []))
        try:
            m = getattr(self, "s_" + c)
        except AttributeError:
            m = self.s_let
        out = m(env, ctx, ind)
        if out is None:
            out = self.s_let(env, ctx, ind)
        return out

    def s_rangehaz(self, env, ctx, ind):
        """Raw checks at their edge where rsc's range facts must keep them: a[i] one past the
        end, an index bumped after the test, a growing bound or shrinking slice, another
        slice's length, a[x % C] / a[x & M] past the length, j - 1 and u8 + 1 after tests
        that don't exclude the edge. They panic (or not) as rustc does."""
        if not self.chance(self.hazard * 10):
            return None
        pad = "    " * ind
        if ctx.budget[1] + 8 * ctx.mult > self.line_cap:
            return None
        ctx.budget[1] += 8 * ctx.mult
        ctx.fn.lines += 8 * ctx.mult
        ctx.budget[0] += 20 * ctx.mult
        seqs = [v for v in env.vars() if kind(v.ty) in ("arr", "sl", "msl") or
                (kind(v.ty) in ("ref", "mut") and kind(v.ty[1]) == "arr")]
        ints = [p for p, o in self.places(env, "usize", ctx) if o] + \
            ["(%s as usize)" % p for t in ("u8", "u16", "u32", "i32", "u64") for p, o in self.places(env, t, ctx) if o]
        c = ctx.fresh("c")
        i = ctx.fresh("i")
        out = ["%slet mut %s: u32 = 0;" % (pad, c)]
        p2 = pad + "    "
        shapes = (["incl", "while_le", "bump_after", "grow", "shrink", "other_len", "prefix", "modmask"] if seqs else []) + \
            (["sub1", "add1"] if ints else [])
        if not shapes:
            return None
        sh = self.pick(shapes)
        if seqs:
            a = self.pick(seqs).name
        if sh == "incl":
            out += ["%sfor %s in 0..=%s.len() {" % (pad, i, a), "%s%s ^= (%s[%s] == %s[%s]) as u32;" % (p2, c, a, i, a, i),
                    "%s}" % pad]
        elif sh == "while_le":
            out += ["%slet mut %s: usize = 0;" % (pad, i), "%swhile %s <= %s.len() {" % (pad, i, a),
                    "%s%s ^= (%s[%s] == %s[%s]) as u32;" % (p2, c, a, i, a, i), "%s%s += 1;" % (p2, i), "%s}" % pad]
        elif sh == "bump_after":
            if self.chance(0.5):
                self.helpers["bump"] = "fn bump(x: &mut usize) {\n    *x += 1;\n}\n"
                step = "bump(&mut %s);" % i
            else:
                step = "%s += %d;" % (i, self.pick([1, 2]))
            out += ["%slet mut %s: usize = 0;" % (pad, i), "%swhile %s < %s.len() {" % (pad, i, a),
                    "%s%s" % (p2, step), "%s%s ^= (%s[%s] == %s[%s]) as u32;" % (p2, c, a, i, a, i), "%s}" % pad]
        elif sh == "grow":
            n = ctx.fresh("n")
            out += ["%slet mut %s: usize = %s.len() / 2;" % (pad, n, a), "%slet mut %s: usize = 0;" % (pad, i),
                    "%swhile %s < %s {" % (pad, i, n), "%s%s ^= (%s[%s] == %s[%s]) as u32;" % (p2, c, a, i, a, i),
                    "%s%s += 1;" % (p2, n), "%s%s += 1;" % (p2, i), "%s}" % pad]
        elif sh == "shrink":
            sl = ctx.fresh("s")
            out += ["%slet mut %s = &%s[..];" % (pad, sl, a), "%slet mut %s: usize = 0;" % (pad, i),
                    "%swhile %s < %s.len() {" % (pad, i, sl), "%s%s = &%s[1..];" % (p2, sl, sl),
                    "%s%s ^= (%s[%s] == %s[%s]) as u32;" % (p2, c, sl, i, sl, i), "%s%s += 1;" % (p2, i), "%s}" % pad]
        elif sh == "other_len":
            b = self.pick(seqs).name
            out += ["%sfor %s in 0..%s.len() {" % (pad, i, a), "%s%s ^= (%s[%s] == %s[%s]) as u32;" % (p2, c, b, i, b, i),
                    "%s}" % pad]
        elif sh == "prefix":
            sl = ctx.fresh("s")
            out += ["%slet %s = &%s[..%s.len() / 2];" % (pad, sl, a, a), "%sfor %s in 0..%s.len() {" % (pad, i, a),
                    "%s%s ^= (%s[%s] == %s[%s]) as u32;" % (p2, c, sl, i, sl, i), "%s}" % pad]
        elif sh == "modmask":
            if not ints:
                return None
            x = self.pick(ints)
            if self.chance(0.5):
                e = "%s[%s %% %d]" % (a, x, self.pick([3, 5, 9, 17, 33, 100, 1000]))
            else:
                e = "%s[%s & %d]" % (a, x, self.pick([3, 7, 15, 31, 63, 255]))
            out += ["%s%s ^= (%s == %s) as u32;" % (pad, c, e, e)]
        elif sh == "sub1":
            j = self.pick(ints)
            flag, _ = self.bool_expr(env, ctx, 2)
            cond = self.pick(["%s >= 0" % j, "%s != 1" % j, "%s > 0 || %s" % (j, flag), "%s != 0 && %s" % (j, flag)])
            out += ["%sif %s {" % (pad, cond), "%s%s ^= (%s - 1) as u32;" % (p2, c, j), "%s}" % pad]
        else:  # add1
            t = self.pick(["u8", "u16"])
            xs = [p for p, o in self.places(env, t, ctx) if o]
            if not xs:
                return None
            x = self.pick(xs)
            y = ctx.fresh("y")
            if self.chance(0.5):
                out += ["%sif %s <= %s::MAX {" % (pad, x, t), "%s%s ^= (%s + 1) as u32;" % (p2, c, x), "%s}" % pad]
            else:
                m = self.pick(["%s::MAX" % t, "127", "%s::MAX >> 1" % t])
                out += ["%slet %s: %s = %s & %s;" % (pad, y, t, x, m), "%s%s ^= (%s + 1) as u32;" % (pad, c, y)]
        out.append('%sprintln!("%s rf {}", %s);' % (pad, ctx.fn.name, c))
        return out

    def s_rem(self, env, ctx, ind):
        """let r = x % C; r for its value and r == 0 (rsc mustn't make it a mask)."""
        if ctx.budget[1] + 2 * ctx.mult > self.line_cap:
            return None
        ctx.budget[1] += 2 * ctx.mult
        ctx.fn.lines += 2 * ctx.mult
        pad = "    " * ind
        t = self.pick(list(INTS))
        e, eo = self.constdiv_expr(t, env, ctx, 1, "%")
        name = ctx.fresh("r")
        env.add(Var(name, t, False, eo))
        return ["%slet %s: %s = %s;" % (pad, name, t, e),
                '%sprintln!("%s rem {} {}", %s, %s %s 0);' % (pad, ctx.fn.name, name, name, self.pick(["==", "!="]))]

    def s_let(self, env, ctx, ind):
        pad = "    " * ind
        t = self.value_ty() if self.chance(0.5) else self.scalar_ty()
        if self.chance(0.04):
            # a big array: frames over 4 KiB
            t = ("arr", self.scalar_ty(), self.r.randint(40, 700))
        mut = self.chance(0.5)
        name = ctx.fresh()
        shadow = [v for v in env.vars() if v.name.startswith("v")]
        if shadow and self.chance(0.08):
            name = self.pick(shadow).name
        if kind(t) in ("tup", "st", "pair") and self.chance(0.3):
            e, op = self.expr(t, env, ctx, 0, False)
            binds = []
            pat = self.irr_pat(t, ctx, binds, op, 0)
            for b in binds:
                env.add(b)
            if self.chance(0.2) and not pat.startswith("mut ") and pat != "_":
                # through a reference: the bindings copy out of it
                return ["%slet &%s: &%s = &%s;" % (pad, pat, self.p.rs(t), e)]
            return ["%slet %s: %s = %s;" % (pad, pat, self.p.rs(t), e)]
        annot = self.chance(0.8) or isinstance(t, str) and t not in ("i32", "f64", "bool", "char", "str")
        e, op = self.expr(t, env, ctx, 0, not annot)
        if not annot and kind(t) in ("opt", "res", "arr", "tup", "pair") or not annot and isinstance(t, str) and t not in ("i32", "f64", "bool", "char", "str"):
            annot = True
        s = "%slet %s%s%s = %s;" % (pad, "mut " if mut else "", name, ": " + self.p.rs(t) if annot else "", e)
        env.add(Var(name, t, mut, op))
        return [s]

    def irr_pat(self, t, ctx, binds, op, d):
        """An irrefutable pattern destructuring t, its bindings appended to binds."""
        k = kind(t)
        if d < 2 and k == "pair" and self.chance(0.6):
            return "Pair { a: %s, b: %s }" % (self.irr_pat(t[1], ctx, binds, op, d + 1), self.irr_pat(t[1], ctx, binds, op, d + 1))
        if d < 2 and k == "tup" and self.chance(0.7):
            ps = [self.irr_pat(x, ctx, binds, op, d + 1) for x in t[1:]]
            return "(%s,)" % ps[0] if len(ps) == 1 else "(%s)" % ", ".join(ps)
        if d < 2 and k == "st" and self.chance(0.7):
            ts, fields = self.p.structs[t[1]]
            rest = not ts and len(fields) > 1 and self.chance(0.3)
            if rest:
                fields = fields[:-1]
            ps = [(f, self.irr_pat(ft, ctx, binds, op, d + 1)) for f, ft in fields]
            if ts:
                return "%s(%s)" % (t[1], ", ".join(p for _, p in ps))
            if rest:
                return "%s { %s, .. }" % (t[1], ", ".join("%s: %s" % fp for fp in ps))
            return "%s { %s }" % (t[1], ", ".join("%s: %s" % fp for fp in ps))
        if self.chance(0.15):
            return "_"
        name = ctx.fresh()
        mut = self.chance(0.4)
        binds.append(Var(name, t, mut, op))
        return ("mut " if mut else "") + name

    def s_assign(self, env, ctx, ind):
        # no moves on the right: the place's root could be the one moved
        ctx.no_move += 1
        try:
            return self._s_assign(env, ctx, ind)
        finally:
            ctx.no_move -= 1

    def _s_assign(self, env, ctx, ind):
        pad = "    " * ind
        t = self.value_ty() if self.chance(0.3) else self.scalar_ty()
        ps = self.places(env, t, ctx, mutable=True)
        ps = [p for p in ps if self._assignable(p[0], env)]
        if not ps:
            return None
        place, _ = self.pick(ps)
        if is_int(t) and self.chance(0.5):
            e, op = self.expr(t, env, ctx, 1, False)
            n = bits(t)
            c = self.pick(["^=", "&=", "|=", "<<=", ">>=", "/=", "%=", "+=", "-=", "*="])
            if c in ("<<=", ">>="):
                # the amount's type is its own: suffixed literals
                e, op = self.expr(self.pick(list(INTS)), env, ctx, 1, True)
                e = "(%s & %d)" % (e, n - 1)
            elif c in ("/=", "%="):
                e = "((%s & %d) + 1)" % (e, (1 << (n - 2)) - 1) if signed(t) else "(%s | 1)" % e
            elif c in ("+=", "-=", "*="):
                if self.chance(self.hazard * 5):
                    x = self.opaque_operand(t, env, ctx)
                    if x:
                        return ["%s%s %s %s;" % (pad, place, c, x)]
                op_name = {"+=": "add", "-=": "sub", "*=": "mul"}[c]
                return ["%s%s = %s(%s, %s);" % (pad, place, self.helper(op_name, t), place, e)]
            self._deopaque(place, env, op)
            return ["%s%s %s %s;" % (pad, place, c, e)]
        if is_float(t) and self.chance(0.4):
            e, op = self.expr(t, env, ctx, 1, False)
            return ["%s%s %s %s;" % (pad, place, self.pick(["+=", "-=", "*=", "/=", "%="]), e)]
        if t == "bool" and self.chance(0.3):
            e, op = self.expr(t, env, ctx, 1, False)
            return ["%s%s %s %s;" % (pad, place, self.pick(["&=", "|=", "^="]), e)]
        e, op = self.expr(t, env, ctx, 0, False)
        self._deopaque(place, env, op)
        return ["%s%s = %s;" % (pad, place, e)]

    def _assignable(self, place, env):
        import re
        roots = re.findall(r"[A-Za-z_]\w*", place)
        return roots and roots[0] not in env.frozen and roots[0] not in env.locked

    def _deopaque(self, place, env, op):
        if op:
            return
        import re
        root = re.match(r"\*?\(?\*?([A-Za-z_]\w*)", place)
        if root:
            for v in env.vars():
                if v.name == root.group(1) and kind(v.ty) not in ("ref", "mut", "sl", "msl"):
                    v.opaque = False

    def s_print(self, env, ctx, ind):
        pad = "    " * ind
        if ctx.budget[1] + ctx.mult > self.line_cap:
            return None
        ctx.budget[1] += ctx.mult
        ctx.fn.lines += ctx.mult
        n = self.r.randint(1, 4)
        fmt = ["%s" % ctx.fn.name]
        pre = []
        args = []
        named = []
        vs = [v for v in env.vars() if not is_nc(v.ty) and not (kind(v.ty) in ("ref", "mut") and is_nc(v.ty[1]))]
        ctx.no_move += 1
        for i in range(n):
            if vs and self.chance(0.7):
                v = self.pick(vs)
                t = v.ty
                if kind(t) in ("ref", "mut"):
                    a, t = ("*%s" % v.name if self.chance(0.5) else v.name), t[1]
                elif kind(t) in ("sl", "msl"):
                    a, t = v.name, ("arr", t[1], 0)
                elif kind(t) == "arr" and t[2] > 16:
                    ix = self.index_expr(env, ctx, None, t[2], exclude=v.name)
                    a, t = "%s[%s]" % (v.name, ix), t[1]
                else:
                    a = v.name
                    if self.chance(0.15) and v.name.isidentifier() and kind(t) not in ("ref",):
                        spec = self.spec(t)
                        if "$" in spec or "*" in spec:
                            spec = ""
                        fmt.append("{%s%s}" % (v.name, spec))
                        continue
            else:
                t = self.scalar_ty() if self.chance(0.7) else self.value_ty()
                a, _ = self.expr(t, env, ctx, 1, True)
                if not isinstance(t, str):
                    # a compound literal needs its type: a typed local first
                    tmp = ctx.fresh("t")
                    pre.append("%slet %s: %s = %s;" % (pad, tmp, self.p.rs(t), a))
                    a = tmp
            spec = self.spec(t)
            if "$" in spec or "*" in spec:
                w = str(self.r.randint(0, 12))
                if ".*" in spec:
                    args.append(w + "usize" if self.chance(0.5) else w)
                    args.append(a)
                else:
                    args.append(a)
                    named.append(w)
                    spec = spec.replace("W$", "%d$" % 0)  # placeholder fixed below
            else:
                args.append(a)
            fmt.append("{%s}" % spec)
        # width-from-argument specs refer to trailing positional arguments
        final = []
        extra = []
        pos = len(args)
        for piece in fmt:
            if "0$" in piece and named:
                w = named.pop(0)
                piece = piece.replace("0$", "%d$" % (pos + len(extra)))
                extra.append(w + "usize" if self.chance(0.3) else w)
            final.append(piece)
        ctx.no_move -= 1
        sep = self.pick([" ", ", ", " | ", ""])
        text = sep.join(final)
        mac = self.pick(["println!", "println!", "println!", "print!"]) if ctx.fn.name != "main" or True else "println!"
        if mac == "print!":
            text += "\\n"
        return pre + ["%s%s(\"%s\"%s);" % (pad, mac, text, "".join(", " + a for a in args + extra))]

    def spec(self, t):
        """A format spec (after the colon) for a value of type t, with the colon; '' for {}."""
        k = kind(t)
        w = self.r.randint(0, 14)
        fill = self.pick(["", "", "", "*", "-", "_", "0", "#", "x"])
        align = self.pick(["", "<", ">", "^"])
        fa = (fill + align) if align else ""
        if is_int(t):
            c = self.r.randint(0, 12)
            if c <= 2:
                return ""
            if c == 3:
                return ":?"
            if c == 4:
                return ":%s%d" % (fa, w)
            if c == 5:
                return ":0%d" % w
            if c == 6:
                return ":+" + (str(w) if self.chance(0.5) else "")
            if c == 7:
                return ":" + self.pick(["x", "X", "o", "b"])
            if c == 8:
                return ":#" + self.pick(["x", "X", "o", "b"])
            if c == 9:
                return ":#0%d%s" % (w, self.pick(["x", "b", "X"]))
            if c == 10:
                return ":%s%d%s" % (fa, w, self.pick(["x", "b", "o", ""]))
            if c == 11:
                return ":>W$"
            return ":" + self.pick(["e", "E"])
        if is_float(t):
            c = self.r.randint(0, 10)
            p = self.r.randint(0, 9)
            if c <= 2:
                return ""
            if c == 3:
                return ":?"
            if c == 4:
                return ":.%d" % p
            if c == 5:
                return ":%s%d.%d" % (fa, w, p)
            if c == 6:
                return ":+.%d" % p
            if c == 7:
                return ":" + self.pick(["e", "E", ".2e", ".0e", "12.3e"])
            if c == 8:
                return ":0%d.%d" % (w, p)
            if c == 9:
                return ":.*"
            return ":%s%d" % (fa, w)
        if t in ("bool", "char", "str"):
            c = self.r.randint(0, 5)
            if c <= 1:
                return ""
            if c == 2:
                return ":?"
            if c == 3:
                return ":%s%d" % (fa, w)
            if c == 4 and t == "str":
                return ":%s%d.%d" % (fa, w, self.r.randint(0, 6))
            return ":%s%d" % (fa, w)
        return ":#?" if self.chance(0.1) else ":?"

    def s_if(self, env, ctx, ind):
        pad = "    " * ind
        cnd, _ = self.bool_expr(env, ctx, 0)
        ctx.depth += 1
        lines = ["%sif %s {" % (pad, cnd)]
        lines += self.block(env, ctx, self.r.randint(1, 3), ind + 1)
        while self.chance(0.3):
            c2, _ = self.bool_expr(env, ctx, 1)
            lines.append("%s} else if %s {" % (pad, c2))
            lines += self.block(env, ctx, self.r.randint(1, 3), ind + 1)
        if self.chance(0.5):
            lines.append("%s} else {" % pad)
            lines += self.block(env, ctx, self.r.randint(1, 3), ind + 1)
        lines.append("%s}" % pad)
        ctx.depth -= 1
        return lines

    def loop_label(self, ctx):
        if self.chance(0.3):
            return ctx.fresh("'l")
        return None

    def s_for(self, env, ctx, ind):
        pad = "    " * ind
        t = self.pick(["i32", "usize", "u8", "i64", "u64", "i8", "u32"])
        n = self.r.randint(0, 6)
        lo = self.r.randint(imin(t) if bits(t) <= 8 else -20, 20) if signed(t) else self.r.randint(0, 20)
        lo = max(imin(t), min(imax(t) - n - 1, lo))
        hi = lo + n
        i = ctx.fresh("i")
        lab = self.loop_label(ctx)
        arrs = [v for v in env.vars() if kind(v.ty) in ("arr", "sl", "msl")]
        if arrs and self.chance(0.3):
            a = self.pick(arrs)
            n = a.ty[2] if kind(a.ty) == "arr" else 6
            rng = "0..%s.len()" % a.name
            t = "usize"
        elif self.chance(0.3):
            rng = "%s..=%s" % (self.int_lit(t, lo), self.int_lit(t, hi, False))
            n += 1
        else:
            rng = "%s..%s" % (self.int_lit(t, lo), self.int_lit(t, hi, False))
        head = "%s%sfor %s in %s {" % (pad, (lab + ": ") if lab else "", i, rng)
        return self.loop_body(env, ctx, ind, head, n, Var(i, t, False, True), lab, "for")

    def loop_body(self, env, ctx, ind, head, n, var, lab, kind_, pre=None):
        pad = "    " * ind
        st = env.copy_state()
        ctx.mult *= max(1, n)
        ctx.depth += 1
        ctx.loops.append((lab, kind_))
        env.loopdepth += 1
        env.push()
        if var:
            env.add(var)
        lines = [head] + (pre or [])
        lines += self.block(env, ctx, self.r.randint(1, 4), ind + 1)
        env.pop()
        env.loopdepth -= 1
        ctx.loops.pop()
        ctx.depth -= 1
        ctx.mult //= max(1, n)
        lines.append("%s}" % pad)
        env.restore(st)
        return lines

    def s_while(self, env, ctx, ind):
        pad = "    " * ind
        k = ctx.fresh("k")
        n = self.r.randint(0, 6)
        lab = self.loop_label(ctx)
        lines = ["%slet mut %s: u32 = 0;" % (pad, k)]
        env.add(Var(k, "u32", False, False))  # read only for the body
        head = "%s%swhile %s < %d {" % (pad, (lab + ": ") if lab else "", k, n)
        lines += self.loop_body(env, ctx, ind, head, n, None, lab, "while", pre=["%s    %s += 1;" % (pad, k)])
        return lines

    def s_loop(self, env, ctx, ind):
        """let v: T = 'l: loop { k += 1; if k > N { break 'l E; } ... };"""
        pad = "    " * ind
        k = ctx.fresh("k")
        n = self.r.randint(1, 6)
        lab = self.loop_label(ctx)
        t = self.scalar_ty()
        v = ctx.fresh()
        lines = ["%slet mut %s: u32 = 0;" % (pad, k)]
        env.add(Var(k, "u32", False, False))
        env.loopdepth += 1  # the break value is evaluated in the loop
        e, _ = self.expr(t, env, ctx, 1, True)
        env.loopdepth -= 1
        brk = "break %s%s" % ((lab + " ") if lab else "", e)
        pre = ["%s    %s += 1;" % (pad, k), "%s    if %s > %d {" % (pad, k, n), "%s        %s;" % (pad, brk), "%s    }" % pad]
        head = "%slet %s: %s = %sloop {" % (pad, v, t, (lab + ": ") if lab else "")
        ctx.loops.append(None)  # placeholder popped by loop_body's own push
        ctx.loops.pop()
        body = self.loop_body(env, ctx, ind, head, n + 1, None, lab, ("loop", t), pre=pre)
        body[-1] += ";"
        # not parameter-derived: rustc's const lints see through a constant break value
        env.add(Var(v, t, False, False))
        return lines + body

    def s_whilelet(self, env, ctx, ind):
        """let mut oN = Some(K); while let Some(nM) = oN { oN = if nM == 0 { None } else { Some(nM - 1) }; .. }"""
        pad = "    " * ind
        o, n = ctx.fresh("o"), ctx.fresh("n")
        k = self.r.randint(0, 5)
        lab = self.loop_label(ctx)
        lines = ["%slet mut %s: Option<u32> = Some(%d);" % (pad, o, k)]
        head = "%s%swhile let Some(%s) = %s {" % (pad, (lab + ": ") if lab else "", n, o)
        pre = ["%s    %s = if %s == 0 { None } else { Some(%s - 1) };" % (pad, o, n, n)]
        return lines + self.loop_body(env, ctx, ind, head, k + 1, Var(n, "u32", False, False), lab, "while", pre=pre)

    def s_nested_fn(self, env, ctx, ind):
        """fn lN(params) -> T { expr } inside a body: an item, so it sees no locals."""
        pad = "    " * ind
        params = [("x%d" % i, self.scalar_ty()) for i in range(self.r.randint(1, 4))]
        ret = self.scalar_ty()
        name = ctx.fresh("l")
        e2 = Env(self.globals)
        for pn, pt in params:
            e2.add(Var(pn, pt, False, True))
        mult = ctx.mult
        ctx.mult = 1
        body, _ = self.expr(ret, e2, ctx, 0, False)
        ctx.mult = mult
        f = Fn(name, params, ret)
        f.cost, f.lines = 4, 0
        ctx.local_fns.append(f)
        return ["%sfn %s(%s) -> %s {" % (pad, name, ", ".join("%s: %s" % (pn, pt) for pn, pt in params), ret),
                "%s    %s" % (pad, body), "%s}" % pad]

    def s_brk(self, env, ctx, ind):
        pad = "    " * ind
        if not ctx.loops:
            return None
        i = self.r.randrange(len(ctx.loops))
        lab, k = ctx.loops[i]
        if i != len(ctx.loops) - 1 and lab is None:
            i = len(ctx.loops) - 1
            lab, k = ctx.loops[i]
        cnd, _ = self.bool_expr(env, ctx, 1)
        if isinstance(k, tuple):  # loop with a value: break only (continue is fine too: the counter is first)
            if self.chance(0.6):
                e, _ = self.expr(k[1], env, ctx, 1, True)
                b = "break %s%s" % ((lab + " ") if lab else "", e)
            else:
                b = "continue" + ((" " + lab) if lab else "")
        else:
            b = self.pick(["break", "continue"]) + ((" " + lab) if lab and (i != len(ctx.loops) - 1 or self.chance(0.5)) else "")
            if lab is None and i != len(ctx.loops) - 1:
                return None
        return ["%sif %s {" % (pad, cnd), "%s    %s;" % (pad, b), "%s}" % pad]

    def s_ret(self, env, ctx, ind):
        pad = "    " * ind
        if ctx.depth == 0:
            return None
        cnd, _ = self.bool_expr(env, ctx, 1)
        r = ctx.fn.ret
        if ctx.fn.name == "main":
            return None
        e = "" if r is None else " " + self.expr(r, env, ctx, 1, False)[0]
        return ["%sif %s {" % (pad, cnd), "%s    return%s;" % (pad, e), "%s}" % pad]

    def s_q(self, env, ctx, ind):
        """let v = f(..)?; in a function returning Option or Result."""
        pad = "    " * ind
        r = ctx.fn.ret
        if r is None or kind(r) not in ("opt", "res"):
            return None
        cands = [f for f in self.callable() if f.ret is not None and kind(f.ret) == kind(r) and (kind(r) == "opt" or f.ret[2] == r[2])]
        vs = [v for v in env.vars() if kind(v.ty) == kind(r) and (kind(r) == "opt" or v.ty[2] == r[2])]
        if cands and (not vs or self.chance(0.6)):
            f = self.pick(cands)
            e = self.call(f, env, ctx)
            if e is None:
                return None
            t = f.ret[1]
        elif vs:
            v = self.pick(vs)
            e, t = v.name, v.ty[1]
        else:
            return None
        name = ctx.fresh()
        env.add(Var(name, t, False, True))
        return ["%slet %s: %s = %s?;" % (pad, name, self.p.rs(t), e)]

    def s_match(self, env, ctx, ind):
        pad = "    " * ind
        vs = [v for v in env.vars() if self.matchable(v.ty)]
        scrut = None
        if vs and self.chance(0.8):
            v = self.pick(vs)
            t, scrut, sop = v.ty, v.name, v.opaque
        else:
            t = self.pick(["u8", "i32", "u64", "i8", "char", "bool", "i64", "u16"])
            scrut, sop = self.expr(t, env, ctx, 1, True)
        lines = ["%smatch %s {" % (pad, scrut)]
        dense = is_int(t) and self.chance(0.3)
        if dense:
            # a dense run of small values (a jump table), then the rest
            base = self.r.randint(0, 4) if not signed(t) else self.r.randint(-3, 3)
            n = self.r.randint(3, 10)
            arms = [(self.int_lit(t, base + j, False), [], False) for j in range(n) if base + j <= imax(t)]
            arms.append(("_", [], True))
        else:
            arms = self.arms(t, env, ctx)
        ctx.depth += 1
        for pat, binds, irr in arms:
            env.push()
            for b in binds:
                b.opaque = sop
                env.add(b)
            body = self.block(env, ctx, self.r.randint(0, 2), ind + 2)
            env.pop()
            if not body:
                lines.append("%s    %s => {}" % (pad, pat))
            else:
                lines.append("%s    %s => {" % (pad, pat))
                lines += body
                lines.append("%s    }" % pad)
        ctx.depth -= 1
        lines.append("%s}" % pad)
        return lines

    def s_slice_match(self, env, ctx, ind):
        """match on a slice or array reference with slice patterns."""
        pad = "    " * ind
        cands = [v for v in env.vars() if kind(v.ty) in ("arr", "sl", "msl") and isinstance(v.ty[1], str)
                 and (kind(v.ty) != "arr" or v.ty[2] <= 8)]  # long array patterns: exhaustiveness blows up
        if not cands:
            return None
        v = self.pick(cands)
        et = v.ty[1]
        k = kind(v.ty)
        if k == "arr":
            scrut = self.pick(["&%s[..]" % v.name, "&%s" % v.name, v.name])
            mutable = False
        elif k == "sl":
            scrut, mutable = v.name, False
        else:
            scrut, mutable = v.name, self.chance(0.6) and v.name not in env.frozen
            if not mutable:
                scrut = "&%s[..]" % v.name
        by_value = scrut == v.name and k == "arr"
        # an array (by value or by reference) takes array patterns: its exact length,
        # or at most its length around a `..`
        fixed = v.ty[2] if k == "arr" and not scrut.endswith("[..]") else None
        lines = ["%smatch %s {" % (pad, scrut)]
        st = env.copy_state()
        if mutable:
            env.locked.add(v.name)
        else:
            env.frozen.add(v.name)
        ref_t = ("mut", et) if mutable else ("ref", et)
        arms = []
        for _ in range(self.r.randint(1, 4)):
            ln = self.r.randint(0, 4)
            rest = self.chance(0.5)
            if fixed is not None:
                ln = self.r.randint(0, fixed) if rest else fixed
            binds = []
            parts = []
            for j in range(ln):
                c = self.r.randint(0, 3)
                if c == 0:
                    parts.append("_")
                elif c == 1 and et not in FLOATS and et != "str":
                    p, _, _ = self.pattern(et, env, ctx, bind=False, d=1)
                    parts.append(p)
                else:
                    b = ctx.fresh("p")
                    parts.append(b)
                    binds.append(Var(b, et if by_value else ref_t, False, True))
            if rest:
                at = self.r.randint(0, len(parts))
                if self.chance(0.4) and not mutable and not by_value and fixed is None:
                    b = ctx.fresh("r")
                    parts.insert(at, "%s @ .." % b)
                    binds.append(Var(b, ("sl", et), False, True))
                else:
                    parts.insert(at, "..")
            arms.append(("[%s]" % ", ".join(parts), binds))
        arms.append(("_", []))
        ctx.depth += 1
        for pat, binds in arms:
            env.push()
            for b in binds:
                b.opaque = v.opaque
                env.add(b)
            body = self.block(env, ctx, self.r.randint(0, 2), ind + 2)
            if mutable:
                for b in binds:
                    if kind(b.ty) == "mut" and is_int(et) and self.chance(0.7):
                        body.append("%s        *%s ^= %s;" % (pad, b.name, self.int_lit(et, suffix=False) if not signed(et) else "1"))
                        break
            env.pop()
            lines.append("%s    %s => {" % (pad, pat))
            lines += body
            lines.append("%s    }" % pad)
        ctx.depth -= 1
        env.restore(st)
        lines.append("%s}" % pad)
        return lines

    def s_iflet(self, env, ctx, ind):
        pad = "    " * ind
        vs = [v for v in env.vars() if kind(v.ty) in ("opt", "res", "en", "tup")]
        if not vs:
            return None
        v = self.pick(vs)
        p, binds, _ = self.pattern(v.ty, env, ctx, bind=True)
        lines = ["%sif let %s = %s {" % (pad, p, v.name)]
        ctx.depth += 1
        env.push()
        for b in binds:
            b.opaque = v.opaque
            env.add(b)
        lines += self.block(env, ctx, self.r.randint(1, 3), ind + 1)
        env.pop()
        if self.chance(0.4):
            lines.append("%s} else {" % pad)
            lines += self.block(env, ctx, self.r.randint(1, 2), ind + 1)
        ctx.depth -= 1
        lines.append("%s}" % pad)
        return lines

    def s_letelse(self, env, ctx, ind):
        pad = "    " * ind
        if ctx.fn.name == "main" and not ctx.loops:
            return None
        vs = [v for v in env.vars() if kind(v.ty) in ("opt", "res", "en")]
        if not vs:
            return None
        v = self.pick(vs)
        p, binds, irr = self.pattern(v.ty, env, ctx, bind=True)
        if irr:
            return None
        if ctx.loops and (ctx.fn.name == "main" or self.chance(0.5)):
            lab, k = ctx.loops[-1]
            if isinstance(k, tuple):
                div = "continue"
            else:
                div = self.pick(["continue", "break"])
        else:
            r = ctx.fn.ret
            div = "return" if r is None else "return %s" % self.expr(r, env, ctx, 1, False)[0]
        for b in binds:
            b.opaque = v.opaque
            env.add(b)
        return ["%slet %s = %s else { %s; };" % (pad, p, v.name, div)]

    def s_callstmt(self, env, ctx, ind):
        pad = "    " * ind
        cands = [f for f in self.callable() if any(kind(t) in ("mut", "msl") for _, t in f.params) or f.ret is None]
        if not cands:
            return None
        f = self.pick(cands)
        c = self.call(f, env, ctx)
        if c is None:
            return None
        if f.ret is not None and self.chance(0.5):
            name = ctx.fresh()
            env.add(Var(name, f.ret, False, True))
            return ["%slet %s: %s = %s;" % (pad, name, self.p.rs(f.ret), c)]
        return ["%s%s;" % (pad, c)]

    def s_assert(self, env, ctx, ind):
        pad = "    " * ind
        if not self.chance(self.hazard * 10):
            return None
        c = self.pick(["assert", "panic", "unreachable", "assert_eq", "assert_ne"])
        if c in ("assert_eq", "assert_ne") and self.heap and self.chance(0.3):
            ss = [p for p, _ in self.places(env, ("hs", "String"), ctx)]
            if ss:
                ctx.no_move += 1
                y = self.pick(ss + self.STRS + ["String::from(%s)" % self.pick(self.STRS)])
                ctx.no_move -= 1
                return ["%s%s!(%s, %s);" % (pad, c, self.pick(ss), y)]
        if c in ("assert_eq", "assert_ne"):
            t = self.pick(list(INTS) + ["bool", "char"])
            x = self.opaque_operand(t, env, ctx)
            if not x:
                return None
            ctx.no_move += 1  # assert_eq! borrows both sides: no moves in them (seed 795071: E0505)
            y, _ = self.expr(t, env, ctx, 1, True)
            ctx.no_move -= 1
            msg = self.pick(["", ', "values %d"' % self.r.randint(0, 99), ', "got {}", %s' % x])
            return ["%s%s!(%s, %s%s);" % (pad, c, x, y, msg)]
        cnd, op = self.bool_expr(env, ctx, 1)
        if not op:
            return None
        if c == "assert":
            msg = self.pick(["", ', "assertion %d"' % self.r.randint(0, 99)])
            return ["%sassert!(%s%s);" % (pad, cnd, msg)]
        if c == "panic":
            return ["%sif %s {" % (pad, cnd), "%s    panic!(\"boom %d\");" % (pad, self.r.randint(0, 99)), "%s}" % pad]
        return ["%sif %s {" % (pad, cnd), "%s    unreachable!();" % pad, "%s}" % pad]

    # -- helpers -------------------------------------------------------
    def helper(self, op, t):
        """The name of a checked helper: op(a, b), returning a when the raw op would panic."""
        name = "%s_%s" % (op, t)
        if name in self.helpers:
            return name
        n = bits(t)
        if op == "add":
            if signed(t):
                c = "if (b > 0 && a > %s::MAX - b) || (b < 0 && a < %s::MIN - b) { a } else { a + b }" % (t, t)
            else:
                c = "if a > %s::MAX - b { a } else { a + b }" % t
        elif op == "sub":
            if signed(t):
                c = "if (b < 0 && a > %s::MAX + b) || (b > 0 && a < %s::MIN + b) { a } else { a - b }" % (t, t)
            else:
                c = "if a < b { b - a } else { a - b }"
        elif op == "mul":
            if n <= 16:
                w = "i32" if signed(t) else "u32"
                c = "let p = a as %s * b as %s; if p > %s::MAX as %s || p < %s::MIN as %s { a } else { a * b }" % (w, w, t, w, t, w)
            elif n == 32:
                w = "i64" if signed(t) else "u64"
                c = "let p = a as %s * b as %s; if p > %s::MAX as %s || p < %s::MIN as %s { a } else { a * b }" % (w, w, t, w, t, w)
            else:
                if signed(t):
                    c = "if a > -2147483648 && a < 2147483648 && b > -2147483648 && b < 2147483648 { a * b } else { a ^ b }"
                else:
                    c = "if a < 4294967296 && b < 4294967296 { a * b } else { a ^ b }"
        else:
            if signed(t):
                c = "if b == 0 || (a == %s::MIN && b == -1) { a } else { a / b }" % t
            else:
                c = "if b == 0 { a } else { a / b }"
        self.helpers[name] = "fn %s(a: %s, b: %s) -> %s {\n    %s\n}\n" % (name, t, t, t, c.replace("; ", ";\n    "))
        return name

    # -- functions -----------------------------------------------------
    def gen_fn(self, idx):
        method_of = None
        self_kind = None
        if self.p.structs and self.chance(0.3):
            method_of = self.pick(sorted(self.p.structs))
            self_kind = self.pick(["&self", "&mut self", "self"])
        nparams = self.wpick([(3, self.r.randint(0, 3)), (2, self.r.randint(4, 6)), (1, self.r.randint(7, 10))])
        params = []
        for i in range(nparams):
            params.append(("a%d" % i, self.param_ty()))
        ret = self.wpick([(1, None), (6, "value"), (5 if self.enums else 2, "opt"), (4 if self.enums else 1, "res")])
        if ret == "value":
            ret = self.value_ty() if not (self.drop and self.chance(0.2)) else self.nc_ty()
        elif ret == "opt":
            ret = ("opt", self.value_ty(1))
        elif ret == "res":
            ret = ("res", self.value_ty(1), self.err_ty())
        name = "f%d" % idx
        rec = not method_of and self.chance(0.15)
        if rec:
            params = [("n", "u32")] + params
        if method_of:
            st = ("st", method_of)
            sp = {"&self": ("ref", st), "&mut self": ("mut", st), "self": st}[self_kind]
            params = [("self", sp)] + params
        f = Fn(name, params, ret, method_of, self_kind)
        f.recursive = rec
        ctx = Ctx(f, [0, 0, 0])
        self.cur_ctx = ctx
        env = Env(self.globals)
        for pn, pt in params:
            mut = kind(pt) not in ("ref", "mut", "sl", "msl") and self.chance(0.3) and pn not in ("self", "n")
            env.add(Var(pn, pt, mut, True))
        lines = []
        n = max(1, int(self.r.randint(3, 14) * self.size))
        body = []
        if rec:
            # depth n (at most 7 from any caller): the base case, the body, one call of itself
            e = "" if ret is None else " " + self.expr(ret, env, ctx, 1, False)[0]
            body += ["    if n == 0 {", "        return%s;" % e, "    }"]
        body += self.block_top(env, ctx, n)
        if rec:
            c = self.call(f, env, ctx)
            if c:
                if ret is None:
                    body.append("    %s;" % c)
                else:
                    rv = ctx.fresh()
                    body.append("    let %s: %s = %s;" % (rv, self.p.rs(ret), c))
                    env.add(Var(rv, ret, False, True))
        if ret is not None:
            e, _ = self.expr(ret, env, ctx, 0, False)
            body.append("    " + e)
        sig = []
        for pn, pt in params:
            if pn == "self":
                sig.append(self_kind)
            else:
                mut = any(v.name == pn and v.mut for v in env.frames[0])
                sig.append("%s%s: %s" % ("mut " if mut else "", pn, self.p.rs(pt)))
        head = "fn %s(%s)%s {" % (name, ", ".join(sig), "" if ret is None else " -> " + self.p.rs(ret))
        f.cost = max(1, ctx.budget[0]) * (8 if rec else 1)
        f.lines = ctx.budget[1] * (8 if rec else 1)
        f.src = [head] + body + ["}"]
        self.fns.append(f)

    def block_top(self, env, ctx, n):
        lines = []
        for _ in range(n):
            if ctx.budget[2] > self.stmt_cap:
                break
            lines += self.stmt(env, ctx, 1)
        return lines

    def gen_main(self):
        f = Fn("main", [], None)
        ctx = Ctx(f, [0, 0, 0])
        self.cur_ctx = ctx
        env = Env(self.globals)
        lines = []
        # call each function at least once with fresh arguments, print the result
        for g in self.fns:
            for _ in range(self.r.randint(1, 2)):
                if ctx.budget[0] + g.cost > self.cost_cap or ctx.budget[1] + g.lines > self.line_cap:
                    break
                lines += self.main_call(g, env, ctx)
            if self.chance(0.3):
                lines += self.stmt(env, ctx, 1)
        for _ in range(int(self.r.randint(0, 6) * self.size)):
            lines += self.stmt(env, ctx, 1)
        f.src = ["fn main() {"] + lines + ["}"]
        return f

    def main_call(self, g, env, ctx):
        """Locals for g's reference arguments, the call, and a print of the result."""
        out = []
        ctx.budget[0] += g.cost
        ctx.budget[1] += g.lines
        for pn, pt in g.params:
            k = kind(pt)
            if k in ("ref", "mut", "sl", "msl"):
                inner = pt[1]
                if k in ("sl", "msl"):
                    inner = ("arr", inner, self.r.randint(1, 6))
                if self.chance(0.6) or not any(v.ty == inner for v in env.vars()):
                    name = ctx.fresh("m")
                    e = self.lit_expr(inner, env, ctx, False) if not isinstance(inner, str) else self.expr(inner, env, ctx, 1, False)[0]
                    out.append("    let mut %s: %s = %s;" % (name, self.p.rs(inner), e))
                    env.add(Var(name, inner, True, False))
        ctx.budget[0] -= g.cost
        ctx.budget[1] -= g.lines
        c = self.call(g, env, ctx)
        if c is None:
            return out
        if g.ret is None:
            out.append("    %s;" % c)
        else:
            name = ctx.fresh("r")
            out.append("    let %s: %s = %s;" % (name, self.p.rs(g.ret), c))
            env.add(Var(name, g.ret, False, True))
            if is_nc(g.ret):
                return out
            spec = self.spec(g.ret) if isinstance(g.ret, str) else ":?"
            if "$" in spec or "*" in spec:
                spec = ""
            out.append('    println!("%s -> {%s}", %s);' % (g.name, spec, name))
            ctx.budget[1] += 1
        return out

    def generate(self):
        self.cost_cap = int(20000 * self.size)
        self.line_cap = int(400 * self.size)
        self.stmt_cap = int(60 * self.size)
        self.gen_types()
        if self.drop:
            self.gen_nc_types()
        if self.eq:
            self.pick_eq()
        if self.ord:
            self.pick_ord()
        if self.conv:
            self.pick_conv()
        self.gen_globals()
        self.val_structs = set()
        if self.m5:
            for name in sorted(self.p.structs):  # in order: a field's struct is decided first
                if any(self.has_val(ft) for _, ft in self.p.structs[name][1]):
                    self.val_structs.add(name)
        nf = max(1, int(self.r.randint(3, 9) * self.size))
        for i in range(nf):
            self.gen_fn(i)
        main = self.gen_main()
        o = ["// fuzz seed %s hazard %s" % (self.seed, self.hazard)]
        if self.m7:
            o.append("use std::collections::HashMap;\nuse std::collections::HashSet;\nuse std::collections::VecDeque;\n")
        o += self.emit_types()
        o += self.emit_nc_types()
        if self.m5:
            o += self.m5_source()
        if self.m6:
            o.append(self.M6_SRC)
        if self.m7:
            o.append(self.M7X_SRC)
        if self.m7:
            o.append(self.FM_SRC)
            o.append(self.CG_SRC)
            o.append(self.NX_SRC)
            if getattr(self, "rc_types", None):
                o.append(self.rc_source())
            if self.known_triggers:
                o.append(self.CG_KT_SRC)
        if self.m7 and self.enums:
            o.append(self.NICHE_SRC)
        if self.dyn_:
            o.append(self.DYN_SRC)
            o.append(self.DYN_KT_SRC)
        if self.eq:
            o += self.eq_source()
        if self.ord:
            o += self.ord_source()
        if self.conv:
            o += self.conv_source()
        o += self.global_src
        for name in sorted(self.helpers):
            o.append(self.helpers[name])
        # methods go in impl blocks, one per struct
        impls = {}
        for f in self.fns:
            if f.method_of:
                impls.setdefault(f.method_of, []).append(f)
        for f in self.fns:
            if not f.method_of:
                o += f.src
                o.append("")
        for s in sorted(impls):
            o.append("impl %s {" % s)
            for f in impls[s]:
                o += ["    " + l if l else l for l in f.src]
                o.append("")
            o[-1] = "}"
            o.append("")
        if self.io:
            head, src = IoGen(random.Random(self.seed ^ 0x10C0)).source()
            o = o[:1] + head + o[1:]
            main.src[0] = "fn main_body() {"
            o += main.src + [""] + src
        else:
            o += main.src
        return "\n".join(wrap(l) for l in "\n".join(o).split("\n")) + "\n"


class IoGen:
    """--io: a program's input (//@ run-args, //@ stdin: a JSON string that fuzz.py writes to
    in/NAME.stdin, as run.sh's NAME.stdin) and the code reading it, plus fs in the fresh cwd.
    main_body() is the ordinary program; main returns io::Result<()>."""
    WORDS = ["abc", "12", "-7", "x", "0", "007", "+5", "4294967296", "-2147483648", "café", "a,b",
             "--flag=3", "-q", "99999999999", "ß", "1e3", "", " pad ", "b\\s", 'q"t']
    ARGS = ["abc", "12", "-7", "x", "0", "--flag=3", "-q", "007", "+5", "4294967296", "café", "a,b", "-", "--"]

    # str's lines() and split_whitespace() (std's plan 3.7, not in 0ea0dd7): off until it merges
    STR_ITER = True

    def __init__(self, r):
        self.r = r
        self.n = 0

    def chance(self, p):
        return self.r.random() < p

    def pick(self, xs):
        return self.r.choice(xs)

    def fresh(self, p):
        self.n += 1
        return "%s%d" % (p, self.n)

    def stdin_text(self):
        c = self.r.random()
        if c < 0.12:
            return ""
        nl = "\r\n" if self.chance(0.2) else "\n"
        lines = []
        for _ in range(self.r.randint(1, 6)):
            k = self.r.randint(0, 3)
            lines.append(" ".join(self.pick(self.WORDS) for _ in range(k)))
        t = nl.join(lines)
        if not self.chance(0.25):  # else no final newline
            t += nl
        return t

    def lit(self):
        return '"%s"' % self.pick(["", "one", "two words", "line\\n", "a\\nb\\n", "a\\r\\nb", "tab\\there", "caf\\u{e9}",
                                   "12\\n-3\\nx\\n", "\\n\\n", "end"])

    def source(self):
        args = [self.pick(self.ARGS) for _ in range(self.r.randint(0, 4))]
        stdin = self.stdin_text()
        import json
        head = ["//@ run-args: %s" % " ".join(args) if args else "//@ run-args:",
                "//@ stdin: %s" % json.dumps(stdin, ensure_ascii=False)]
        o = ["use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};", "use std::fs::{self, File};", ""]
        o += self.args_fn() + [""] + self.stdin_fn() + [""] + self.fs_fn() + [""] + self.err_fn() + [""]
        o.append("fn main() -> io::Result<()> {")
        o.append("    main_body();")
        steps = ["io_args();", "io_stdin()?;", "io_fs()?;", "io_err();"]
        self.r.shuffle(steps)
        for st in steps:
            o.append("    " + st)
        c = self.r.random()
        if c < 0.12:
            o.append('    println!("exit");')
            o.append("    std::process::exit(%d);" % self.r.randint(0, 9))
        elif c < 0.2:
            o.append('    println!("err out");')
            o.append('    File::open("no_such_dir/x")?;')
        o.append("    Ok(())")
        o.append("}")
        return head, o

    def args_fn(self):
        o = ["fn io_args() {", "    let args: Vec<String> = std::env::args().collect();",
             '    println!("args {} {:?}", args.len(), &args[1..]);']
        c = self.r.randint(0, 3)
        if c == 0:
            o.append('    println!("argsum {}", std::env::args().skip(1).map(|a| a.len()).sum::<usize>());')
        elif c == 1:
            o.append("    for a in std::env::args().skip(1) {")
            o.append('        match a.parse::<i32>() { Ok(v) => println!("arg int {}", v), Err(e) => println!("arg {:?}: {}", a, e) }')
            o.append("    }")
        elif c == 2:
            o.append('    println!("nth {:?} {:?}", std::env::args().nth(1), std::env::args().nth(%d));' % self.r.randint(2, 5))
        else:
            o.append('    println!("count {}", std::env::args().count());')
        o.append("}")
        return o

    def stdin_fn(self):
        o = ["fn io_stdin() -> io::Result<()> {"]
        c = self.r.randint(0, 3)
        if c in (0, 1):
            # read_line a few times (0 at EOF), then the rest
            for _ in range(self.r.randint(1, 3)):
                v = self.fresh("s")
                o.append("    let mut %s = String::new();" % v)
                o.append("    let n = io::stdin().read_line(&mut %s)?;" % v)
                o.append('    println!("rl {} {:?} {:?}", n, %s, %s.trim_end());' % (v, v))
        if c in (1, 2):
            o.append("    for (i, line) in io::stdin().lines().enumerate() {")
            o.append("        let line = line?;")
            if self.chance(0.5) or not self.STR_ITER:
                if self.chance(0.5):
                    o.append('        println!("ln {} {:?} {}", i, line, line.len());')
                else:
                    o.append('        match line.trim().parse::<i64>() { Ok(v) => println!("ln {} int {}", i, v), Err(e) => println!("ln {} {:?} {}", i, line, e) }')
            else:
                o.append("        for w in line.split_whitespace() {")
                o.append('            match w.parse::<i64>() { Ok(v) => println!("w {} int {}", i, v), Err(e) => println!("w {} {:?} {}", i, w, e) }')
                o.append("        }")
            o.append("    }")
        if c == 3:
            o.append("    let mut all = String::new();")
            o.append("    let n = io::stdin().read_to_string(&mut all)?;")
            if self.STR_ITER:
                o.append('    println!("all {} {:?} {}", n, all, all.lines().count());')
                o.append("    for l in all.lines() {")
                o.append('        println!("al {:?}", l);')
                o.append("    }")
            else:
                o.append('    println!("all {} {:?} {:?}", n, all, all.trim_end());')
        o.append("    Ok(())")
        o.append("}")
        return o

    def fs_fn(self):
        o = ["fn io_fs() -> io::Result<()> {"]
        a, b = self.fresh("f") + ".txt", self.fresh("g") + ".txt"
        o.append('    fs::write("%s", %s)?;' % (a, self.lit()))
        for _ in range(self.r.randint(1, 4)):
            c = self.r.randint(0, 5)
            if c == 0:
                o.append('    let t = fs::read_to_string("%s")?;' % a)
                o.append('    println!("rd {:?} {}", t, t.len());')
            elif c == 1:
                o.append('    let f = File::open("%s")?;' % a)
                o.append("    for l in BufReader::new(f).lines() {")
                o.append('        println!("fl {:?}", l?);')
                o.append("    }")
            elif c == 2:
                o.append("    {")
                o.append('        let mut w = BufWriter::new(File::create("%s")?);' % b)
                for _ in range(self.r.randint(1, 3)):
                    if self.chance(0.5):
                        o.append('        write!(w, "{}-{} ", %d, %s)?;' % (self.r.randint(-99, 99), self.lit()))
                    else:
                        o.append('        writeln!(w, "{:>4}|{:?}", %d, %s)?;' % (self.r.randint(0, 999), self.lit()))
                o.append("    }")
                o.append('    println!("bw {:?}", fs::read_to_string("%s")?);' % b)
            elif c == 3:
                o.append('    fs::write("%s", %s)?;' % (a, self.lit()))
                o.append('    println!("rw {:?}", fs::read_to_string("%s")?);' % a)
            elif c == 4:
                o.append('    let mut f = File::create("%s")?;' % b)
                o.append('    f.write_all(%s.as_bytes())?;' % self.lit())
                o.append("    drop(f);")
                o.append('    let mut s = String::new();')
                o.append('    let n = File::open("%s")?.read_to_string(&mut s)?;' % b)
                o.append('    println!("wa {} {:?}", n, s);')
            else:
                o.append('    fs::remove_file("%s")?;' % a)
                o.append('    match fs::read_to_string("%s") {' % a)
                o.append('        Ok(t) => println!("still {:?}", t),')
                o.append('        Err(e) => println!("gone {} | {:?} | {:?}", e, e, e.kind()),')
                o.append("    }")
                o.append('    fs::write("%s", %s)?;' % (a, self.lit()))
        o.append("    Ok(())")
        o.append("}")
        return o

    def err_fn(self):
        o = ["fn io_open(p: &str) -> io::Result<String> {",
             "    let mut s = String::new();",
             "    File::open(p)?.read_to_string(&mut s)?;",
             "    Ok(s)",
             "}",
             "",
             "fn io_err() {"]
        p = self.pick(["missing.txt", "no_such_dir/x.txt", ""])
        o.append('    match io_open("%s") {' % p)
        c = self.r.randint(0, 2)
        if c == 0:
            o.append('        Err(e) => println!("e {}", e),')
        elif c == 1:
            o.append('        Err(e) => println!("e {:?}", e),')
        else:
            o.append('        Err(e) => println!("e {:?} {}", e.kind(), e.kind() == io::ErrorKind::NotFound),')
        o.append('        Ok(s) => println!("ok {:?}", s),')
        o.append("    }")
        if self.chance(0.4):
            o.append('    println!("rm {:?}", fs::remove_file("missing.txt").is_err());')
        o.append("}")
        return o


def main(argv):
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("seed", type=int)
    ap.add_argument("--size", type=float, default=1.0)
    ap.add_argument("--hazard", type=float, default=None)
    ap.add_argument("--m5", action="store_true")
    ap.add_argument("--drop", type=int, default=None, help="1: non-Copy types and moves, 0: none (default: per seed)")
    ap.add_argument("--qpath", action="store_true", help="with --m5: qualified paths <T as Trait>::f")
    ap.add_argument("--known-triggers", action="store_true", help="also what triggers known, unfixed rsc bugs")
    ap.add_argument("--clone", action="store_true", help="Clone on the Drop types (with --drop)")
    ap.add_argument("--eq", action="store_true", help="PartialEq/Eq by hand, PartialEq<T>, generic and UFCS ==")
    ap.add_argument("--ord", action="store_true", help="PartialOrd/Ord: derives, by hand, cmp, max/min/clamp")
    ap.add_argument("--heap", action="store_true", help="String, Vec<T>, Box<T> as Drop types (with --drop)")
    ap.add_argument("--conv", action="store_true", help="Default, From/Into, ? through a From error conversion")
    ap.add_argument("--node-max", type=int, default=None, help="nodes in one expression (NODE_MAX); 0: no bound")
    ap.add_argument("--m6", action="store_true", help="closures: captures, Fn/FnMut/FnOnce through generics, drop order")
    ap.add_argument("--m7", action="store_true", help="iterators, sorts, HashMap (implies --m6)")
    ap.add_argument("--num", action="store_true", help="the primitive types' methods (wrapping, checked, pow, char classes, ..)")
    ap.add_argument("--enums", action="store_true", help="more enums, Options and Results; enums of up to two words")
    ap.add_argument("--io", action="store_true", help="stdin, env::args, fs in the cwd, io::Error, process::exit")
    a = ap.parse_args(argv[1:])
    sys.stdout.write(Gen(a.seed, a.size, a.hazard, a.m5, None if a.drop is None else bool(a.drop), a.qpath,
                         a.known_triggers, clone=a.clone, eq=a.eq, ord=a.ord, heap=a.heap, conv=a.conv,
                         node_max=a.node_max, m6=a.m6, m7=a.m7, num=a.num, enums=a.enums, io=a.io).generate())


if __name__ == "__main__":
    main(sys.argv)
