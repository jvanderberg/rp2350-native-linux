#!/usr/bin/env python3
"""gen_c.py NFUNC OUT.c: C shaped like what an IR->C backend for the Rust
subset would emit (one label per basic block, temporaries declared up
front, enum structs with a tag, bounds checks and hand-written overflow
checks calling a panic function, drop flags). Used to time tcc and to
measure its memory on such input, and to compare its code with gcc's.
Self-contained: no #include, so header parsing doesn't dominate."""
import random
import sys

n = int(sys.argv[1])
random.seed(1)
out = []
w = out.append
w("""typedef unsigned int u32; typedef int i32; typedef unsigned char u8;
typedef struct { u32 tag; union { i32 some; struct { i32 a, b; } pair; } u; } Opt;
typedef struct { i32 *ptr; u32 len; u32 cap; } Vec;
typedef struct { const u8 *ptr; u32 len; } Str;
extern void rs_panic_bounds(u32 idx, u32 len, const char *loc) __attribute__((noreturn));
extern void rs_panic_overflow(const char *loc) __attribute__((noreturn));
extern void rs_vec_push(Vec *v, i32 x);
extern void rs_vec_drop(Vec *v);
extern void rs_print_i32(i32 x);
""")
for f in range(n):
    w("i32 f%d(Vec *v0, i32 a0, Opt *o0) {" % f)
    w("  i32 t0, t1, t2, t3, t4, t5, t6, t7; u32 i0, i1; Opt q0; Vec l0; u8 df0 = 0;")
    w("  goto bb0;")
    nb = 12
    for b in range(nb):
        w("bb%d:" % b)
        k = random.randrange(5)
        if k == 0:
            w("  i0 = (u32)a0 + %du; i1 = v0->len;" % b)
            w("  if (i0 >= i1) rs_panic_bounds(i0, i1, \"src/main.rs:%d:%d\");" % (f, b))
            w("  t%d = v0->ptr[i0];" % random.randrange(8))
        elif k == 1:
            x, y, z = random.sample(range(8), 3)
            w("  t%d = (i32)((u32)t%d + (u32)t%d);" % (z, x, y))
            w("  if (((t%d ^ t%d) & (t%d ^ t%d)) < 0) rs_panic_overflow(\"src/main.rs:%d:%d\");" % (x, z, y, z, f, b))
        elif k == 2:
            w("  switch (o0->tag) { case 0: t1 = 0; break; case 1: t1 = o0->u.some; break;")
            w("  default: t1 = o0->u.pair.a * o0->u.pair.b; break; }")
            w("  q0.tag = 1; q0.u.some = t1 + %d; *o0 = q0;" % b)
        elif k == 3:
            w("  l0.ptr = 0; l0.len = 0; l0.cap = 0; df0 = 1;")
            w("  rs_vec_push(&l0, t%d); rs_print_i32(t%d);" % (random.randrange(8), random.randrange(8)))
            w("  if (df0) { df0 = 0; rs_vec_drop(&l0); }")
        else:
            w("  t%d = a0 * %d + t%d; if (t%d < %d) goto bb%d;" % (
                random.randrange(8), b + 3, random.randrange(8),
                random.randrange(8), b * 7, min(nb - 1, b + 2)))
        if b + 1 < nb:
            w("  goto bb%d;" % (b + 1))
    w("  return t0 + t1 + t2 + t3 + t4 + t5 + t6 + t7;")
    w("}")
open(sys.argv[2], "w").write("\n".join(out) + "\n")
