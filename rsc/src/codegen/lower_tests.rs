//! Lowering tests on hand-built IR (until workstream E's builder lands).
//!
//! Each program is compiled to an object here; with `RSC_LOWER_OUT=DIR`
//! the objects go to DIR with what running them must give (NAME.o,
//! NAME.stdout, NAME.status, NAME.loc), and `harness/lower-link-test.sh`
//! links them with the board's tcc and librsrt.a under qemu-arm and
//! checks them.

use alloc::string::String;
use alloc::vec::Vec;

use super::irb::*;
use crate::codegen::lower::{compile, CgOpts, Session};
use crate::ir::*;
use crate::syntax::ast::Sp;
use crate::ty::*;

pub struct Prog {
    pub name: &'static str,
    pub c: Crate,
    pub stdout: String,
    pub status: i32,
    /// `FILE:LINE:COL` of the panic
    pub loc: Option<&'static str>,
}

fn prog(name: &'static str, c: Crate, stdout: &str, status: i32, loc: Option<&'static str>) -> Prog {
    Prog { name, c, stdout: String::from(stdout), status, loc }
}

fn hello() -> Prog {
    let mut c = Crate::new("fn main() {\n    println!(\"Hello, world!\");\n}\n");
    let unit = c.unit();
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let b = f.bb();
    let b = f.print(&mut c, b, "Hello, world!\n");
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("hello", c, "Hello, world!\n", 0, None)
}

fn ints() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let unit = c.unit();
    let (i8t, u8t, i32t, u32t, i64t, u64t) = (
        c.int(IntTy::I8),
        c.int(IntTy::U8),
        c.int(IntTy::I32),
        c.int(IntTy::U32),
        c.int(IntTy::I64),
        c.int(IntTy::U64),
    );
    let (bt, f64t) = (c.bool(), c.f64());
    let (fi32, fu32, fi64, fu64, fbool, ff64) = (c.fmt_i32, c.fmt_u32, c.fmt_i64, c.fmt_u64, c.fmt_bool, c.fmt_f64);
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let sp = Sp::default();
    let mut b = f.bb();
    let neg32 = |v: i32| v as u32 as u64;
    let neg64 = |v: i64| v as u64;

    let x = f.tmp(i32t);
    b = f.checked(&mut c, b, pl(x), BinOp::Mul, ci(i32t, 6), ci(i32t, 7), i32t, sp);
    b = f.print_with(&mut c, b, fi32, cp(x));
    b = f.print_with(&mut c, b, fi32, ci(i32t, neg32(-17)));
    b = f.print_with(&mut c, b, fi32, ci(i32t, 0x8000_0000));
    b = f.print_with(&mut c, b, fu32, ci(u32t, 0xffff_ffff));
    b = f.print_with(&mut c, b, fu64, ci(u64t, 12345678901234));
    // i64: -98765 * 100000 - 43210
    let y = f.tmp(i64t);
    let z = f.tmp(i64t);
    let xx = f.tmp(i64t);
    f.set(b, pl(xx), Rvalue::Use(ci(i64t, neg64(-98765))));
    b = f.checked(&mut c, b, pl(y), BinOp::Mul, cp(xx), ci(i64t, 100000), i64t, sp);
    b = f.checked(&mut c, b, pl(z), BinOp::Sub, cp(y), ci(i64t, 43210), i64t, sp);
    b = f.print_with(&mut c, b, fi64, cp(z));
    // u8 200 + 55, i8 -100 - 28
    let a8 = f.tmp(u8t);
    let w = f.tmp(u32t);
    b = f.checked(&mut c, b, pl(a8), BinOp::Add, ci(u8t, 200), ci(u8t, 55), u8t, sp);
    f.set(b, pl(w), Rvalue::Cast(CastKind::IntToInt, cp(a8), u32t));
    b = f.print_with(&mut c, b, fu32, cp(w));
    let s8 = f.tmp(i8t);
    let s32 = f.tmp(i32t);
    b = f.checked(&mut c, b, pl(s8), BinOp::Sub, ci(i8t, (-100i8) as u8 as u64), ci(i8t, 28), i8t, sp);
    f.set(b, pl(s32), Rvalue::Cast(CastKind::IntToInt, cp(s8), i32t));
    b = f.print_with(&mut c, b, fi32, cp(s32));
    // division
    let p100 = f.tmp(i32t);
    let m100 = f.tmp(i32t);
    let seven = f.tmp(i32t);
    let q = f.tmp(i32t);
    f.set(b, pl(p100), Rvalue::Use(ci(i32t, 100)));
    f.set(b, pl(m100), Rvalue::Use(ci(i32t, neg32(-100))));
    f.set(b, pl(seven), Rvalue::Use(ci(i32t, 7)));
    for (a, op) in [(p100, BinOp::Div), (p100, BinOp::Rem), (m100, BinOp::Div), (m100, BinOp::Rem)] {
        f.set(b, pl(q), Rvalue::BinOp(op, cp(a), cp(seven)));
        b = f.print_with(&mut c, b, fi32, cp(q));
    }
    let q64 = f.tmp(u64t);
    f.set(b, pl(q64), Rvalue::BinOp(BinOp::Div, ci(u64t, 12345678901234), ci(u64t, 1000)));
    b = f.print_with(&mut c, b, fu64, cp(q64));
    // shifts
    let sh = f.tmp(i32t);
    b = f.checked(&mut c, b, pl(sh), BinOp::Shl, ci(i32t, 1), ci(u32t, 10), i32t, sp);
    b = f.print_with(&mut c, b, fi32, cp(sh));
    b = f.checked(&mut c, b, pl(sh), BinOp::Shr, ci(i32t, neg32(-1024)), ci(u32t, 3), i32t, sp);
    b = f.print_with(&mut c, b, fi32, cp(sh));
    let sh64 = f.tmp(u64t);
    b = f.checked(&mut c, b, pl(sh64), BinOp::Shl, ci(u64t, 1), ci(i32t, 40), u64t, sp);
    b = f.print_with(&mut c, b, fu64, cp(sh64));
    // comparisons
    let t = f.tmp(bt);
    let one64 = f.tmp(i64t);
    f.set(b, pl(one64), Rvalue::Use(ci(i64t, 1)));
    for (op, x, y) in [
        (BinOp::Lt, ci(i32t, 3), ci(i32t, 5)),
        (BinOp::Lt, ci(i64t, neg64(-1)), cp(one64)),
        (BinOp::Gt, ci(u32t, 0xffff_ffff), ci(u32t, 1)),
        (BinOp::Eq, ci(i32t, 5), ci(i32t, 6)),
    ] {
        f.set(b, pl(t), Rvalue::BinOp(op, x, y));
        b = f.print_with(&mut c, b, fbool, cp(t));
    }
    // casts
    let c8 = f.tmp(u8t);
    f.set(b, pl(c8), Rvalue::Cast(CastKind::IntToInt, ci(i32t, 300), u8t));
    f.set(b, pl(w), Rvalue::Cast(CastKind::IntToInt, cp(c8), u32t));
    b = f.print_with(&mut c, b, fu32, cp(w));
    let c64 = f.tmp(u64t);
    f.set(b, pl(c64), Rvalue::Cast(CastKind::IntToInt, ci(i32t, neg32(-1)), u64t));
    b = f.print_with(&mut c, b, fu64, cp(c64));
    // floats
    let fl = f.tmp(f64t);
    f.set(b, pl(fl), Rvalue::BinOp(BinOp::Mul, cf(f64t, 2.5), cf(f64t, 4.0)));
    b = f.print_with(&mut c, b, ff64, cp(fl));
    f.set(b, pl(q), Rvalue::Cast(CastKind::FloatToInt, cp(fl), i32t));
    b = f.print_with(&mut c, b, fi32, cp(q));
    f.set(b, pl(fl), Rvalue::BinOp(BinOp::Add, cf(f64t, 1.5), cf(f64t, 3.0)));
    b = f.print_with(&mut c, b, ff64, cp(fl));
    f.set(b, pl(fl), Rvalue::Cast(CastKind::IntToFloat, cp(seven), f64t));
    f.set(b, pl(fl), Rvalue::BinOp(BinOp::Div, cp(fl), cf(f64t, 2.0)));
    b = f.print_with(&mut c, b, ff64, cp(fl));
    // u64 checked multiply
    let m64 = f.tmp(u64t);
    b = f.checked(&mut c, b, pl(m64), BinOp::Mul, ci(u64t, 1 << 32), ci(u64t, 3), u64t, sp);
    b = f.print_with(&mut c, b, fu64, cp(m64));
    // unary
    f.set(b, pl(q), Rvalue::UnOp(UnOp::Neg, ci(i32t, 5)));
    b = f.print_with(&mut c, b, fi32, cp(q));
    f.set(b, pl(w), Rvalue::UnOp(UnOp::Not, ci(u32t, 0)));
    b = f.print_with(&mut c, b, fu32, cp(w));
    f.set(b, pl(t), Rvalue::UnOp(UnOp::Not, ci(bt, 1)));
    b = f.print_with(&mut c, b, fbool, cp(t));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    let out = "42\n-17\n-2147483648\n4294967295\n12345678901234\n-9876543210\n255\n-128\n14\n2\n-14\n-2\n\
               12345678901\n1024\n-128\n1099511627776\ntrue\ntrue\ntrue\nfalse\n44\n18446744073709551615\n\
               10\n10\n4.5\n3.5\n12884901888\n-5\n4294967295\nfalse\n";
    prog("ints", c, out, 0, None)
}

const OVF_SRC: &str = "fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\nfn main() {\n    println!(\"before\");\n    let x = add(2147483647, 1);\n    println!(\"{}\", x);\n}\n";

fn overflow() -> Prog {
    let mut c = Crate::new(OVF_SRC);
    let (unit, i32t) = (c.unit(), c.int(IntTy::I32));
    let fi32 = c.fmt_i32;
    let add = c.local_fn("add", &[i32t, i32t], i32t);
    let mut f = Fb::new(&c, add);
    let b = f.bb();
    let sp = c.span("a + b");
    let (x, y) = (f.arg(0), f.arg(1));
    let b = f.checked(&mut c, b, pl(RETURN_PLACE), BinOp::Add, cp(x), cp(y), i32t, sp);
    f.ret(b);
    f.finish(&mut c);
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let b = f.bb();
    let b = f.print(&mut c, b, "before\n");
    let r = f.tmp(i32t);
    let b = f.call(b, Callee::Fn(add), alloc::vec![ci(i32t, 2147483647), ci(i32t, 1)], pl(r));
    let b = f.print_with(&mut c, b, fi32, cp(r));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("overflow", c, "before\n", 101, Some("t.rs:2:5"))
}

const BOUNDS_SRC: &str = "fn get(a: [i32; 3], i: usize) -> i32 {\n    a[i]\n}\nfn main() {\n    let a = [10, 20, 30];\n    println!(\"{}\", get(a, 1));\n    println!(\"{}\", get(a, 5));\n}\n";

fn bounds() -> Prog {
    let mut c = Crate::new(BOUNDS_SRC);
    let (unit, i32t, us, bt) = (c.unit(), c.int(IntTy::I32), c.int(IntTy::Usize), c.bool());
    let arr = c.tcx.intern(TyKind::Array(i32t, 3));
    let fi32 = c.fmt_i32;
    let get = c.local_fn("get", &[arr, us], i32t);
    let mut f = Fb::new(&c, get);
    let b = f.bb();
    let (a, i) = (f.arg(0), f.arg(1));
    let n = f.tmp(us);
    let lt = f.tmp(bt);
    f.set(b, pl(n), Rvalue::Use(ci(us, 3)));
    f.set(b, pl(lt), Rvalue::BinOp(BinOp::Lt, cp(i), cp(n)));
    let b1 = f.bb();
    let sp = c.span("a[i]");
    f.term(
        b,
        TermKind::Assert {
            cond: mv(lt),
            expected: true,
            msg: AssertKind::Bounds { len: mv(n), index: cp(i) },
            target: b1,
        },
        sp,
    );
    f.set(b1, pl(RETURN_PLACE), Rvalue::Use(Operand::Copy(Place { local: a, proj: alloc::vec![Proj::Index(i)] })));
    f.ret(b1);
    f.finish(&mut c);
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let b = f.bb();
    let a = f.tmp(arr);
    f.set(b, pl(a), Rvalue::Aggregate(AggKind::Array(i32t), alloc::vec![ci(i32t, 10), ci(i32t, 20), ci(i32t, 30)]));
    let r = f.tmp(i32t);
    let b = f.call(b, Callee::Fn(get), alloc::vec![cp(a), ci(us, 1)], pl(r));
    let b = f.print_with(&mut c, b, fi32, cp(r));
    let b = f.call(b, Callee::Fn(get), alloc::vec![cp(a), ci(us, 5)], pl(r));
    let b = f.print_with(&mut c, b, fi32, cp(r));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("bounds", c, "20\n", 101, Some("t.rs:2:5"))
}

fn loops() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, i32t, u32t, us, bt) = (c.unit(), c.int(IntTy::I32), c.int(IntTy::U32), c.int(IntTy::Usize), c.bool());
    let fi32 = c.fmt_i32;
    let sp = Sp::default();
    let e = c.adt("E", AdtKind::Enum, &[(0, &[]), (1, &[]), (2, &[]), (3, &[]), (4, &[])]);
    let opt = c.adt("Opt", AdtKind::Enum, &[(0, &[]), (1, &[i32t])]);
    let ea = match c.tcx.kind(e) {
        TyKind::Adt(a, _) => *a,
        _ => unreachable!(),
    };
    let oa = match c.tcx.kind(opt) {
        TyKind::Adt(a, _) => *a,
        _ => unreachable!(),
    };

    // fn mk(k: u32) -> E
    let mk = c.local_fn("mk", &[u32t], e);
    let mut f = Fb::new(&c, mk);
    let b0 = f.bb();
    let vs: Vec<Bb> = (0..5).map(|_| f.bb()).collect();
    f.term(
        b0,
        TermKind::SwitchInt {
            discr: cp(f.arg(0)),
            targets: (0..4).map(|k| (k as u64, vs[k])).collect(),
            otherwise: vs[4],
        },
        sp,
    );
    for (k, &bb) in vs.iter().enumerate() {
        f.set(bb, pl(RETURN_PLACE), Rvalue::Aggregate(AggKind::Adt(ea, k as u32, Vec::new()), Vec::new()));
        f.ret(bb);
    }
    f.finish(&mut c);

    // fn half(x: i32) -> Opt
    let half = c.local_fn("half", &[i32t], opt);
    let mut f = Fb::new(&c, half);
    let b0 = f.bb();
    let r = f.tmp(i32t);
    let x = f.arg(0);
    f.set(b0, pl(r), Rvalue::BinOp(BinOp::Rem, cp(x), ci(i32t, 2)));
    let (some, none) = (f.bb(), f.bb());
    f.term(b0, TermKind::SwitchInt { discr: cp(r), targets: alloc::vec![(0, some)], otherwise: none }, sp);
    let h = f.tmp(i32t);
    f.set(some, pl(h), Rvalue::BinOp(BinOp::Div, cp(x), ci(i32t, 2)));
    f.set(some, pl(RETURN_PLACE), Rvalue::Aggregate(AggKind::Adt(oa, 1, Vec::new()), alloc::vec![cp(h)]));
    f.ret(some);
    f.stmt(none, StmtKind::SetDiscriminant(pl(RETURN_PLACE), 0));
    f.ret(none);
    f.finish(&mut c);

    // fn sum_slice(s: &[i32]) -> i32
    let sl = c.tcx.intern(TyKind::Slice(i32t));
    let slr = c.tcx.intern(TyKind::Ref(Mutbl::Not, sl));
    let sum_slice = c.local_fn("sum_slice", &[slr], i32t);
    let mut f = Fb::new(&c, sum_slice);
    let s = f.arg(0);
    let deref = Place { local: s, proj: alloc::vec![Proj::Deref] };
    let (i, n, t, n2, lt) = (f.tmp(us), f.tmp(us), f.tmp(bt), f.tmp(us), f.tmp(bt));
    let b0 = f.bb();
    let head = f.bb();
    f.set(b0, pl(i), Rvalue::Use(ci(us, 0)));
    f.set(b0, pl(RETURN_PLACE), Rvalue::Use(ci(i32t, 0)));
    f.goto(b0, head);
    f.set(head, pl(n), Rvalue::Len(deref.clone()));
    f.set(head, pl(t), Rvalue::BinOp(BinOp::Lt, cp(i), cp(n)));
    let (body, end) = (f.bb(), f.bb());
    f.term(head, TermKind::SwitchInt { discr: cp(t), targets: alloc::vec![(0, end)], otherwise: body }, sp);
    f.set(body, pl(n2), Rvalue::Len(deref.clone()));
    f.set(body, pl(lt), Rvalue::BinOp(BinOp::Lt, cp(i), cp(n2)));
    let b2 = f.bb();
    f.term(
        body,
        TermKind::Assert { cond: cp(lt), expected: true, msg: AssertKind::Bounds { len: cp(n2), index: cp(i) }, target: b2 },
        sp,
    );
    let el = f.tmp(i32t);
    f.set(b2, pl(el), Rvalue::Use(Operand::Copy(Place { local: s, proj: alloc::vec![Proj::Deref, Proj::Index(i)] })));
    let b3 = f.checked(&mut c, b2, pl(RETURN_PLACE), BinOp::Add, cp(RETURN_PLACE), cp(el), i32t, sp);
    let b4 = f.checked(&mut c, b3, pl(i), BinOp::Add, cp(i), ci(us, 1), us, sp);
    f.goto(b4, head);
    f.ret(end);
    f.finish(&mut c);

    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let (i, sum, t) = (f.tmp(i32t), f.tmp(i32t), f.tmp(bt));
    let b0 = f.bb();
    let head = f.bb();
    f.set(b0, pl(i), Rvalue::Use(ci(i32t, 1)));
    f.set(b0, pl(sum), Rvalue::Use(ci(i32t, 0)));
    f.goto(b0, head);
    f.set(head, pl(t), Rvalue::BinOp(BinOp::Le, cp(i), ci(i32t, 10)));
    let (body, end) = (f.bb(), f.bb());
    f.term(head, TermKind::SwitchInt { discr: cp(t), targets: alloc::vec![(0, end)], otherwise: body }, sp);
    let b1 = f.checked(&mut c, body, pl(sum), BinOp::Add, cp(sum), cp(i), i32t, sp);
    let b2 = f.checked(&mut c, b1, pl(i), BinOp::Add, cp(i), ci(i32t, 1), i32t, sp);
    f.goto(b2, head);
    let mut b = f.print_with(&mut c, end, fi32, cp(sum));
    // the enum, through a dense switch
    let (k, ev, d) = (f.tmp(u32t), f.tmp(e), f.tmp(Isize(&mut c)));
    f.set(b, pl(k), Rvalue::Use(ci(u32t, 0)));
    let lhead = f.bb();
    f.goto(b, lhead);
    let lbody = f.call(lhead, Callee::Fn(mk), alloc::vec![cp(k)], pl(ev));
    f.set(lbody, pl(d), Rvalue::Discriminant(pl(ev)));
    let arms: Vec<Bb> = (0..5).map(|_| f.bb()).collect();
    let unr = f.bb();
    f.term(unr, TermKind::Unreachable, sp);
    f.term(
        lbody,
        TermKind::SwitchInt { discr: cp(d), targets: (0..5).map(|v| (v as u64, arms[v])).collect(), otherwise: unr },
        sp,
    );
    let next = f.bb();
    for (v, &arm) in arms.iter().enumerate() {
        let s = ["a", "b", "c", "d", "e"][v];
        let after = f.print(&mut c, arm, s);
        f.goto(after, next);
    }
    let n2 = f.checked(&mut c, next, pl(k), BinOp::Add, cp(k), ci(u32t, 1), u32t, sp);
    f.set(n2, pl(t), Rvalue::BinOp(BinOp::Lt, cp(k), ci(u32t, 5)));
    let after = f.bb();
    f.term(n2, TermKind::SwitchInt { discr: cp(t), targets: alloc::vec![(0, after)], otherwise: lhead }, sp);
    b = f.print(&mut c, after, "\n");
    // Opt, through Discriminant and Downcast
    let (o, od) = (f.tmp(opt), f.tmp(Isize(&mut c)));
    for x in [4u64, 7] {
        let b1 = f.call(b, Callee::Fn(half), alloc::vec![ci(i32t, x)], pl(o));
        f.set(b1, pl(od), Rvalue::Discriminant(pl(o)));
        let (s, nn, join) = (f.bb(), f.bb(), f.bb());
        f.term(b1, TermKind::SwitchInt { discr: cp(od), targets: alloc::vec![(1, s)], otherwise: nn }, sp);
        let v = Operand::Copy(Place { local: o, proj: alloc::vec![Proj::Downcast(1), Proj::Field(0)] });
        let s2 = f.print_with(&mut c, s, fi32, v);
        f.goto(s2, join);
        let n2 = f.print(&mut c, nn, "none\n");
        f.goto(n2, join);
        b = join;
    }
    // a slice of an array
    let arr = c.tcx.intern(TyKind::Array(i32t, 3));
    let arr_ref = c.tcx.intern(TyKind::Ref(Mutbl::Not, arr));
    let (a, ar, sv, tot) = (f.tmp(arr), f.tmp(arr_ref), f.tmp(slr), f.tmp(i32t));
    f.set(b, pl(a), Rvalue::Aggregate(AggKind::Array(i32t), alloc::vec![ci(i32t, 10), ci(i32t, 20), ci(i32t, 30)]));
    f.set(b, pl(ar), Rvalue::Ref(BorrowKind::Shared, pl(a)));
    f.set(b, pl(sv), Rvalue::Cast(CastKind::Unsize, cp(ar), slr));
    let b = f.call(b, Callee::Fn(sum_slice), alloc::vec![cp(sv)], pl(tot));
    let b = f.print_with(&mut c, b, fi32, cp(tot));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("loops", c, "55\nabcde\n2\nnone\n60\n", 0, None)
}

#[allow(non_snake_case)]
fn Isize(c: &mut Crate) -> TyId {
    c.int(IntTy::Isize)
}

fn calls() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, i32t, u32t, i64t, u8t, bt) =
        (c.unit(), c.int(IntTy::I32), c.int(IntTy::U32), c.int(IntTy::I64), c.int(IntTy::U8), c.bool());
    let sref = c.str_ref();
    let (fi32, fu32, fi64, fstr, fbool) = (c.fmt_i32, c.fmt_u32, c.fmt_i64, c.fmt_str, c.fmt_bool);
    let sp = Sp::default();

    // fn many(a: i32, b: i64, c: &str, d: i32, e: u8, g: i32) -> i32
    let many = c.local_fn("many", &[i32t, i64t, sref, i32t, u8t, i32t], i32t);
    let mut f = Fb::new(&c, many);
    let mut b = f.bb();
    b = f.print_with(&mut c, b, fi32, cp(f.arg(0)));
    b = f.print_with(&mut c, b, fi64, cp(f.arg(1)));
    b = f.print_with(&mut c, b, fstr, cp(f.arg(2)));
    b = f.print_with(&mut c, b, fi32, cp(f.arg(3)));
    let e32 = f.tmp(i32t);
    f.set(b, pl(e32), Rvalue::Cast(CastKind::IntToInt, cp(f.arg(4)), i32t));
    b = f.print_with(&mut c, b, fi32, cp(e32));
    b = f.print_with(&mut c, b, fi32, cp(f.arg(5)));
    let acc = f.tmp(i32t);
    f.set(b, pl(acc), Rvalue::BinOp(BinOp::Add, cp(f.arg(0)), cp(f.arg(3))));
    f.set(b, pl(acc), Rvalue::BinOp(BinOp::Add, cp(acc), cp(e32)));
    f.set(b, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Add, cp(acc), cp(f.arg(5))));
    f.ret(b);
    f.finish(&mut c);

    // fn fib(n: u32) -> u32
    let fib = c.local_fn("fib", &[u32t], u32t);
    let mut f = Fb::new(&c, fib);
    let n = f.arg(0);
    let (t, n1, r1, r2) = (f.tmp(bt), f.tmp(u32t), f.tmp(u32t), f.tmp(u32t));
    let b0 = f.bb();
    f.set(b0, pl(t), Rvalue::BinOp(BinOp::Lt, cp(n), ci(u32t, 2)));
    let (small, big) = (f.bb(), f.bb());
    f.term(b0, TermKind::SwitchInt { discr: cp(t), targets: alloc::vec![(0, big)], otherwise: small }, sp);
    f.set(small, pl(RETURN_PLACE), Rvalue::Use(cp(n)));
    f.ret(small);
    let b1 = f.checked(&mut c, big, pl(n1), BinOp::Sub, cp(n), ci(u32t, 1), u32t, sp);
    let b2 = f.call(b1, Callee::Fn(fib), alloc::vec![cp(n1)], pl(r1));
    let b3 = f.checked(&mut c, b2, pl(n1), BinOp::Sub, cp(n), ci(u32t, 2), u32t, sp);
    let b4 = f.call(b3, Callee::Fn(fib), alloc::vec![cp(n1)], pl(r2));
    let b5 = f.checked(&mut c, b4, pl(RETURN_PLACE), BinOp::Add, cp(r1), cp(r2), u32t, sp);
    f.ret(b5);
    f.finish(&mut c);

    // fn triple(x: i32) -> (i32, i32, i32): returned through a pointer
    let t3 = c.tuple(&[i32t, i32t, i32t]);
    let triple = c.local_fn("triple", &[i32t], t3);
    let mut f = Fb::new(&c, triple);
    let x = f.arg(0);
    let (y, z) = (f.tmp(i32t), f.tmp(i32t));
    let b0 = f.bb();
    f.set(b0, pl(y), Rvalue::BinOp(BinOp::Mul, cp(x), ci(i32t, 2)));
    f.set(b0, pl(z), Rvalue::BinOp(BinOp::Mul, cp(x), ci(i32t, 3)));
    f.set(b0, pl(RETURN_PLACE), Rvalue::Aggregate(AggKind::Tuple, alloc::vec![cp(x), cp(y), cp(z)]));
    f.ret(b0);
    f.finish(&mut c);

    // fn pair(x: u32) -> (u32, bool): r0:r1
    let pt = c.tuple(&[u32t, bt]);
    let pair = c.local_fn("pair", &[u32t], pt);
    let mut f = Fb::new(&c, pair);
    let x = f.arg(0);
    let (y, g) = (f.tmp(u32t), f.tmp(bt));
    let b0 = f.bb();
    f.set(b0, pl(y), Rvalue::BinOp(BinOp::Add, cp(x), ci(u32t, 1)));
    f.set(b0, pl(g), Rvalue::BinOp(BinOp::Gt, cp(x), ci(u32t, 5)));
    f.set(b0, pl(RETURN_PLACE), Rvalue::Aggregate(AggKind::Tuple, alloc::vec![cp(y), cp(g)]));
    f.ret(b0);
    f.finish(&mut c);

    // fn double(x: i32) -> i32, called through a fn pointer
    let double = c.local_fn("double", &[i32t], i32t);
    let mut f = Fb::new(&c, double);
    let b0 = f.bb();
    f.set(b0, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Mul, cp(f.arg(0)), ci(i32t, 2)));
    f.ret(b0);
    f.finish(&mut c);

    // fn sum5(t: (i32, i32, i32, i32, i32)) -> i32: split r0-r3 + stack
    let t5 = c.tuple(&[i32t, i32t, i32t, i32t, i32t]);
    let sum5 = c.local_fn("sum5", &[t5], i32t);
    let mut f = Fb::new(&c, sum5);
    let b0 = f.bb();
    let tp = f.arg(0);
    f.set(b0, pl(RETURN_PLACE), Rvalue::Use(Operand::Copy(field(tp, 0))));
    for k in 1..5 {
        f.set(b0, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Add, cp(RETURN_PLACE), Operand::Copy(field(tp, k))));
    }
    f.ret(b0);
    f.finish(&mut c);

    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let mut b = f.bb();
    let r = f.tmp(i32t);
    let three = c.str_const("three");
    b = f.call(
        b,
        Callee::Fn(many),
        alloc::vec![ci(i32t, 1), ci(i64t, (-2i64) as u64), three, ci(i32t, 4), ci(u8t, 5), ci(i32t, 6)],
        pl(r),
    );
    b = f.print_with(&mut c, b, fi32, cp(r));
    let ru = f.tmp(u32t);
    b = f.call(b, Callee::Fn(fib), alloc::vec![ci(u32t, 20)], pl(ru));
    b = f.print_with(&mut c, b, fu32, cp(ru));
    let tr = f.tmp(t3);
    b = f.call(b, Callee::Fn(triple), alloc::vec![ci(i32t, 7)], pl(tr));
    for k in 0..3 {
        b = f.print_with(&mut c, b, fi32, Operand::Copy(field(tr, k)));
    }
    let pr = f.tmp(pt);
    b = f.call(b, Callee::Fn(pair), alloc::vec![ci(u32t, 9)], pl(pr));
    b = f.print_with(&mut c, b, fu32, Operand::Copy(field(pr, 0)));
    b = f.print_with(&mut c, b, fbool, Operand::Copy(field(pr, 1)));
    let fnp = c.tcx.intern(TyKind::FnPtr(alloc::vec![i32t], i32t));
    let fdef = c.tcx.intern(TyKind::FnDef(double, Vec::new()));
    let p = f.tmp(fnp);
    f.set(b, pl(p), Rvalue::Cast(CastKind::FnToPtr, Operand::Const(Const { ty: fdef, kind: ConstKind::Zst }), fnp));
    b = f.call(b, Callee::Ptr(cp(p)), alloc::vec![ci(i32t, 21)], pl(r));
    b = f.print_with(&mut c, b, fi32, cp(r));
    let tv = f.tmp(t5);
    f.set(b, pl(tv), Rvalue::Aggregate(AggKind::Tuple, (1..=5).map(|v| ci(i32t, v)).collect()));
    b = f.call(b, Callee::Fn(sum5), alloc::vec![cp(tv)], pl(r));
    b = f.print_with(&mut c, b, fi32, cp(r));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("calls", c, "1\n-2\nthree\n4\n5\n6\n16\n6765\n7\n14\n21\n10\ntrue\n42\n15\n", 0, None)
}

const MORE_SRC: &str = "fn main() {\n    // ...\n    panic!(\"boom\");\n}\n";

/// Alignment, big frames, copies, narrow switches, f32, str slices, i64
/// multiply overflow, and a diverging call at the end.
fn more() -> Prog {
    let mut c = Crate::new(MORE_SRC);
    let (unit, u8t, i8t, u16t, u32t, us, bt) = (
        c.unit(),
        c.int(IntTy::U8),
        c.int(IntTy::I8),
        c.int(IntTy::U16),
        c.int(IntTy::U32),
        c.int(IntTy::Usize),
        c.bool(),
    );
    let (i64t, u64t) = (c.int(IntTy::I64), c.int(IntTy::U64));
    let f32t = c.tcx.intern(TyKind::Float(FloatTy::F32));
    let f64t = c.f64();
    let (fu32, fi64, fu64, fbool, ff64, fstr) =
        (c.fmt_u32, c.fmt_i64, c.fmt_u64, c.fmt_bool, c.fmt_f64, c.fmt_str);
    let sp = Sp::default();

    // struct S { a: u8, b: u16, c: u8 }: size 6, align 2
    let st = c.adt("S", AdtKind::Struct, &[(0, &[u8t, u16t, u8t])]);
    let sa = match c.tcx.kind(st) {
        TyKind::Adt(a, _) => *a,
        _ => unreachable!(),
    };
    // fn bump(s: S) -> S: each field + 1, printing them first
    let bump = c.local_fn("bump", &[st], st);
    let mut f = Fb::new(&c, bump);
    let mut b = f.bb();
    let s0 = f.arg(0);
    let (w, x, y, z) = (f.tmp(u32t), f.tmp(u8t), f.tmp(u16t), f.tmp(u8t));
    for k in 0..3 {
        f.set(b, pl(w), Rvalue::Cast(CastKind::IntToInt, Operand::Copy(field(s0, k)), u32t));
        b = f.print_with(&mut c, b, fu32, cp(w));
    }
    f.set(b, pl(x), Rvalue::BinOp(BinOp::Add, Operand::Copy(field(s0, 0)), ci(u8t, 1)));
    f.set(b, pl(y), Rvalue::BinOp(BinOp::Add, Operand::Copy(field(s0, 1)), ci(u16t, 1)));
    f.set(b, pl(z), Rvalue::BinOp(BinOp::Add, Operand::Copy(field(s0, 2)), ci(u8t, 1)));
    f.set(b, pl(RETURN_PLACE), Rvalue::Aggregate(AggKind::Adt(sa, 0, Vec::new()), alloc::vec![cp(x), cp(y), cp(z)]));
    f.ret(b);
    f.finish(&mut c);

    // fn rot(t: (u8, u8, u8)) -> (u8, u8, u8): size 3, align 1
    let t3 = c.tuple(&[u8t, u8t, u8t]);
    let rot = c.local_fn("rot", &[t3], t3);
    let mut f = Fb::new(&c, rot);
    let b0 = f.bb();
    let t = f.arg(0);
    f.set(
        b0,
        pl(RETURN_PLACE),
        Rvalue::Aggregate(AggKind::Tuple, alloc::vec![Operand::Copy(field(t, 1)), Operand::Copy(field(t, 2)), Operand::Copy(field(t, 0))]),
    );
    f.ret(b0);
    f.finish(&mut c);

    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let mut b = f.bb();
    let (s, s2) = (f.tmp(st), f.tmp(st));
    f.set(b, pl(s), Rvalue::Aggregate(AggKind::Adt(sa, 0, Vec::new()), alloc::vec![ci(u8t, 200), ci(u16t, 60000), ci(u8t, 7)]));
    b = f.call(b, Callee::Fn(bump), alloc::vec![cp(s)], pl(s2));
    let w = f.tmp(u32t);
    for k in 0..3 {
        f.set(b, pl(w), Rvalue::Cast(CastKind::IntToInt, Operand::Copy(field(s2, k)), u32t));
        b = f.print_with(&mut c, b, fu32, cp(w));
    }
    let (tt, tr) = (f.tmp(t3), f.tmp(t3));
    f.set(b, pl(tt), Rvalue::Aggregate(AggKind::Tuple, alloc::vec![ci(u8t, 1), ci(u8t, 2), ci(u8t, 3)]));
    b = f.call(b, Callee::Fn(rot), alloc::vec![cp(tt)], pl(tr));
    for k in 0..3 {
        f.set(b, pl(w), Rvalue::Cast(CastKind::IntToInt, Operand::Copy(field(tr, k)), u32t));
        b = f.print_with(&mut c, b, fu32, cp(w));
    }
    // [u32; 40] = [7; 40], copied (memcpy), summed
    let a40 = c.tcx.intern(TyKind::Array(u32t, 40));
    let (arr, arr2) = (f.tmp(a40), f.tmp(a40));
    f.set(b, pl(arr), Rvalue::Repeat(ci(u32t, 7), 40));
    f.set(b, pl(arr2), Rvalue::Use(cp(arr)));
    let (i, sum, lt) = (f.tmp(us), f.tmp(u32t), f.tmp(bt));
    f.set(b, pl(i), Rvalue::Use(ci(us, 0)));
    f.set(b, pl(sum), Rvalue::Use(ci(u32t, 0)));
    let head = f.bb();
    f.goto(b, head);
    f.set(head, pl(lt), Rvalue::BinOp(BinOp::Lt, cp(i), ci(us, 40)));
    let (body, end) = (f.bb(), f.bb());
    f.term(head, TermKind::SwitchInt { discr: cp(lt), targets: alloc::vec![(0, end)], otherwise: body }, sp);
    let el = Operand::Copy(Place { local: arr2, proj: alloc::vec![Proj::Index(i)] });
    let b1 = f.checked(&mut c, body, pl(sum), BinOp::Add, cp(sum), el, u32t, sp);
    let b2 = f.checked(&mut c, b1, pl(i), BinOp::Add, cp(i), ci(us, 1), us, sp);
    f.goto(b2, head);
    b = f.print_with(&mut c, end, fu32, cp(sum));
    // a 5000-byte frame: slots beyond the 4 KiB offset range
    let a5k = c.tcx.intern(TyKind::Array(u8t, 5000));
    let (big, after) = (f.tmp(a5k), f.tmp(u32t));
    f.set(b, pl(big), Rvalue::Repeat(ci(u8t, 3), 5000));
    f.set(b, pl(i), Rvalue::Use(ci(us, 4999)));
    f.set(b, pl(after), Rvalue::Cast(CastKind::IntToInt, Operand::Copy(Place { local: big, proj: alloc::vec![Proj::Index(i)] }), u32t));
    f.set(b, pl(after), Rvalue::BinOp(BinOp::Add, cp(after), ci(u32t, 1000)));
    b = f.print_with(&mut c, b, fu32, cp(after));
    // a switch on negative i8 values
    let n8 = f.tmp(i8t);
    f.set(b, pl(n8), Rvalue::Use(ci(i8t, 0xff)));
    let (neg, other, join) = (f.bb(), f.bb(), f.bb());
    f.term(b, TermKind::SwitchInt { discr: cp(n8), targets: alloc::vec![(0x80, other), (0xff, neg)], otherwise: other }, sp);
    let n1 = f.print(&mut c, neg, "neg\n");
    f.goto(n1, join);
    let o1 = f.print(&mut c, other, "other\n");
    f.goto(o1, join);
    b = join;
    // f32
    let (g, gd, gb) = (f.tmp(f32t), f.tmp(f64t), f.tmp(bt));
    let cf32 = |v: f32| Operand::Const(Const { ty: f32t, kind: ConstKind::Float(v.to_bits() as u64) });
    f.set(b, pl(g), Rvalue::BinOp(BinOp::Mul, cf32(1.5), cf32(2.0)));
    f.set(b, pl(gd), Rvalue::Cast(CastKind::FloatToFloat, cp(g), f64t));
    b = f.print_with(&mut c, b, ff64, cp(gd));
    f.set(b, pl(gb), Rvalue::BinOp(BinOp::Lt, cf32(1.0), cp(g)));
    b = f.print_with(&mut c, b, fbool, cp(gb));
    f.set(b, pl(w), Rvalue::Cast(CastKind::FloatToInt, cf32(-5.0), u32t));
    b = f.print_with(&mut c, b, fu32, cp(w));
    // u64 compare
    f.set(b, pl(gb), Rvalue::BinOp(BinOp::Gt, ci(u64t, 1 << 40), ci(u64t, 1 << 39)));
    b = f.print_with(&mut c, b, fbool, cp(gb));
    // a str slice: "hello world"[6..11]
    let sref = c.str_ref();
    let (hs, ws) = (f.tmp(sref), f.tmp(sref));
    let hw = c.str_const("hello world");
    f.set(b, pl(hs), Rvalue::Use(hw));
    f.set(b, pl(ws), Rvalue::Subslice(BorrowKind::Shared, Place { local: hs, proj: alloc::vec![Proj::Deref] }, ci(us, 6), ci(us, 11)));
    b = f.print_with(&mut c, b, fstr, cp(ws));
    // i64/u64 multiply with overflow, unfused: the flag is read back
    let mi = |v: i64| ci(i64t, v as u64);
    let cases: [(Operand, Operand, TyId); 8] = [
        (mi(i64::MAX), mi(2), i64t),
        (mi(i64::MIN), mi(-1), i64t),
        (mi(-4294967296), mi(2147483648), i64t),
        (mi(4294967296), mi(2147483648), i64t),
        (mi(-3), mi(5), i64t),
        (mi(0), mi(i64::MIN), i64t),
        (ci(u64t, u64::MAX), ci(u64t, 1), u64t),
        (ci(u64t, 1 << 32), ci(u64t, 1 << 32), u64t),
    ];
    let bool_t = c.bool();
    for (x, y, ty) in cases {
        let tt = c.tuple(&[ty, bool_t]);
        let r = f.tmp(tt);
        f.set(b, pl(r), Rvalue::CheckedBinOp(BinOp::Mul, x, y));
        b = f.print_with(&mut c, b, fbool, Operand::Copy(field(r, 1)));
        let fmt = if ty == i64t { fi64 } else { fu64 };
        let (ov, ok, j) = (f.bb(), f.bb(), f.bb());
        f.term(b, TermKind::SwitchInt { discr: Operand::Copy(field(r, 1)), targets: alloc::vec![(0, ok)], otherwise: ov }, sp);
        f.goto(ov, j);
        let k = f.print_with(&mut c, ok, fmt, Operand::Copy(field(r, 0)));
        f.goto(k, j);
        b = j;
    }
    // panic!("boom"): a diverging call with no target
    let p = c.ptr_u8();
    let sref = c.str_ref();
    let never = c.tcx.intern(TyKind::Never);
    let panic_str = c.ext_fn("rs_panic_str", &[sref, p], never, true);
    let (line, col) = c.tcx.files[0].line_col(&c.src, c.span("panic!").lo);
    let loc = c.tcx.add_data(DataDef::Loc { file: crate::diag::FileId(0), line, col });
    let boom = c.str_const("boom");
    let la = c.data_addr(loc);
    let nv = f.tmp(never);
    f.term(b, TermKind::Call { func: Callee::Fn(panic_str), args: alloc::vec![boom, la], dest: pl(nv), target: None }, sp);
    f.finish(&mut c);
    c.entry(main);
    let out = "200\n60000\n7\n201\n60001\n8\n2\n3\n1\n280\n1003\nneg\n3\ntrue\n0\ntrue\nworld\n\
               true\ntrue\nfalse\n-9223372036854775808\ntrue\nfalse\n-15\nfalse\n0\nfalse\n18446744073709551615\ntrue\n";
    prog("more", c, out, 101, Some("t.rs:3:5"))
}

/// Twelve values live at once, across calls: more than the eight
/// registers, so some stay in their slots.
fn spill() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, i32t) = (c.unit(), c.int(IntTy::I32));
    let fi32 = c.fmt_i32;
    let sp = Sp::default();
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let mut b = f.bb();
    let vs: Vec<Local> = (0..12).map(|_| f.tmp(i32t)).collect();
    for (k, &v) in vs.iter().enumerate() {
        f.set(b, pl(v), Rvalue::Use(ci(i32t, (k * k) as u64)));
    }
    // a call while all are live
    b = f.print(&mut c, b, "go\n");
    let sum = f.tmp(i32t);
    f.set(b, pl(sum), Rvalue::Use(ci(i32t, 0)));
    for &v in &vs {
        b = f.checked(&mut c, b, pl(sum), BinOp::Add, cp(sum), cp(v), i32t, sp);
        b = f.print_with(&mut c, b, fi32, cp(v));
    }
    b = f.print_with(&mut c, b, fi32, cp(sum));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    let mut out = String::from("go\n");
    for k in 0..12 {
        out.push_str(&alloc::format!("{}\n", k * k));
    }
    out.push_str("506\n");
    prog("spill", c, &out, 0, None)
}

/// `Proj::ConstIndex` (slice patterns): arrays and slices, from the
/// start and from the end, element sizes 4, 8 and 12, read and written.
fn constidx() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, i32t, i64t, us) = (c.unit(), c.int(IntTy::I32), c.int(IntTy::I64), c.int(IntTy::Usize));
    let (fi32, fi64) = (c.fmt_i32, c.fmt_i64);
    let arr = c.tcx.intern(TyKind::Array(i32t, 5));
    let rarr = c.tcx.intern(TyKind::Ref(Mutbl::Not, arr));
    let sl = c.tcx.intern(TyKind::Slice(i32t));
    let rsl = c.tcx.intern(TyKind::Ref(Mutbl::Not, sl));
    let t3 = c.tuple(&[i32t, i32t, i32t]);
    let arr3 = c.tcx.intern(TyKind::Array(t3, 3));
    let rarr3 = c.tcx.intern(TyKind::Ref(Mutbl::Not, arr3));
    let sl3 = c.tcx.intern(TyKind::Slice(t3));
    let rsl3 = c.tcx.intern(TyKind::Ref(Mutbl::Not, sl3));
    let arr64 = c.tcx.intern(TyKind::Array(i64t, 3));
    let rarr64 = c.tcx.intern(TyKind::Ref(Mutbl::Not, arr64));
    let sl64 = c.tcx.intern(TyKind::Slice(i64t));
    let rsl64 = c.tcx.intern(TyKind::Ref(Mutbl::Not, sl64));
    let cix = |offset: u32, min_length: u32, from_end: bool| Proj::ConstIndex { offset, min_length, from_end };
    let at = |l: Local, pr: Vec<Proj>| Place { local: l, proj: pr };

    // fn last(s: &[i32]) -> i32 { let [.., x] = *s; x }
    let last = c.local_fn("last", &[rsl], i32t);
    let mut f = Fb::new(&c, last);
    let b = f.bb();
    f.set(b, pl(RETURN_PLACE), Rvalue::Use(Operand::Copy(at(f.arg(0), alloc::vec![Proj::Deref, cix(1, 1, true)]))));
    f.ret(b);
    f.finish(&mut c);
    // fn mid3(s: &[(i32, i32, i32)]) -> i32 { let [.., x, _] = *s; x.1 }
    let mid3 = c.local_fn("mid3", &[rsl3], i32t);
    let mut f = Fb::new(&c, mid3);
    let b = f.bb();
    f.set(b, pl(RETURN_PLACE), Rvalue::Use(Operand::Copy(at(f.arg(0), alloc::vec![Proj::Deref, cix(2, 2, true), Proj::Field(1)]))));
    f.ret(b);
    f.finish(&mut c);
    // fn ends64(s: &[i64]) -> i64 { let [a, .., z] = *s; a + z }  (wrapping)
    let ends64 = c.local_fn("ends64", &[rsl64], i64t);
    let mut f = Fb::new(&c, ends64);
    let b = f.bb();
    let (x, y) = (f.tmp(i64t), f.tmp(i64t));
    f.set(b, pl(x), Rvalue::Use(Operand::Copy(at(f.arg(0), alloc::vec![Proj::Deref, cix(0, 2, false)]))));
    f.set(b, pl(y), Rvalue::Use(Operand::Copy(at(f.arg(0), alloc::vec![Proj::Deref, cix(1, 2, true)]))));
    f.set(b, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Add, cp(x), cp(y)));
    f.ret(b);
    f.finish(&mut c);

    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let mut b = f.bb();
    let a = f.tmp(arr);
    let vals = alloc::vec![ci(i32t, 10), ci(i32t, 20), ci(i32t, 30), ci(i32t, 40), ci(i32t, 50)];
    f.set(b, pl(a), Rvalue::Aggregate(AggKind::Array(i32t), vals));
    for (o, fe) in [(1, false), (1, true), (5, true), (0, false)] {
        b = f.print_with(&mut c, b, fi32, Operand::Copy(at(a, alloc::vec![cix(o, 5, fe)])));
    }
    // a[len - 2] = 7, read back as a[3]
    f.set(b, at(a, alloc::vec![cix(2, 5, true)]), Rvalue::Use(ci(i32t, 7)));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(at(a, alloc::vec![cix(3, 5, false)])));
    // through a slice
    let (ra, s) = (f.tmp(rarr), f.tmp(rsl));
    f.set(b, pl(ra), Rvalue::Ref(BorrowKind::Shared, pl(a)));
    f.set(b, pl(s), Rvalue::Cast(CastKind::Unsize, cp(ra), rsl));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(at(s, alloc::vec![Proj::Deref, cix(4, 5, true)])));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(at(s, alloc::vec![Proj::Deref, cix(2, 5, false)])));
    let r = f.tmp(i32t);
    b = f.call(b, Callee::Fn(last), alloc::vec![cp(s)], pl(r));
    b = f.print_with(&mut c, b, fi32, cp(r));
    // 12-byte elements
    let t = f.tmp(arr3);
    let mut elems = Vec::new();
    for k in 0..3u64 {
        let e = f.tmp(t3);
        f.set(b, pl(e), Rvalue::Aggregate(AggKind::Tuple, alloc::vec![ci(i32t, 3 * k + 1), ci(i32t, 3 * k + 2), ci(i32t, 3 * k + 3)]));
        elems.push(mv(e));
    }
    f.set(b, pl(t), Rvalue::Aggregate(AggKind::Array(t3), elems));
    let (rt, s3) = (f.tmp(rarr3), f.tmp(rsl3));
    f.set(b, pl(rt), Rvalue::Ref(BorrowKind::Shared, pl(t)));
    f.set(b, pl(s3), Rvalue::Cast(CastKind::Unsize, cp(rt), rsl3));
    b = f.call(b, Callee::Fn(mid3), alloc::vec![cp(s3)], pl(r));
    b = f.print_with(&mut c, b, fi32, cp(r));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(at(t, alloc::vec![cix(1, 3, true), Proj::Field(2)])));
    // 8-byte elements
    let w = f.tmp(arr64);
    f.set(b, pl(w), Rvalue::Aggregate(AggKind::Array(i64t), alloc::vec![ci(i64t, (-5i64) as u64), ci(i64t, 1 << 40), ci(i64t, 1 << 33)]));
    let (rw, s64) = (f.tmp(rarr64), f.tmp(rsl64));
    f.set(b, pl(rw), Rvalue::Ref(BorrowKind::Shared, pl(w)));
    f.set(b, pl(s64), Rvalue::Cast(CastKind::Unsize, cp(rw), rsl64));
    let r64 = f.tmp(i64t);
    b = f.call(b, Callee::Fn(ends64), alloc::vec![cp(s64)], pl(r64));
    b = f.print_with(&mut c, b, fi64, cp(r64));
    b = f.print_with(&mut c, b, fi64, Operand::Copy(at(s64, alloc::vec![Proj::Deref, cix(2, 3, true)])));
    // Subslice: of an array, [T; to - from]
    let sub = |from: u32, to: u32, from_end: bool| Proj::Subslice { from, to, from_end };
    let fu32 = c.fmt_u32;
    let arr3i = c.tcx.intern(TyKind::Array(i32t, 3));
    let rarr3i = c.tcx.intern(TyKind::Ref(Mutbl::Not, arr3i));
    let ra3 = f.tmp(rarr3i);
    f.set(b, pl(ra3), Rvalue::Ref(BorrowKind::Shared, at(a, alloc::vec![sub(1, 4, false)])));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(at(ra3, alloc::vec![Proj::Deref, cix(0, 3, false)])));
    let s2 = f.tmp(rsl);
    f.set(b, pl(s2), Rvalue::Cast(CastKind::Unsize, cp(ra3), rsl));
    b = f.call(b, Callee::Fn(last), alloc::vec![cp(s2)], pl(r));
    b = f.print_with(&mut c, b, fi32, cp(r));
    // of a slice, [from..len - to]: borrowed, and its Len
    let (ts, n) = (f.tmp(rsl), f.tmp(us));
    f.set(b, pl(ts), Rvalue::Ref(BorrowKind::Shared, at(s, alloc::vec![Proj::Deref, sub(1, 1, true)])));
    f.set(b, pl(n), Rvalue::Len(at(ts, alloc::vec![Proj::Deref])));
    b = f.print_with(&mut c, b, fu32, cp(n));
    b = f.call(b, Callee::Fn(last), alloc::vec![cp(ts)], pl(r));
    b = f.print_with(&mut c, b, fi32, cp(r));
    f.set(b, pl(n), Rvalue::Len(at(s, alloc::vec![Proj::Deref, sub(1, 1, true)])));
    b = f.print_with(&mut c, b, fu32, cp(n));
    // a subslice of a subslice
    let u = f.tmp(rsl);
    f.set(b, pl(u), Rvalue::Ref(BorrowKind::Shared, at(ts, alloc::vec![Proj::Deref, sub(1, 0, true)])));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(at(u, alloc::vec![Proj::Deref, cix(0, 2, false)])));
    f.set(b, pl(n), Rvalue::Len(at(ts, alloc::vec![Proj::Deref, sub(1, 0, true)])));
    b = f.print_with(&mut c, b, fu32, cp(n));
    // 12-byte elements
    let u3 = f.tmp(rsl3);
    f.set(b, pl(u3), Rvalue::Ref(BorrowKind::Shared, at(s3, alloc::vec![Proj::Deref, sub(1, 0, true)])));
    b = f.call(b, Callee::Fn(mid3), alloc::vec![cp(u3)], pl(r));
    b = f.print_with(&mut c, b, fi32, cp(r));
    // a fake borrow (a match guard's): no code, and x stays a value
    let ri32 = c.tcx.intern(TyKind::Ref(Mutbl::Not, i32t));
    let (x, fk) = (f.tmp(i32t), f.tmp(ri32));
    f.set(b, pl(x), Rvalue::Use(ci(i32t, 41)));
    f.set(b, pl(fk), Rvalue::Ref(BorrowKind::Fake, pl(x)));
    f.stmt(b, StmtKind::FakeRead(pl(fk)));
    f.set(b, pl(x), Rvalue::BinOp(BinOp::Add, cp(x), ci(i32t, 1)));
    b = f.print_with(&mut c, b, fi32, cp(x));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog(
        "constidx",
        c,
        "20\n50\n10\n10\n7\n20\n30\n50\n5\n9\n8589934587\n1099511627776\n20\n7\n3\n7\n3\n30\n2\n5\n42\n",
        0,
        None,
    )
}

/// Drop terminators: glue (`fn(&mut T)`, from `Tcx::drop_glue_of`)
/// called with the place's address: a local, a field of one, an
/// argument, an aggregate whose glue calls its field's, a zero-sized
/// local, an unsized place (a fat pointer); a type without glue drops
/// to nothing.
fn drops() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, i32t) = (c.unit(), c.int(IntTy::I32));
    let fi32 = c.fmt_i32;
    let sp = Sp::default();
    let st = c.adt("S", AdtKind::Struct, &[(0, &[i32t])]);
    let pair = c.tuple(&[i32t, st]);
    let rs = c.tcx.intern(TyKind::Ref(Mutbl::Mut, st));
    let rpair = c.tcx.intern(TyKind::Ref(Mutbl::Mut, pair));
    // rs.drop.0(p: &mut S): print p.0
    let gs = c.local_fn("rs.drop.0", &[rs], unit);
    let mut f = Fb::new(&c, gs);
    let b = f.bb();
    let v = Place { local: f.arg(0), proj: alloc::vec![Proj::Deref, Proj::Field(0)] };
    let b = f.print_with(&mut c, b, fi32, Operand::Copy(v));
    f.ret(b);
    f.finish(&mut c);
    // rs.drop.1(p: &mut (i32, S)): the glue of p.1
    let gp = c.local_fn("rs.drop.1", &[rpair], unit);
    let mut f = Fb::new(&c, gp);
    let b = f.bb();
    let r = f.tmp(rs);
    let q = Place { local: f.arg(0), proj: alloc::vec![Proj::Deref, Proj::Field(1)] };
    f.set(b, pl(r), Rvalue::Ref(BorrowKind::Mut, q));
    let u = f.tmp(unit);
    let b = f.call(b, Callee::Fn(gs), alloc::vec![Operand::Move(pl(r))], pl(u));
    f.ret(b);
    f.finish(&mut c);
    // rs.drop.2(p: &mut Z), Z zero-sized: print "z"
    let zt = c.adt("Z", AdtKind::Struct, &[(0, &[])]);
    let rz = c.tcx.intern(TyKind::Ref(Mutbl::Mut, zt));
    let gz = c.local_fn("rs.drop.2", &[rz], unit);
    let mut f = Fb::new(&c, gz);
    let b = f.bb();
    let b = f.print(&mut c, b, "z\n");
    f.ret(b);
    f.finish(&mut c);
    // rs.drop.3(p: &mut [S]), unsized: a fat pointer; print its length
    let u32t = c.int(IntTy::U32);
    let fu32 = c.fmt_u32;
    let slt = c.tcx.intern(TyKind::Slice(st));
    let rsl = c.tcx.intern(TyKind::Ref(Mutbl::Mut, slt));
    let gsl = c.local_fn("rs.drop.3", &[rsl], unit);
    let mut f = Fb::new(&c, gsl);
    let b = f.bb();
    let n = f.tmp(u32t);
    f.set(b, pl(n), Rvalue::Len(Place { local: f.arg(0), proj: alloc::vec![Proj::Deref] }));
    let b = f.print_with(&mut c, b, fu32, cp(n));
    f.ret(b);
    f.finish(&mut c);
    let mut glue = alloc::vec![(st, gs), (pair, gp), (zt, gz), (slt, gsl)];
    glue.sort_by_key(|g| g.0);
    c.tcx.drop_glue = glue;
    // consume(s: S): drops its argument
    let consume = c.local_fn("consume", &[st], unit);
    let mut f = Fb::new(&c, consume);
    let b = f.bb();
    let b2 = f.bb();
    f.term(b, TermKind::Drop { place: pl(f.arg(0)), target: b2 }, sp);
    f.ret(b2);
    f.finish(&mut c);
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let mut b = f.bb();
    let drop = |f: &mut Fb, b: Bb, place: Place| {
        let next = f.bb();
        f.term(b, TermKind::Drop { place, target: next }, sp);
        next
    };
    // a local
    let x = f.tmp(st);
    f.set(b, field(x, 0), Rvalue::Use(ci(i32t, 7)));
    b = drop(&mut f, b, pl(x));
    // a field of one
    let y = f.tmp(pair);
    f.set(b, field(y, 0), Rvalue::Use(ci(i32t, 1)));
    f.set(b, Place { local: y, proj: alloc::vec![Proj::Field(1), Proj::Field(0)] }, Rvalue::Use(ci(i32t, 9)));
    b = drop(&mut f, b, field(y, 1));
    // the aggregate: its glue calls the field's
    let w = f.tmp(pair);
    f.set(b, field(w, 0), Rvalue::Use(ci(i32t, 2)));
    f.set(b, Place { local: w, proj: alloc::vec![Proj::Field(1), Proj::Field(0)] }, Rvalue::Use(ci(i32t, 11)));
    b = drop(&mut f, b, pl(w));
    // a zero-sized local
    let zz = f.tmp(zt);
    b = drop(&mut f, b, pl(zz));
    // an unsized place, *&mut [S]: the glue gets the fat pointer
    let art = c.tcx.intern(TyKind::Array(st, 3));
    let rart = c.tcx.intern(TyKind::Ref(Mutbl::Mut, art));
    let (arr, ra, sl) = (f.tmp(art), f.tmp(rart), f.tmp(rsl));
    f.set(b, pl(ra), Rvalue::Ref(BorrowKind::Mut, pl(arr)));
    f.set(b, pl(sl), Rvalue::Cast(CastKind::Unsize, cp(ra), rsl));
    b = drop(&mut f, b, Place { local: sl, proj: alloc::vec![Proj::Deref] });
    // no glue: nothing
    let z = f.tmp(i32t);
    f.set(b, pl(z), Rvalue::Use(ci(i32t, 5)));
    b = drop(&mut f, b, pl(z));
    b = f.print_with(&mut c, b, fi32, cp(z));
    // an argument, by value
    let a = f.tmp(st);
    f.set(b, field(a, 0), Rvalue::Use(ci(i32t, 13)));
    let u = f.tmp(unit);
    b = f.call(b, Callee::Fn(consume), alloc::vec![Operand::Move(pl(a))], pl(u));
    b = f.print(&mut c, b, "end\n");
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("drops", c, "7\n9\n11\nz\n3\n5\n13\nend\n", 0, None)
}

/// M5 step 4's IR: `size_of`/`align_of`, `ptr.add(n)` (element sizes 4,
/// 12, 8 and 0; constant, variable and wrapping counts) and fat pointers
/// built from [data, len], in a register and in memory.
fn step4() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, u8t, i32t, u32t, u64t, us, bt) =
        (c.unit(), c.int(IntTy::U8), c.int(IntTy::I32), c.int(IntTy::U32), c.int(IntTy::U64), c.int(IntTy::Usize), c.bool());
    let (fi32, fu32, fu64, fbool, fstr) = (c.fmt_i32, c.fmt_u32, c.fmt_u64, c.fmt_bool, c.fmt_str);
    let t3 = c.tuple(&[i32t, i32t, i32t]);
    let pair = c.tuple(&[u8t, u32t]);
    let raw = |c: &mut Crate, t: TyId| c.tcx.intern(TyKind::RawPtr(Mutbl::Not, t));
    let refd = |c: &mut Crate, t: TyId| c.tcx.intern(TyKind::Ref(Mutbl::Not, t));
    let (pi32, pt3, pu64, punit) = (raw(&mut c, i32t), raw(&mut c, t3), raw(&mut c, u64t), raw(&mut c, unit));
    let (ri32, rt3, ru64) = (refd(&mut c, i32t), refd(&mut c, t3), refd(&mut c, u64t));
    let sl = c.tcx.intern(TyKind::Slice(i32t));
    let rsl = refd(&mut c, sl);
    let rstr = c.str_ref();
    let held = c.tuple(&[rsl, u32t]);
    let a5 = c.tcx.intern(TyKind::Array(i32t, 5));
    let a3t = c.tcx.intern(TyKind::Array(t3, 3));
    let a3w = c.tcx.intern(TyKind::Array(u64t, 3));
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let mut b = f.bb();
    let deref = |l: Local| Place { local: l, proj: alloc::vec![Proj::Deref] };
    let at = |l: Local, i: Local| Place { local: l, proj: alloc::vec![Proj::Index(i)] };

    // size_of / align_of
    for (op, t) in [
        (NullOp::SizeOf, pair),
        (NullOp::AlignOf, pair),
        (NullOp::SizeOf, t3),
        (NullOp::SizeOf, u64t),
        (NullOp::AlignOf, u8t),
        (NullOp::SizeOf, unit),
        (NullOp::SizeOf, a3t),
    ] {
        let n = f.tmp(us);
        f.set(b, pl(n), Rvalue::NullaryOp(op, t));
        b = f.print_with(&mut c, b, fu32, cp(n));
    }

    let zero = f.tmp(us);
    let two = f.tmp(us);
    f.set(b, pl(zero), Rvalue::Use(ci(us, 0)));
    f.set(b, pl(two), Rvalue::Use(ci(us, 2)));

    // i32 elements: p.add(3), p.add(n), q.add(usize::MAX) (one back)
    let a = f.tmp(a5);
    f.set(b, pl(a), Rvalue::Aggregate(AggKind::Array(i32t), (1..=5).map(|v| ci(i32t, 10 * v)).collect()));
    let r = f.tmp(ri32);
    let p = f.tmp(pi32);
    f.set(b, pl(r), Rvalue::Ref(BorrowKind::Shared, at(a, zero)));
    f.set(b, pl(p), Rvalue::Cast(CastKind::PtrToPtr, cp(r), pi32));
    let q = f.tmp(pi32);
    f.set(b, pl(q), Rvalue::BinOp(BinOp::Offset, cp(p), ci(us, 3)));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(deref(q)));
    f.set(b, pl(q), Rvalue::BinOp(BinOp::Offset, cp(p), cp(two)));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(deref(q)));
    f.set(b, pl(q), Rvalue::BinOp(BinOp::Offset, cp(q), ci(us, u32::MAX as u64)));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(deref(q)));

    // 12-byte elements
    let t = f.tmp(a3t);
    let elems = (0..3).map(|k| {
        let e = f.tmp(t3);
        f.set(b, pl(e), Rvalue::Aggregate(AggKind::Tuple, (1..=3).map(|v| ci(i32t, 3 * k + v)).collect()));
        cp(e)
    });
    let elems: Vec<Operand> = elems.collect();
    f.set(b, pl(t), Rvalue::Aggregate(AggKind::Array(t3), elems));
    let rt = f.tmp(rt3);
    let pt = f.tmp(pt3);
    f.set(b, pl(rt), Rvalue::Ref(BorrowKind::Shared, at(t, zero)));
    f.set(b, pl(pt), Rvalue::Cast(CastKind::PtrToPtr, cp(rt), pt3));
    let qt = f.tmp(pt3);
    f.set(b, pl(qt), Rvalue::BinOp(BinOp::Offset, cp(pt), cp(two)));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(Place { local: qt, proj: alloc::vec![Proj::Deref, Proj::Field(1)] }));
    f.set(b, pl(qt), Rvalue::BinOp(BinOp::Offset, cp(pt), ci(us, 1)));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(Place { local: qt, proj: alloc::vec![Proj::Deref, Proj::Field(2)] }));

    // 8-byte elements
    let w = f.tmp(a3w);
    f.set(b, pl(w), Rvalue::Aggregate(AggKind::Array(u64t), alloc::vec![ci(u64t, 1 << 40), ci(u64t, 5), ci(u64t, 7 << 33)]));
    let rw = f.tmp(ru64);
    let pw = f.tmp(pu64);
    f.set(b, pl(rw), Rvalue::Ref(BorrowKind::Shared, at(w, zero)));
    f.set(b, pl(pw), Rvalue::Cast(CastKind::PtrToPtr, cp(rw), pu64));
    let qw = f.tmp(pu64);
    f.set(b, pl(qw), Rvalue::BinOp(BinOp::Offset, cp(pw), cp(two)));
    b = f.print_with(&mut c, b, fu64, Operand::Copy(deref(qw)));

    // zero-sized elements: the same pointer
    let pu = f.tmp(punit);
    let qu = f.tmp(punit);
    let same = f.tmp(bt);
    f.set(b, pl(pu), Rvalue::Cast(CastKind::PtrToPtr, cp(p), punit));
    f.set(b, pl(qu), Rvalue::BinOp(BinOp::Offset, cp(pu), cp(two)));
    f.set(b, pl(same), Rvalue::BinOp(BinOp::Eq, cp(pu), cp(qu)));
    b = f.print_with(&mut c, b, fbool, cp(same));

    // &[i32] from (p, 4): its length and element 3
    let s = f.tmp(rsl);
    let n = f.tmp(us);
    let three = f.tmp(us);
    f.set(b, pl(s), Rvalue::Aggregate(AggKind::FatPtr(rsl), alloc::vec![cp(p), ci(us, 4)]));
    f.set(b, pl(n), Rvalue::Len(deref(s)));
    b = f.print_with(&mut c, b, fu32, cp(n));
    f.set(b, pl(three), Rvalue::Use(ci(us, 3)));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(Place { local: s, proj: alloc::vec![Proj::Deref, Proj::Index(three)] }));
    // one held in memory (a tuple's field), from a variable length
    let h = f.tmp(held);
    f.set(b, field(h, 1), Rvalue::Use(ci(u32t, 99)));
    f.set(b, field(h, 0), Rvalue::Aggregate(AggKind::FatPtr(rsl), alloc::vec![cp(q), cp(two)]));
    f.set(b, pl(n), Rvalue::Len(Place { local: h, proj: alloc::vec![Proj::Field(0), Proj::Deref] }));
    b = f.print_with(&mut c, b, fu32, cp(n));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(Place { local: h, proj: alloc::vec![Proj::Field(0), Proj::Deref, Proj::Index(zero)] }));
    b = f.print_with(&mut c, b, fu32, Operand::Copy(field(h, 1)));
    // &str from a data address and a length
    let st = f.tmp(rstr);
    let hello = c.tcx.add_data(DataDef::Bytes(b"hello".to_vec()));
    let dp = c.data_addr(hello);
    f.set(b, pl(st), Rvalue::Aggregate(AggKind::FatPtr(rstr), alloc::vec![dp, ci(us, 3)]));
    b = f.print_with(&mut c, b, fstr, cp(st));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("step4", c, "8\n4\n12\n8\n1\n0\n36\n40\n30\n20\n8\n6\n60129542144\ntrue\n4\n40\n2\n20\n99\nhel\n", 0, None)
}

/// M5 step 5: statics (DataDef::Static), read through their addresses:
/// an Option<&u32> both ways, an enum variant with two fields, a nested
/// struct (a tuple, an array, an f64, a bool), a &str in a struct, a
/// chain of references, and a slice reference to an array that comes
/// later in the data table.
fn statics() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, u8t, u16t, i32t, u32t, us, bt, f64t) =
        (c.unit(), c.int(IntTy::U8), c.int(IntTy::U16), c.int(IntTy::I32), c.int(IntTy::U32), c.int(IntTy::Usize), c.bool(), c.f64());
    let (fi32, fu32, fbool, ff64, fstr) = (c.fmt_i32, c.fmt_u32, c.fmt_bool, c.fmt_f64, c.fmt_str);
    let refd = |c: &mut Crate, t: TyId| c.tcx.intern(TyKind::Ref(Mutbl::Not, t));
    let ru32 = refd(&mut c, u32t);
    let rru32 = refd(&mut c, ru32);
    let opt = c.adt("O", AdtKind::Enum, &[(0, &[]), (1, &[ru32])]);
    let en = c.adt("E", AdtKind::Enum, &[(0, &[u8t]), (1, &[u32t, u16t])]);
    let pair = c.tuple(&[u16t, i32t]);
    let a3 = c.tcx.intern(TyKind::Array(i32t, 3));
    let st = c.adt("P", AdtKind::Struct, &[(0, &[u8t, pair, a3, f64t, bt])]);
    let rstr = c.str_ref();
    let named = c.adt("N", AdtKind::Struct, &[(0, &[u32t, rstr])]);
    let a4 = c.tcx.intern(TyKind::Array(u16t, 4));
    let sl = c.tcx.intern(TyKind::Slice(u16t));
    let rsl = refd(&mut c, sl);
    let stat = |c: &mut Crate, ty: TyId, val: DataVal| c.tcx.add_data(DataDef::Static { ty, val });
    let b77 = stat(&mut c, u32t, DataVal::Int(77));
    let o1 = stat(&mut c, opt, DataVal::Variant(1, alloc::vec![DataVal::Ref(b77)]));
    let o0 = stat(&mut c, opt, DataVal::Variant(0, alloc::vec![]));
    let e1 = stat(&mut c, en, DataVal::Variant(1, alloc::vec![DataVal::Int(123456), DataVal::Int(7)]));
    let p = stat(
        &mut c,
        st,
        DataVal::Agg(alloc::vec![
            DataVal::Int(200),
            DataVal::Agg(alloc::vec![DataVal::Int(60000), DataVal::Int((-7i64) as u64)]),
            DataVal::Agg(alloc::vec![DataVal::Int(1), DataVal::Int(2), DataVal::Int(3)]),
            DataVal::Float(2.5f64.to_bits()),
            DataVal::Int(1),
        ]),
    );
    let hello = c.tcx.add_data(DataDef::Bytes(b"hello".to_vec()));
    let n = stat(&mut c, named, DataVal::Agg(alloc::vec![DataVal::Int(9), DataVal::Str(hello)]));
    let a5 = stat(&mut c, u32t, DataVal::Int(5));
    let ra = stat(&mut c, ru32, DataVal::Ref(a5));
    let rra = stat(&mut c, rru32, DataVal::Ref(ra));
    // the slice's array is the next item (a forward reference)
    let next = DataId(c.tcx.data.len() as u32 + 1);
    let s = stat(&mut c, rsl, DataVal::Agg(alloc::vec![DataVal::Ref(next), DataVal::Int(4)]));
    let arr = stat(&mut c, a4, DataVal::Agg([10u64, 20, 30, 40].iter().map(|&v| DataVal::Int(v)).collect()));
    assert_eq!(arr.0, s.0 + 1);
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let sp = Sp::default();
    let mut b = f.bb();
    let at = |c: &mut Crate, f: &mut Fb, b: Bb, d: DataId, ty: TyId| {
        let rt = c.tcx.intern(TyKind::Ref(Mutbl::Not, ty));
        let l = f.tmp(rt);
        f.set(b, pl(l), Rvalue::Use(Operand::Const(Const { ty: rt, kind: ConstKind::DataAddr(d) })));
        l
    };
    let place = |l: Local, proj: &[Proj]| {
        let mut v = alloc::vec![Proj::Deref];
        v.extend_from_slice(proj);
        Place { local: l, proj: v }
    };
    // to u32 and print
    let show = |c: &mut Crate, f: &mut Fb, b: Bb, q: Place| {
        let w = f.tmp(c.int(IntTy::U32));
        f.set(b, pl(w), Rvalue::Cast(CastKind::IntToInt, Operand::Copy(q), c.int(IntTy::U32)));
        f.print_with(c, b, c.fmt_u32, cp(w))
    };
    let isz = Isize(&mut c);
    for (d, want_payload) in [(o1, true), (o0, false)] {
        let l = at(&mut c, &mut f, b, d, opt);
        let dv = f.tmp(isz);
        f.set(b, pl(dv), Rvalue::Discriminant(place(l, &[])));
        let dw = f.tmp(i32t);
        f.set(b, pl(dw), Rvalue::Cast(CastKind::IntToInt, cp(dv), i32t));
        b = f.print_with(&mut c, b, fi32, cp(dw));
        if want_payload {
            b = f.print_with(&mut c, b, fu32, Operand::Copy(place(l, &[Proj::Downcast(1), Proj::Field(0), Proj::Deref])));
        }
    }
    let l = at(&mut c, &mut f, b, e1, en);
    let dv = f.tmp(isz);
    f.set(b, pl(dv), Rvalue::Discriminant(place(l, &[])));
    let dw = f.tmp(i32t);
    f.set(b, pl(dw), Rvalue::Cast(CastKind::IntToInt, cp(dv), i32t));
    b = f.print_with(&mut c, b, fi32, cp(dw));
    b = f.print_with(&mut c, b, fu32, Operand::Copy(place(l, &[Proj::Downcast(1), Proj::Field(0)])));
    b = show(&mut c, &mut f, b, place(l, &[Proj::Downcast(1), Proj::Field(1)]));
    let l = at(&mut c, &mut f, b, p, st);
    b = show(&mut c, &mut f, b, place(l, &[Proj::Field(0)]));
    b = show(&mut c, &mut f, b, place(l, &[Proj::Field(1), Proj::Field(0)]));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(place(l, &[Proj::Field(1), Proj::Field(1)])));
    let two = f.tmp(us);
    f.set(b, pl(two), Rvalue::Use(ci(us, 2)));
    b = f.print_with(&mut c, b, fi32, Operand::Copy(place(l, &[Proj::Field(2), Proj::Index(two)])));
    b = f.print_with(&mut c, b, ff64, Operand::Copy(place(l, &[Proj::Field(3)])));
    b = f.print_with(&mut c, b, fbool, Operand::Copy(place(l, &[Proj::Field(4)])));
    let l = at(&mut c, &mut f, b, n, named);
    b = f.print_with(&mut c, b, fu32, Operand::Copy(place(l, &[Proj::Field(0)])));
    b = f.print_with(&mut c, b, fstr, Operand::Copy(place(l, &[Proj::Field(1)])));
    let l = at(&mut c, &mut f, b, rra, rru32);
    b = f.print_with(&mut c, b, fu32, Operand::Copy(place(l, &[Proj::Deref, Proj::Deref])));
    let l = at(&mut c, &mut f, b, s, rsl);
    let len = f.tmp(us);
    f.set(b, pl(len), Rvalue::Len(place(l, &[Proj::Deref])));
    b = f.print_with(&mut c, b, fu32, cp(len));
    let three = f.tmp(us);
    f.set(b, pl(three), Rvalue::Use(ci(us, 3)));
    b = show(&mut c, &mut f, b, place(l, &[Proj::Deref, Proj::Index(three)]));
    let _ = (u8t, sp);
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("statics", c, "1\n77\n0\n1\n123456\n7\n200\n60000\n-7\n3\n2.5\ntrue\n9\nhello\n5\n4\n40\n", 0, None)
}

pub(crate) fn programs() -> Vec<Prog> {
    alloc::vec![hello(), ints(), overflow(), bounds(), loops(), calls(), more(), spill(), constidx(), drops(), step4(), statics(), closures(), ffi()]
}

/// 3.8, `extern "C"`: C functions as sema declares them (FnKind::Extern,
/// the unmangled name), called with the runtime calls' AAPCS lowering and
/// linked against libc: abs (i32), llabs (i64 in r0:r1 both ways), strlen
/// (a `*const u8`, usize back), fabs (soft-float f64 in r0:r1), atoi.
fn ffi() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let unit = c.unit();
    let (i32t, i64t, usz, f64t, u32t) = (c.int(IntTy::I32), c.int(IntTy::I64), c.int(IntTy::Usize), c.f64(), c.int(IntTy::U32));
    let pu8 = c.ptr_u8();
    let (fi32, fi64, fu32) = (c.fmt_i32, c.fmt_i64, c.fmt_u32);
    let abs = c.ext_fn("abs", &[i32t], i32t, false);
    let llabs = c.ext_fn("llabs", &[i64t], i64t, false);
    let strlen = c.ext_fn("strlen", &[pu8], usz, false);
    let fabs = c.ext_fn("fabs", &[f64t], f64t, false);
    let atoi = c.ext_fn("atoi", &[pu8], i32t, false);
    let digits = c.tcx.add_data(DataDef::Bytes(b"-1234\0".to_vec()));
    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let (r1, r2, r3, r4, r5, w, k) = (f.tmp(i32t), f.tmp(i64t), f.tmp(usz), f.tmp(f64t), f.tmp(i32t), f.tmp(u32t), f.tmp(i64t));
    let mut b = f.bb();
    b = f.call(b, Callee::Fn(abs), alloc::vec![ci(i32t, (-5i32) as u32 as u64)], pl(r1));
    b = f.print_with(&mut c, b, fi32, cp(r1));
    b = f.call(b, Callee::Fn(llabs), alloc::vec![ci(i64t, (-(1i64 << 40) - 3) as u64)], pl(r2));
    b = f.print_with(&mut c, b, fi64, cp(r2));
    let p = c.data_addr(digits);
    b = f.call(b, Callee::Fn(strlen), alloc::vec![p.clone()], pl(r3));
    f.set(b, pl(w), Rvalue::Cast(CastKind::IntToInt, cp(r3), u32t));
    b = f.print_with(&mut c, b, fu32, cp(w));
    let x = Operand::Const(Const { ty: f64t, kind: ConstKind::Float((-11.75f64).to_bits()) });
    b = f.call(b, Callee::Fn(fabs), alloc::vec![x], pl(r4));
    f.set(b, pl(k), Rvalue::Cast(CastKind::FloatToInt, cp(r4), i64t));
    b = f.print_with(&mut c, b, fi64, cp(k));
    b = f.call(b, Callee::Fn(atoi), alloc::vec![p], pl(r5));
    b = f.print_with(&mut c, b, fi32, cp(r5));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("ffi", c, "5\n1099511627779\n5\n11\n-1234\n", 0, None)
}

/// Closures (M6, contract 3.1.7) as sema will build them: environments
/// as aggregates (`AggKind::Closure`), bodies as ordinary fns taking
/// `&Env`, `&mut Env` or `Env` first. A capture-free one (a ZST), by-value
/// and by-reference upvars, an FnMut called twice through `&mut`, an
/// FnOnce whose environment has padding (u8, u64, u8) passed by value, a
/// by-value upvar with drop glue (dropped by the body, and uncalled
/// through the closure type's own glue), and a closure of a generic
/// parent at `T = i32`.
fn closures() -> Prog {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, u8t, i32t, u64t) = (c.unit(), c.int(IntTy::U8), c.int(IntTy::I32), c.int(IntTy::U64));
    let (fi32, fu64) = (c.fmt_i32, c.fmt_u64);
    let ri32 = c.tcx.intern(TyKind::Ref(Mutbl::Not, i32t));
    let mi32 = c.tcx.intern(TyKind::Ref(Mutbl::Mut, i32t));
    let st = c.adt("S", AdtKind::Struct, &[(0, &[i32t])]);
    let rs = c.tcx.intern(TyKind::Ref(Mutbl::Mut, st));
    let p0 = c.tcx.intern(TyKind::Param(0));
    let main = c.local_fn("main", &[], unit);
    let env = |l: Local, proj: &[Proj]| {
        let mut v = alloc::vec![Proj::Deref];
        v.extend_from_slice(proj);
        Place { local: l, proj: v }
    };
    // 0: |x| x + 1, no captures
    let k0 = c.closure(main, ClosureKind::Fn, &[]);
    let (b0, e0) = c.closure_body(k0, &[], &[i32t], i32t);
    let mut f = Fb::new(&c, b0);
    let b = f.bb();
    f.set(b, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Add, cp(f.arg(1)), ci(i32t, 1)));
    f.ret(b);
    f.finish(&mut c);
    // 1: |x| a + *rb + x, a by value, b by reference
    let k1 = c.closure(main, ClosureKind::Fn, &[(i32t, CaptureKind::ByValue), (ri32, CaptureKind::Shared)]);
    let (b1, e1) = c.closure_body(k1, &[], &[i32t], i32t);
    let mut f = Fb::new(&c, b1);
    let b = f.bb();
    let t = f.tmp(i32t);
    f.set(b, pl(t), Rvalue::BinOp(BinOp::Add, Operand::Copy(env(f.arg(0), &[Proj::Field(0)])), Operand::Copy(env(f.arg(0), &[Proj::Field(1), Proj::Deref]))));
    f.set(b, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Add, cp(t), cp(f.arg(1))));
    f.ret(b);
    f.finish(&mut c);
    // 2: |x| n += x, n by &mut (FnMut)
    let k2 = c.closure(main, ClosureKind::FnMut, &[(mi32, CaptureKind::Mut)]);
    let (b2, e2) = c.closure_body(k2, &[], &[i32t], unit);
    let mut f = Fb::new(&c, b2);
    let b = f.bb();
    let n = env(f.arg(0), &[Proj::Field(0), Proj::Deref]);
    f.set(b, n.clone(), Rvalue::BinOp(BinOp::Add, Operand::Copy(n), cp(f.arg(1))));
    f.ret(b);
    f.finish(&mut c);
    // 3: move || b as u64 + w + d as u64 (FnOnce), the env (u8, u64, u8)
    let k3 = c.closure(main, ClosureKind::FnOnce, &[(u8t, CaptureKind::ByValue), (u64t, CaptureKind::ByValue), (u8t, CaptureKind::ByValue)]);
    let (b3, e3) = c.closure_body(k3, &[], &[], u64t);
    let mut f = Fb::new(&c, b3);
    let b = f.bb();
    let (x, y, z) = (f.tmp(u64t), f.tmp(u64t), f.tmp(u64t));
    f.set(b, pl(x), Rvalue::Cast(CastKind::IntToInt, Operand::Copy(field(f.arg(0), 0)), u64t));
    f.set(b, pl(y), Rvalue::Cast(CastKind::IntToInt, Operand::Copy(field(f.arg(0), 2)), u64t));
    f.set(b, pl(z), Rvalue::BinOp(BinOp::Add, cp(x), Operand::Copy(field(f.arg(0), 1))));
    f.set(b, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Add, cp(z), cp(y)));
    f.ret(b);
    f.finish(&mut c);
    // 4: move || drop(s) (FnOnce), s: S with drop glue
    let k4 = c.closure(main, ClosureKind::FnOnce, &[(st, CaptureKind::ByValue)]);
    let (b4, e4) = c.closure_body(k4, &[], &[], unit);
    let mut f = Fb::new(&c, b4);
    let b = f.bb();
    let b_end = f.bb();
    f.term(b, TermKind::Drop { place: pl(f.arg(0)), target: b_end }, Sp::default());
    f.ret(b_end);
    f.finish(&mut c);
    // 5: || v, in a parent generic over T (v: T by value), at T = i32
    let k5 = c.closure(main, ClosureKind::Fn, &[(p0, CaptureKind::ByValue)]);
    let (b5, e5) = c.closure_body(k5, &[i32t], &[], i32t);
    let mut f = Fb::new(&c, b5);
    let b = f.bb();
    f.set(b, pl(RETURN_PLACE), Rvalue::Use(Operand::Copy(env(f.arg(0), &[Proj::Field(0)]))));
    f.ret(b);
    f.finish(&mut c);
    // drop glue: S's prints its field; closure 4's is the tuple's (S's)
    let gs = c.local_fn("rs.drop.0", &[rs], unit);
    let mut f = Fb::new(&c, gs);
    let b = f.bb();
    let b = f.print(&mut c, b, "drop ");
    let b = f.print_with(&mut c, b, fi32, Operand::Copy(env(f.arg(0), &[Proj::Field(0)])));
    f.ret(b);
    f.finish(&mut c);
    let re4 = c.tcx.intern(TyKind::Ref(Mutbl::Mut, e4));
    let g4 = c.local_fn("rs.drop.1", &[re4], unit);
    let mut f = Fb::new(&c, g4);
    let b = f.bb();
    let r = f.tmp(rs);
    f.set(b, pl(r), Rvalue::Ref(BorrowKind::Mut, env(f.arg(0), &[Proj::Field(0)])));
    let u = f.tmp(unit);
    let b = f.call(b, Callee::Fn(gs), alloc::vec![Operand::Move(pl(r))], pl(u));
    f.ret(b);
    f.finish(&mut c);
    let mut glue = alloc::vec![(st, gs), (e4, g4)];
    glue.sort_by_key(|g| g.0);
    c.tcx.drop_glue = glue;

    let mut f = Fb::new(&c, main);
    let mut b = f.bb();
    let sp = Sp::default();
    let agg = |k: ClosureId, args: &[TyId], ops| Rvalue::Aggregate(AggKind::Closure(k, args.to_vec()), ops);
    let call = |f: &mut Fb, b: Bb, func: FnId, args, ret: TyId| {
        let r = f.tmp(ret);
        let b = f.call(b, Callee::Fn(func), args, pl(r));
        (b, r)
    };
    let refs = |c: &mut Crate, m: Mutbl, t: TyId| c.tcx.intern(TyKind::Ref(m, t));
    // 0
    let (z, rz) = (f.tmp(e0), f.tmp(refs(&mut c, Mutbl::Not, e0)));
    f.set(b, pl(z), agg(k0, &[], alloc::vec![]));
    f.set(b, pl(rz), Rvalue::Ref(BorrowKind::Shared, pl(z)));
    let (nb, r) = call(&mut f, b, b0, alloc::vec![mv(rz), ci(i32t, 41)], i32t);
    b = f.print_with(&mut c, nb, fi32, cp(r));
    // 1
    let (bb_, rbb) = (f.tmp(i32t), f.tmp(ri32));
    f.set(b, pl(bb_), Rvalue::Use(ci(i32t, 20)));
    f.set(b, pl(rbb), Rvalue::Ref(BorrowKind::Shared, pl(bb_)));
    let (c1, rc1) = (f.tmp(e1), f.tmp(refs(&mut c, Mutbl::Not, e1)));
    f.set(b, pl(c1), agg(k1, &[], alloc::vec![ci(i32t, 10), mv(rbb)]));
    f.set(b, pl(rc1), Rvalue::Ref(BorrowKind::Shared, pl(c1)));
    let (nb, r) = call(&mut f, b, b1, alloc::vec![mv(rc1), ci(i32t, 3)], i32t);
    b = f.print_with(&mut c, nb, fi32, cp(r));
    // 2, called twice
    let (n, rn) = (f.tmp(i32t), f.tmp(mi32));
    f.set(b, pl(n), Rvalue::Use(ci(i32t, 5)));
    f.set(b, pl(rn), Rvalue::Ref(BorrowKind::Mut, pl(n)));
    let c2 = f.tmp(e2);
    f.set(b, pl(c2), agg(k2, &[], alloc::vec![mv(rn)]));
    let me2 = refs(&mut c, Mutbl::Mut, e2);
    for k in [4, 6] {
        let r2 = f.tmp(me2);
        f.set(b, pl(r2), Rvalue::Ref(BorrowKind::Mut, pl(c2)));
        b = call(&mut f, b, b2, alloc::vec![mv(r2), ci(i32t, k)], unit).0;
    }
    b = f.print_with(&mut c, b, fi32, cp(n));
    // 3, by value
    let c3 = f.tmp(e3);
    f.set(b, pl(c3), agg(k3, &[], alloc::vec![ci(u8t, 7), ci(u64t, 1 << 40), ci(u8t, 9)]));
    let (nb, r) = call(&mut f, b, b3, alloc::vec![mv(c3)], u64t);
    b = f.print_with(&mut c, nb, fu64, cp(r));
    // 4: called (its body drops S), then one dropped uncalled
    for (k, call_it) in [(1, true), (2, false)] {
        let (s, c4) = (f.tmp(st), f.tmp(e4));
        f.set(b, field(s, 0), Rvalue::Use(ci(i32t, k)));
        f.set(b, pl(c4), agg(k4, &[], alloc::vec![mv(s)]));
        if call_it {
            b = call(&mut f, b, b4, alloc::vec![mv(c4)], unit).0;
        } else {
            let next = f.bb();
            f.term(b, TermKind::Drop { place: pl(c4), target: next }, sp);
            b = next;
        }
    }
    // 5
    let (c5, rc5) = (f.tmp(e5), f.tmp(refs(&mut c, Mutbl::Not, e5)));
    f.set(b, pl(c5), agg(k5, &[i32t], alloc::vec![ci(i32t, 77)]));
    f.set(b, pl(rc5), Rvalue::Ref(BorrowKind::Shared, pl(c5)));
    let (nb, r) = call(&mut f, b, b5, alloc::vec![mv(rc5)], i32t);
    b = f.print_with(&mut c, nb, fi32, cp(r));
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);
    prog("closures", c, "42\n33\n15\n1099511627792\ndrop 1\ndrop 2\n77\n", 0, None)
}

/// Whether this build has lowering v0 (the `v0` feature; never the board's).
const V0: bool = cfg!(all(feature = "v0", not(feature = "board")));
/// The lowerings to test, as `CgOpts::regalloc`: the LIR, and v0 when built.
const LOWERINGS: &[bool] = if V0 { &[true, false] } else { &[true] };

#[test]
fn lower_programs() {
    let out = std::env::var_os("RSC_LOWER_OUT").map(std::path::PathBuf::from);
    if let Some(d) = &out {
        std::fs::create_dir_all(d).unwrap();
    }
    // each program through the LIR (NAME) and through v0 (NAME-ra0)
    for (ra, suffix) in [(true, ""), (false, "-ra0")] {
        if !ra && !V0 {
            continue;
        }
        for mut p in programs() {
            let src = p.c.src.clone();
            let opts = CgOpts { regalloc: ra, lib: false };
            let (obj, st) =
                compile(&mut p.c.tcx, &p.c.bodies, &[&src], &opts).unwrap_or_else(|e| panic!("{}{}: {}", p.name, suffix, e));
            assert!(st.text > 0);
            if ra {
                eprintln!("{}: {} of {} functions through the LIR", p.name, st.lir_functions, st.functions);
            }
            if let Some(d) = &out {
                let n = format!("{}{}", p.name, suffix);
                std::fs::write(d.join(format!("{}.o", n)), &obj).unwrap();
                std::fs::write(d.join(format!("{}.stdout", n)), &p.stdout).unwrap();
                std::fs::write(d.join(format!("{}.status", n)), format!("{}\n", p.status)).unwrap();
                std::fs::write(d.join(format!("{}.loc", n)), p.loc.unwrap_or("")).unwrap();
            }
        }
    }
}

/// `Assign(_, Ref(Fake, _))` emits nothing and takes no address: a body
/// with one compiles to the same code as without, in both lowerings.
/// A static whose value doesn't fit its type is an error, not bytes.
#[test]
fn static_bad_shape() {
    for val in [
        DataVal::Int(1),
        DataVal::Agg(alloc::vec![DataVal::Int(1)]),
        DataVal::Agg(alloc::vec![DataVal::Int(1), DataVal::Int(2), DataVal::Int(3)]),
        DataVal::Variant(0, alloc::vec![]),
    ] {
        let mut c = Crate::new("fn main() {}\n");
        let (unit, u32t) = (c.unit(), c.int(IntTy::U32));
        let a2 = c.tcx.intern(TyKind::Array(u32t, 2));
        let st = c.tuple(&[u32t, a2]);
        let d = c.tcx.add_data(DataDef::Static { ty: st, val });
        let main = c.local_fn("main", &[], unit);
        let mut f = Fb::new(&c, main);
        let b = f.bb();
        // referenced: only used data is emitted (and checked)
        let rt = c.tcx.intern(TyKind::Ref(Mutbl::Not, st));
        let l = f.tmp(rt);
        f.set(b, pl(l), Rvalue::Use(Operand::Const(Const { ty: rt, kind: ConstKind::DataAddr(d) })));
        f.ret(b);
        f.finish(&mut c);
        c.entry(main);
        let src = c.src.clone();
        let r = compile(&mut c.tcx, &c.bodies, &[&src], &CgOpts { regalloc: true, lib: false });
        assert!(r.is_err(), "a mis-shaped static compiled");
    }
}

/// The step-4 program goes through the LIR whole (no fallback to v0).
#[test]
fn step4_through_lir() {
    let mut p = step4();
    let src = p.c.src.clone();
    let (_, st) = compile(&mut p.c.tcx, &p.c.bodies, &[&src], &CgOpts { regalloc: true, lib: false }).unwrap();
    assert_eq!(st.lir_functions, st.functions);
}

#[test]
fn fake_borrow_no_code() {
    let text = |fake: bool, ra: bool| {
        let mut c = Crate::new("fn main() {}\n");
        let i32t = c.int(IntTy::I32);
        let ri32 = c.tcx.intern(TyKind::Ref(Mutbl::Not, i32t));
        let g = c.local_fn("g", &[i32t], i32t);
        let mut f = Fb::new(&c, g);
        let b = f.bb();
        let x = f.tmp(i32t);
        f.set(b, pl(x), Rvalue::BinOp(BinOp::Mul, cp(f.arg(0)), ci(i32t, 3)));
        if fake {
            let t = f.tmp(ri32);
            f.set(b, pl(t), Rvalue::Ref(BorrowKind::Fake, pl(x)));
            f.stmt(b, StmtKind::FakeRead(pl(t)));
        }
        f.set(b, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Add, cp(x), ci(i32t, 1)));
        f.ret(b);
        f.finish(&mut c);
        let src = c.src.clone();
        compile(&mut c.tcx, &c.bodies, &[&src], &CgOpts { regalloc: ra, lib: false }).unwrap().1.text
    };
    assert_eq!(text(true, true), text(false, true));
    if V0 {
        assert_eq!(text(true, false), text(false, false));
    }
}

/// A generic fn (generics > 0) has no symbol and needs no body; a call
/// to it, or its address, that reaches codegen is an error, in both
/// lowerings.
#[test]
fn generic_fn_no_code() {
    for &ra in LOWERINGS {
        for (call, addr) in [(false, false), (true, false), (false, true)] {
            let mut c = Crate::new("fn main() {}\n");
            let i32t = c.int(IntTy::I32);
            let g = c.local_fn("g", &[i32t], i32t);
            c.tcx.fns[g.0 as usize].generics = 1;
            let h = c.local_fn("h", &[i32t], i32t);
            let mut f = Fb::new(&c, h);
            let b = f.bb();
            let b = if call {
                f.call(b, Callee::Fn(g), vec![cp(f.arg(0))], pl(RETURN_PLACE))
            } else {
                f.set(b, pl(RETURN_PLACE), Rvalue::Use(cp(f.arg(0))));
                b
            };
            if addr {
                let fp = c.tcx.intern(TyKind::FnPtr(vec![i32t], i32t));
                let t = f.tmp(fp);
                f.set(b, pl(t), Rvalue::Use(Operand::Const(Const { ty: fp, kind: ConstKind::FnAddr(g) })));
            }
            f.ret(b);
            f.finish(&mut c);
            let src = c.src.clone();
            let r = compile(&mut c.tcx, &c.bodies, &[&src], &CgOpts { regalloc: ra, lib: false });
            match r {
                Ok(_) => assert!(!call && !addr, "regalloc {ra}: a generic fn's use compiled"),
                Err(e) => assert!((call || addr) && e.contains("a generic fn reached codegen"), "regalloc {ra}: {e}"),
            }
        }
    }
}

/// A `FnKind::Foreign` fn (Rust ABI, defined in another object) returning
/// `&str`: an undefined global symbol, and called as a Rust fn: the
/// argument in r0 and the fat pointer back in r0, r1, with no hidden
/// result pointer, where the same signature as `Extern` (AAPCS) passes
/// one (the argument in r1). Both lowerings.
#[test]
fn foreign_fn_rust_abi() {
    use super::testutil::Elf;
    let obj = |kind: FnKind, ra: bool| {
        let mut c = Crate::new("fn main() {}\n");
        let (unit, i32t, st) = (c.unit(), c.int(IntTy::I32), c.str_ref());
        let g = c.local_fn("rs.lib.g", &[i32t], st);
        c.tcx.fns[g.0 as usize].kind = kind;
        let main = c.local_fn("main", &[], unit);
        let mut f = Fb::new(&c, main);
        let b = f.bb();
        let s = f.tmp(st);
        let b = f.call(b, Callee::Fn(g), alloc::vec![ci(i32t, 5)], pl(s));
        let r = f.tmp(i32t);
        let out = c.data_addr(c.stdout);
        let b = f.call(b, Callee::Fn(c.rs_write), alloc::vec![out, cp(s)], pl(r));
        f.ret(b);
        f.finish(&mut c);
        c.entry(main);
        let src = c.src.clone();
        compile(&mut c.tcx, &c.bodies, &[&src], &CgOpts { regalloc: ra, lib: false }).unwrap().0
    };
    for &ra in LOWERINGS {
        let fo = obj(FnKind::Foreign, ra);
        if let Some(d) = std::env::var_os("RSC_FOREIGN_OUT") {
            std::fs::write(std::path::Path::new(&d).join(format!("foreign-{ra}.o")), &fo).unwrap();
        }
        let e = Elf::parse(&fo);
        let (shndx, info) = e.sym_info("rs.lib.g").expect("no symbol for the foreign fn");
        assert_eq!((shndx, info >> 4), (0, 1), "regalloc {ra}: not an undefined global");
        // movs r0, #5 before the call; the AAPCS one moves 5 into r1
        let has = |o: &[u8], ins: [u8; 2]| Elf::parse(o).section(".text").windows(2).any(|w| w == ins);
        assert!(has(&fo, [0x05, 0x20]) && !has(&fo, [0x05, 0x21]), "regalloc {ra}: the argument is not in r0");
        let ex = obj(FnKind::Extern, ra);
        assert!(has(&ex, [0x05, 0x21]), "regalloc {ra}: the Extern call has no hidden result pointer (the check is wrong)");
    }
}

/// A fn's symbol goes into the object only when a body refers to it or
/// defines it: unreferenced Local (with no body), Foreign and Extern fns
/// leave no symbol and no error; referenced Foreign and Extern ones are
/// undefined globals; a referenced Local fn with no body is still an
/// error. Both lowerings.
#[test]
fn symbols_only_when_used() {
    use super::testutil::Elf;
    for &ra in LOWERINGS {
        for call_local in [false, true] {
            let mut c = Crate::new("fn main() {}\n");
            let (unit, i32t) = (c.unit(), c.int(IntTy::I32));
            let unused_local = c.local_fn("rs.std.unused", &[i32t], i32t);
            let unused_foreign = c.local_fn("rs.lib.unused", &[i32t], i32t);
            c.tcx.fns[unused_foreign.0 as usize].kind = FnKind::Foreign;
            let _unused_extern = c.ext_fn("ext_unused", &[i32t], i32t, false);
            let used_foreign = c.local_fn("rs.lib.used", &[i32t], i32t);
            c.tcx.fns[used_foreign.0 as usize].kind = FnKind::Foreign;
            let used_extern = c.ext_fn("ext_used", &[i32t], i32t, false);
            let main = c.local_fn("main", &[], unit);
            let mut f = Fb::new(&c, main);
            let b = f.bb();
            let r = f.tmp(i32t);
            let b = f.call(b, Callee::Fn(used_foreign), alloc::vec![ci(i32t, 1)], pl(r));
            let b = f.call(b, Callee::Fn(used_extern), alloc::vec![cp(r)], pl(r));
            let b = if call_local { f.call(b, Callee::Fn(unused_local), alloc::vec![cp(r)], pl(r)) } else { b };
            f.ret(b);
            f.finish(&mut c);
            c.entry(main);
            let src = c.src.clone();
            let res = compile(&mut c.tcx, &c.bodies, &[&src], &CgOpts { regalloc: ra, lib: false });
            if call_local {
                let e = res.err().expect("a referenced fn without a body compiled");
                assert!(e.contains("no body for rs.std.unused"), "regalloc {ra}: {e}");
                continue;
            }
            let obj = res.unwrap_or_else(|e| panic!("regalloc {ra}: {e}")).0;
            let e = Elf::parse(&obj);
            for n in ["rs.std.unused", "rs.lib.unused", "ext_unused"] {
                assert!(e.sym_info(n).is_none(), "regalloc {ra}: a symbol for unreferenced {n}");
            }
            for n in ["rs.lib.used", "ext_used", crate::meta::STD_ID_SYMBOL] {
                assert_eq!(e.sym_info(n).map(|(sh, i)| (sh, i >> 4)), Some((0, 1)), "regalloc {ra}: {n} is not an undefined global");
            }
        }
    }
}

/// A library's object (`CgOpts::lib`, std.o): each fn it defines is a
/// global, and so is the build id symbol, which an object calling a
/// Foreign fn refers to (symbols_only_when_used) and one calling none
/// doesn't.
#[test]
fn lib_object_globals() {
    use super::testutil::Elf;
    let id = crate::meta::STD_ID_SYMBOL;
    assert!(id.len() == 23 && id.starts_with("rs_std_") && id.ends_with(&format!("{:016x}", crate::meta::BUILD_ID)), "{id}");
    for lib in [false, true] {
        let mut c = Crate::new("fn main() {}\n");
        let i32t = c.int(IntTy::I32);
        let g = c.local_fn("rs.std.g", &[i32t], i32t);
        let mut f = Fb::new(&c, g);
        let b = f.bb();
        f.set(b, pl(RETURN_PLACE), Rvalue::Use(cp(f.arg(0))));
        f.ret(b);
        f.finish(&mut c);
        let src = c.src.clone();
        let obj = compile(&mut c.tcx, &c.bodies, &[&src], &CgOpts { regalloc: true, lib }).unwrap().0;
        if !lib {
            let e = Elf::parse(&obj);
            let bind = |n: &str| e.sym_info(n).map(|(sh, i)| (sh != 0, i >> 4));
            assert_eq!(bind("rs.std.g"), Some((true, 0)));
            assert_eq!(bind(id), None);
            continue;
        }
        // a library is an archive, a member per function (Obj::split):
        // g's member and the build id's
        assert!(obj.starts_with(b"!<arch>\n/ "), "an archive with an index");
        let mut at = 8;
        let mut defs: Vec<Vec<Vec<u8>>> = Vec::new();
        while at + 60 <= obj.len() {
            let size: usize = core::str::from_utf8(&obj[at + 48..at + 58]).unwrap().trim().parse().unwrap();
            if &obj[at..at + 2] != b"/ " {
                defs.push(crate::codegen::elf::defined_globals(&obj[at + 60..at + 60 + size]));
            }
            at += 60 + size + size % 2;
        }
        assert_eq!(defs, [vec![b"rs.std.g".to_vec()], vec![id.as_bytes().to_vec()]]);
    }
}

/// The streaming API: bodies one at a time while the Tcx grows (a
/// callee's body before its caller exists; strings, the entry point and
/// its body added later), and the object linked and run like the rest.
#[test]
fn session_stream() {
    let out = std::env::var_os("RSC_LOWER_OUT").map(std::path::PathBuf::from);
    for (ra, name) in [(true, "stream"), (false, "stream-ra0")] {
        if !ra && !V0 {
            continue;
        }
        let mut c = Crate::new("fn main() {}\n");
        let (unit, i32t) = (c.unit(), c.int(IntTy::I32));
        let fi32 = c.fmt_i32;
        let src = c.src.clone();
        let mut s = Session::new(&CgOpts { regalloc: ra, lib: false });
        let g = c.local_fn("g", &[i32t], i32t);
        let mut f = Fb::new(&c, g);
        let b = f.bb();
        f.set(b, pl(RETURN_PLACE), Rvalue::BinOp(BinOp::Mul, cp(f.arg(0)), ci(i32t, 3)));
        f.ret(b);
        f.finish(&mut c);
        let gb = c.bodies.pop().unwrap();
        s.add_body(&mut c.tcx, &gb, &[&src]).unwrap();
        assert!(s.add_body(&mut c.tcx, &gb, &[&src]).is_err(), "a second body for g");
        let main = c.local_fn("main", &[], unit);
        let mut f = Fb::new(&c, main);
        let b = f.bb();
        let r = f.tmp(i32t);
        let b = f.call(b, Callee::Fn(g), alloc::vec![ci(i32t, 14)], pl(r));
        let b = f.print_with(&mut c, b, fi32, cp(r));
        let b = f.print(&mut c, b, "streamed\n");
        f.ret(b);
        f.finish(&mut c);
        c.entry(main);
        for b in core::mem::take(&mut c.bodies) {
            s.add_body(&mut c.tcx, &b, &[&src]).unwrap();
        }
        let (obj, st) = s.finish(&mut c.tcx).unwrap();
        assert_eq!(st.functions, 3);
        if let Some(d) = &out {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join(format!("{}.o", name)), &obj).unwrap();
            std::fs::write(d.join(format!("{}.stdout", name)), "42\nstreamed\n").unwrap();
            std::fs::write(d.join(format!("{}.status", name)), "0\n").unwrap();
            std::fs::write(d.join(format!("{}.loc", name)), "").unwrap();
        }
    }
    // a local function without a body: fine while nothing calls it, an
    // error once a body does
    for called in [false, true] {
        let mut c = Crate::new("fn main() {}\n");
        let unit = c.unit();
        let nobody = c.local_fn("nobody", &[], unit);
        let main = c.local_fn("main", &[], unit);
        let mut f = Fb::new(&c, main);
        let b = f.bb();
        let u = f.tmp(unit);
        let b = if called { f.call(b, Callee::Fn(nobody), Vec::new(), pl(u)) } else { b };
        f.ret(b);
        f.finish(&mut c);
        let src = c.src.clone();
        let mut s = Session::new(&CgOpts::default());
        let mb = c.bodies.pop().unwrap();
        s.add_body(&mut c.tcx, &mb, &[&src]).unwrap();
        let r = s.finish(&mut c.tcx);
        if called {
            let e = r.err().unwrap();
            assert!(e.contains("no body for nobody"), "{}", e);
        } else {
            r.unwrap();
        }
    }
}

/// A `Proj::Deref` of a Box place (`Lang::boxed`, M5 step 5b) is the
/// deref of its `ptr` field: reads, writes and field projections through
/// `Box<(i32, i32)>`, and through `&mut Box<..>`, give the same code as
/// through `*mut (i32, i32)`. Both lowerings.
#[test]
fn box_deref_is_its_pointer() {
    use super::testutil::Elf;
    let text = |boxed: bool, ra: bool| {
        let mut c = Crate::new("fn main() {}\n");
        let (unit, i32t) = (c.unit(), c.int(IntTy::I32));
        let pair = c.tuple(&[i32t, i32t]);
        let p0 = c.tcx.intern(TyKind::Param(0));
        let raw0 = c.tcx.intern(TyKind::RawPtr(Mutbl::Mut, p0));
        let n = c.sym("Box");
        let v = VariantDef { name: n, fields: alloc::vec![FieldDef { name: Some(c.sym("ptr")), ty: raw0 }], discr: 0 };
        c.tcx.adts.push(AdtDef { name: n, kind: AdtKind::Struct, variants: alloc::vec![v], is_copy: false, has_drop: false, drop_fn: None, span: Sp::default(), file: crate::diag::FileId(0), generics: 1, repr: 0 });
        let a = AdtId(c.tcx.adts.len() as u32 - 1);
        c.tcx.lang.boxed = Some(a);
        let pt = if boxed { c.tcx.intern(TyKind::Adt(a, alloc::vec![pair])) } else { c.tcx.intern(TyKind::RawPtr(Mutbl::Mut, pair)) };
        let rpt = c.tcx.intern(TyKind::Ref(Mutbl::Mut, pt));
        let at = |l: Local, proj: Vec<Proj>| Place { local: l, proj };
        // get(b) -> i32 { (*b).1 }
        let get = c.local_fn("get", &[pt], i32t);
        let mut f = Fb::new(&c, get);
        let b = f.bb();
        f.set(b, pl(RETURN_PLACE), Rvalue::Use(Operand::Copy(at(f.arg(0), alloc::vec![Proj::Deref, Proj::Field(1)]))));
        f.ret(b);
        f.finish(&mut c);
        // set(b, v) { (*b).0 = v }
        let set = c.local_fn("set", &[pt, i32t], unit);
        let mut f = Fb::new(&c, set);
        let b = f.bb();
        f.set(b, at(f.arg(0), alloc::vec![Proj::Deref, Proj::Field(0)]), Rvalue::Use(cp(f.arg(1))));
        f.ret(b);
        f.finish(&mut c);
        // get2(r: &mut B) -> i32 { (**r).0 }
        let get2 = c.local_fn("get2", &[rpt], i32t);
        let mut f = Fb::new(&c, get2);
        let b = f.bb();
        f.set(b, pl(RETURN_PLACE), Rvalue::Use(Operand::Copy(at(f.arg(0), alloc::vec![Proj::Deref, Proj::Deref, Proj::Field(0)]))));
        f.ret(b);
        f.finish(&mut c);
        let src = c.src.clone();
        let obj = compile(&mut c.tcx, &c.bodies, &[&src], &CgOpts { regalloc: ra, lib: false }).unwrap_or_else(|e| panic!("boxed {boxed}, regalloc {ra}: {e}")).0;
        Elf::parse(&obj).section(".text").to_vec()
    };
    for &ra in LOWERINGS {
        let (b, r) = (text(true, ra), text(false, ra));
        assert!(!b.is_empty());
        assert_eq!(b, r, "regalloc {ra}: a Box deref differs from a raw pointer's");
    }
}

/// A checked 64-bit multiply calls rsrt's `rs_mulo_u64` / `rs_mulo_i64`
/// for the overflow (the product is computed inline), in both lowerings;
/// the object defines no helper of its own.
#[test]
fn mulo_from_rsrt() {
    use super::testutil::Elf;
    for (regalloc, signed) in [(true, false), (true, true), (false, false), (false, true)] {
        if !regalloc && !V0 {
            continue;
        }
        let mut c = Crate::new("fn main() {}\n");
        let t = c.int(if signed { IntTy::I64 } else { IntTy::U64 });
        let g = c.local_fn("rs.g", &[t, t], t);
        let mut f = Fb::new(&c, g);
        let b = f.bb();
        let (x, y) = (cp(f.arg(0)), cp(f.arg(1)));
        let next = f.checked(&mut c, b, pl(RETURN_PLACE), BinOp::Mul, x, y, t, Sp::default());
        f.ret(next);
        f.finish(&mut c);
        let src = c.src.clone();
        let obj = compile(&mut c.tcx, &c.bodies, &[&src], &CgOpts { regalloc, lib: false }).unwrap().0;
        let e = Elf::parse(&obj);
        let (want, other) = if signed { ("rs_mulo_i64", "rs_mulo_u64") } else { ("rs_mulo_u64", "rs_mulo_i64") };
        assert_eq!(e.sym_info(want).map(|(sh, i)| (sh, i >> 4)), Some((0, 1)), "{want} undefined, global (regalloc {regalloc})");
        assert_eq!(e.sym_info(other), None);
        assert_eq!(e.sym_info("__rsc_mulo_u64"), None);
    }
}

/// dyn in codegen (contract 3.4), from hand-built IR until sema makes it:
/// `trait Shape { fn area(&self) -> i32; fn scale(&mut self, k: i32); }`
/// for `Sq(i32)` (with drop glue), `Rect(i32, i32)` (none) and `Unit` (a
/// ZST with glue). `DataDef::Vtable`s in .rodata, `&dyn Shape` as two
/// words, `Callee::Virtual` (`ldr` from the vtable, `blx`), fat pointers
/// in an array, and `Box<dyn Shape>` called through `&*b` and dropped
/// through the vtable's drop and size (rsrt's `rs_box_dyn_drop`). Both
/// lowerings; linked and run by lower-link-test.sh.
#[test]
fn dyn_program() {
    let mut c = Crate::new("fn main() {}\n");
    let (unit, u8t, i32t, us) = (c.unit(), c.int(IntTy::U8), c.int(IntTy::I32), c.int(IntTy::Usize));
    let fi32 = c.fmt_i32;
    let pu8 = c.ptr_u8();
    let _ = u8t;
    let dy = c.tcx.intern(TyKind::Dyn(0, alloc::vec![]));
    let fat = c.tcx.intern(TyKind::Ref(Mutbl::Not, dy));
    let rawdy = c.tcx.intern(TyKind::RawPtr(Mutbl::Mut, dy));
    // std's Box: { ptr: *mut T }
    let p0 = c.tcx.intern(TyKind::Param(0));
    let raw0 = c.tcx.intern(TyKind::RawPtr(Mutbl::Mut, p0));
    let bn = c.sym("Box");
    let bv = VariantDef { name: bn, fields: alloc::vec![FieldDef { name: Some(c.sym("ptr")), ty: raw0 }], discr: 0 };
    c.tcx.adts.push(AdtDef { name: bn, kind: AdtKind::Struct, variants: alloc::vec![bv], is_copy: false, has_drop: false, drop_fn: None, span: Sp::default(), file: crate::diag::FileId(0), generics: 1, repr: 0 });
    let boxa = AdtId(c.tcx.adts.len() as u32 - 1);
    c.tcx.lang.boxed = Some(boxa);
    let boxdy = c.tcx.intern(TyKind::Adt(boxa, alloc::vec![dy]));
    let sq = c.adt("Sq", AdtKind::Struct, &[(0, &[i32t])]);
    let rect = c.adt("Rect", AdtKind::Struct, &[(0, &[i32t, i32t])]);
    let zt = c.adt("Unit", AdtKind::Struct, &[(0, &[])]);
    let refs = |c: &mut Crate, m: Mutbl, t: TyId| c.tcx.intern(TyKind::Ref(m, t));
    let deref = |l: Local, proj: &[Proj]| {
        let mut v = alloc::vec![Proj::Deref];
        v.extend_from_slice(proj);
        Place { local: l, proj: v }
    };
    // the methods: area(&T) -> i32 and scale(&mut T, k)
    let mut vts = Vec::new();
    for (name, t, nf) in [("sq", sq, 1), ("rect", rect, 2), ("unit", zt, 0)] {
        let (rt, mt) = (refs(&mut c, Mutbl::Not, t), refs(&mut c, Mutbl::Mut, t));
        let area = c.local_fn(&alloc::format!("{name}.area"), &[rt], i32t);
        let mut f = Fb::new(&c, area);
        let b = f.bb();
        let rv = match nf {
            0 => Rvalue::Use(ci(i32t, 7)),
            1 => Rvalue::BinOp(BinOp::Mul, Operand::Copy(deref(f.arg(0), &[Proj::Field(0)])), Operand::Copy(deref(f.arg(0), &[Proj::Field(0)]))),
            _ => Rvalue::BinOp(BinOp::Mul, Operand::Copy(deref(f.arg(0), &[Proj::Field(0)])), Operand::Copy(deref(f.arg(0), &[Proj::Field(1)]))),
        };
        f.set(b, pl(RETURN_PLACE), rv);
        f.ret(b);
        f.finish(&mut c);
        let scale = c.local_fn(&alloc::format!("{name}.scale"), &[mt, i32t], unit);
        let mut f = Fb::new(&c, scale);
        let b = f.bb();
        if nf > 0 {
            let x = deref(f.arg(0), &[Proj::Field(0)]);
            f.set(b, x.clone(), Rvalue::BinOp(BinOp::Mul, Operand::Copy(x), cp(f.arg(1))));
        }
        f.ret(b);
        f.finish(&mut c);
        let _ = name;
        vts.push(c.tcx.add_data(DataDef::Vtable { ty: t, methods: alloc::vec![Some(area), Some(scale)] }));
    }
    // drop glue: Sq's prints "drop sq N", Unit's "drop unit"
    let msq = refs(&mut c, Mutbl::Mut, sq);
    let gsq = c.local_fn("rs.drop.0", &[msq], unit);
    let mut f = Fb::new(&c, gsq);
    let b = f.bb();
    let b = f.print(&mut c, b, "drop sq ");
    let b = f.print_with(&mut c, b, fi32, Operand::Copy(deref(f.arg(0), &[Proj::Field(0)])));
    f.ret(b);
    f.finish(&mut c);
    let mz = refs(&mut c, Mutbl::Mut, zt);
    let gz = c.local_fn("rs.drop.1", &[mz], unit);
    let mut f = Fb::new(&c, gz);
    let b = f.bb();
    let b = f.print(&mut c, b, "drop unit\n");
    f.ret(b);
    f.finish(&mut c);
    let mut glue = alloc::vec![(sq, gsq), (zt, gz)];
    glue.sort_by_key(|g| g.0);
    c.tcx.drop_glue = glue;
    // the virtual calls: slots 0 and 1 (the declaration is borrowck's)
    let v_area = Callee::Virtual(0, FnId(0));
    let v_scale = Callee::Virtual(1, FnId(0));
    let alloc_f = c.ext_fn("rs_alloc", &[us, us], pu8, false);

    let main = c.local_fn("main", &[], unit);
    let mut f = Fb::new(&c, main);
    let mut b = f.bb();
    let vt = |c: &mut Crate, k: usize| c.data_addr(vts[k]);
    let mk_as = |f: &mut Fb, c: &mut Crate, b: Bb, data: Operand, k: usize, t: TyId| {
        let x = f.tmp(t);
        let v = vt(c, k);
        f.set(b, pl(x), Rvalue::Aggregate(AggKind::FatPtr(t), alloc::vec![data, v]));
        x
    };
    let mk = |f: &mut Fb, c: &mut Crate, b: Bb, data: Operand, k: usize| mk_as(f, c, b, data, k, fat);
    let area = |f: &mut Fb, c: &mut Crate, b: Bb, x: Local| {
        let r = f.tmp(i32t);
        let b = f.call(b, v_area.clone(), alloc::vec![cp(x)], pl(r));
        f.print_with(c, b, fi32, cp(r))
    };
    // Sq(3): area, scale by 2, area, and the field itself
    let s = f.tmp(sq);
    f.set(b, field(s, 0), Rvalue::Use(ci(i32t, 3)));
    let rs = f.tmp(refs(&mut c, Mutbl::Mut, sq));
    f.set(b, pl(rs), Rvalue::Ref(BorrowKind::Mut, pl(s)));
    let xs = mk(&mut f, &mut c, b, mv(rs), 0);
    b = area(&mut f, &mut c, b, xs);
    let u = f.tmp(unit);
    b = f.call(b, v_scale.clone(), alloc::vec![cp(xs), ci(i32t, 2)], pl(u));
    b = area(&mut f, &mut c, b, xs);
    b = f.print_with(&mut c, b, fi32, Operand::Copy(field(s, 0)));
    // Rect(4, 5), and the ZST
    let r = f.tmp(rect);
    f.set(b, field(r, 0), Rvalue::Use(ci(i32t, 4)));
    f.set(b, field(r, 1), Rvalue::Use(ci(i32t, 5)));
    let rr = f.tmp(refs(&mut c, Mutbl::Not, rect));
    f.set(b, pl(rr), Rvalue::Ref(BorrowKind::Shared, pl(r)));
    let xr = mk(&mut f, &mut c, b, mv(rr), 1);
    b = area(&mut f, &mut c, b, xr);
    let z = f.tmp(zt);
    let rz = f.tmp(refs(&mut c, Mutbl::Not, zt));
    f.set(b, pl(rz), Rvalue::Ref(BorrowKind::Shared, pl(z)));
    let xz = mk(&mut f, &mut c, b, mv(rz), 2);
    b = area(&mut f, &mut c, b, xz);
    // [&dyn Shape; 3], summed by index
    let at = c.tcx.intern(TyKind::Array(fat, 3));
    let arr = f.tmp(at);
    f.set(b, pl(arr), Rvalue::Aggregate(AggKind::Array(fat), alloc::vec![cp(xs), cp(xr), cp(xz)]));
    let (sum, i, e, a) = (f.tmp(i32t), f.tmp(us), f.tmp(fat), f.tmp(i32t));
    f.set(b, pl(sum), Rvalue::Use(ci(i32t, 0)));
    for k in 0..3 {
        f.set(b, pl(i), Rvalue::Use(ci(us, k)));
        f.set(b, pl(e), Rvalue::Use(Operand::Copy(Place { local: arr, proj: alloc::vec![Proj::Index(i)] })));
        b = f.call(b, v_area.clone(), alloc::vec![cp(e)], pl(a));
        f.set(b, pl(sum), Rvalue::BinOp(BinOp::Add, cp(sum), cp(a)));
    }
    b = f.print_with(&mut c, b, fi32, cp(sum));
    // Box<dyn Shape> of Sq(5), Rect(2, 3), Unit: area, then the drop
    for (k, t, vals, size, align) in [(0, sq, &[5u64][..], 4, 4), (1, rect, &[2, 3][..], 8, 4), (2, zt, &[][..], 0, 1)] {
        let p = f.tmp(pu8);
        b = f.call(b, Callee::Fn(alloc_f), alloc::vec![ci(us, size), ci(us, align)], pl(p));
        let tp = c.tcx.intern(TyKind::RawPtr(Mutbl::Mut, t));
        let q = f.tmp(tp);
        f.set(b, pl(q), Rvalue::Cast(CastKind::PtrToPtr, cp(p), tp));
        for (j, &v) in vals.iter().enumerate() {
            f.set(b, deref(q, &[Proj::Field(j as u32)]), Rvalue::Use(ci(i32t, v)));
        }
        // bx = Box { ptr: FatPtr(*mut dyn)[p, vt] }; area(&*bx); drop(bx)
        let x = mk_as(&mut f, &mut c, b, cp(p), k, rawdy);
        let bx = f.tmp(boxdy);
        f.set(b, field(bx, 0), Rvalue::Use(mv(x)));
        let rb = f.tmp(fat);
        f.set(b, pl(rb), Rvalue::Ref(BorrowKind::Shared, Place { local: bx, proj: alloc::vec![Proj::Deref] }));
        b = area(&mut f, &mut c, b, rb);
        let nb = f.bb();
        f.term(b, TermKind::Drop { place: pl(bx), target: nb }, Sp::default());
        b = nb;
    }
    b = f.print(&mut c, b, "end\n");
    f.ret(b);
    f.finish(&mut c);
    c.entry(main);

    let src = c.src.clone();
    let bodies = core::mem::take(&mut c.bodies);
    // both lowerings: the LIR (dyn) and v0 (dyn-ra0)
    for &ra in LOWERINGS {
        dyn_check(&mut c, &bodies, &src, ra);
    }
}

fn dyn_check(c: &mut Crate, bodies: &[crate::ir::Body], src: &[u8], ra: bool) {
    use super::testutil::Elf;
    let mut s = Session::new(&CgOpts { regalloc: ra, lib: false });
    for b in bodies {
        s.add_body(&mut c.tcx, b, &[src]).unwrap();
    }
    let (obj, st) = s.finish(&mut c.tcx).unwrap();
    assert_eq!(st.lir_functions, if ra { st.functions } else { 0 }, "dyn: every body through the lowering asked for");
    let e = Elf::parse(&obj);
    // the vtables' words: Rect's size 8, align 4
    assert_eq!(e.sym_info("rs_box_dyn_drop").map(|(sh, i)| (sh, i >> 4)), Some((0, 1)));
    let ro = e.section(".rodata");
    let w = |v: [u32; 5]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    assert!(ro.windows(20).any(|x| x == w([0, 8, 4, 0, 0])), "Rect's vtable");
    // virtual calls are blx rN (0x4780 | n << 3)
    let text = e.section(".text");
    assert!(text.chunks(2).any(|h| h.len() == 2 && h[1] == 0x47 && h[0] & 0x87 == 0x80), "no blx");
    if let Some(d) = std::env::var_os("RSC_LOWER_OUT").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        let n = if ra { "dyn" } else { "dyn-ra0" };
        std::fs::write(d.join(alloc::format!("{n}.o")), &obj).unwrap();
        std::fs::write(d.join(alloc::format!("{n}.stdout")), "9\n36\n6\n20\n7\n63\n25\ndrop sq 5\n6\n7\ndrop unit\nend\n").unwrap();
        std::fs::write(d.join(alloc::format!("{n}.status")), "0\n").unwrap();
        std::fs::write(d.join(alloc::format!("{n}.loc")), "").unwrap();
    }
}
