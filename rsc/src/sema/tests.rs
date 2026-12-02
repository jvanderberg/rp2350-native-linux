//! Semantic analysis tests: the corpus analyzes to valid IR (the
//! validator runs on every body in debug builds), type errors carry
//! rustc's codes, and IR snapshots.

extern crate std;

use std::string::String;
use std::vec::Vec;

use super::*;
use crate::syntax::Edition;

fn opts() -> Options {
    Options { edition: Edition::E2021, overflow_checks: true, probe: None, all_std: false, lib: false }
}

/// A crate with its bodies (collected from the sink).
pub struct Analyzed {
    pub tcx: Tcx,
    pub sy: Interner,
    pub bodies: Vec<Body>,
}

pub fn run(src: &str) -> (Option<Analyzed>, Vec<Diag>) {
    let mut diags = Vec::new();
    let mut sink = Collect::default();
    let c = analyze("t.rs", src.as_bytes().to_vec(), opts(), &mut diags, &mut sink);
    (c.map(|c| Analyzed { tcx: c.tcx, sy: c.sy, bodies: sink.0 }), diags)
}

fn codes(src: &str) -> Vec<String> {
    let (_, d) = run(src);
    d.iter().map(|d| String::from(d.code.unwrap_or("-"))).collect()
}

/// `codes`, then borrowck's error codes for each body (not instances).
fn codes_bck(src: &str) -> Vec<String> {
    let (c, d) = run(src);
    let mut out: Vec<String> = d.iter().map(|d| String::from(d.code.unwrap_or("-"))).collect();
    if let Some(c) = c {
        for b in c.bodies.iter().filter(|b| c.tcx.func(b.func).instance_of.is_none()) {
            out.extend(crate::borrowck::check_body(&c.tcx, b).iter().filter(|d| d.level == crate::diag::Level::Error).map(|d| String::from(d.code.unwrap_or("-"))));
        }
    }
    out
}

fn show(d: &[Diag]) -> String {
    let mut s = String::new();
    for x in d {
        s.push_str(x.code.unwrap_or("-"));
        s.push_str(": ");
        s.push_str(&x.msg);
        s.push('\n');
    }
    s
}

fn ir(src: &str) -> String {
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    crate::ir::print::print_crate(&c.tcx, &c.sy, &c.bodies)
}

/// The corpus programs of `milestone`, as (name, source).
fn corpus(milestones: &[&str]) -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/run-pass");
    let mut out = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    for p in names {
        if p.extension().map(|e| e != "rs").unwrap_or(true) {
            continue;
        }
        let src = std::fs::read_to_string(&p).unwrap();
        let first = src.lines().next().unwrap_or("");
        if milestones.iter().any(|m| first.trim() == std::format!("//@ milestone: {}", m)) {
            out.push((p.file_name().unwrap().to_string_lossy().into_owned(), src));
        }
    }
    out
}

fn check_corpus(ms: &[&str]) -> (usize, Vec<String>) {
    let mut failed = Vec::new();
    let progs = corpus(ms);
    for (name, src) in progs.iter() {
        let r = std::panic::catch_unwind(|| run(src));
        match r {
            Ok((Some(_), d)) if d.is_empty() => {}
            Ok((_, d)) => failed.push(std::format!("{}:\n{}", name, show(&d))),
            Err(_) => failed.push(std::format!("{}: panicked", name)),
        }
    }
    (progs.len(), failed)
}

#[test]
fn corpus_m1() {
    let (n, failed) = check_corpus(&["M1"]);
    assert!(n >= 20, "only {} M1 programs", n);
    assert!(failed.is_empty(), "{} of {} failed:\n{}", failed.len(), n, failed.join("\n"));
}

#[test]
fn corpus_m2() {
    let (n, failed) = check_corpus(&["M2"]);
    assert!(failed.is_empty(), "{} of {} failed:\n{}", failed.len(), n, failed.join("\n"));
}

#[test]
fn corpus_m5() {
    let (n, failed) = check_corpus(&["M5"]);
    assert!(n >= 2, "only {} M5 programs", n);
    assert!(failed.is_empty(), "{} of {} failed:\n{}", failed.len(), n, failed.join("\n"));
}

#[test]
fn hello_snapshot() {
    let got = ir("fn main() {\n    let n = 6 * 7;\n    println!(\"Hello: {}\", n);\n}\n");
    let want = "\
fn rs.main() -> () {
    let _0: ();
    let _1: i32; // n
    let _2: (i32, bool);
    let _3: ();
    let _4: ();
    let _5: i32;
    let _6: i32;
    let _7: i32;
    let _8: ();

    bb0: {
        StorageLive(_1);
        _2 = CheckedMul(const 6_i32, const 7_i32);
        assert(!move _2.1, Overflow(Mul)) -> bb1;
    }

    bb1: {
        _1 = move _2.0;
        _4 = rs_out_lock() -> bb2;
    }

    bb2: {
        _5 = rs_write(const &rs_stdout, const \"Hello: \") -> bb3;
    }

    bb3: {
        _6 = rs_fmt_i32(const &rs_stdout, const &rs_spec_display, copy _1) -> bb4;
    }

    bb4: {
        _7 = rs_write(const &rs_stdout, const \"\\n\") -> bb5;
    }

    bb5: {
        _8 = rs_out_unlock() -> bb6;
    }

    bb6: {
        FakeRead(_1);
        _3 = const ();
        _0 = const ();
        StorageDead(_1);
        return;
    }
}

fn rs_user_main() -> i32 {
    let _0: i32;
    let _1: ();

    bb0: {
        _1 = rs.main() -> bb1;
    }

    bb1: {
        _0 = const 0_i32;
        return;
    }
}
";
    assert_eq!(got, want, "got:\n{}", got);
}

/// G3 (plan 3.9): what an impl's `const N: usize` doesn't cover says so,
/// and a signature's `[T; N]` prints as rustc writes it.
#[test]
fn const_generic_limits() {
    for (src, what) in [
        ("trait L { fn l(&self) -> u8; } impl<const N: usize> L for [u8; N] { fn l(&self) -> u8 { let [a, ..] = *self; a } } fn main() {}", "an array pattern on a const generic length"),
        // G150: an associated const's (built as a const fn, used or not: it overflowed the stack)
        ("trait Len { const LEN: usize; } impl<const N: usize> Len for [u8; N] { const LEN: usize = N; } fn main() {}", "a const generic parameter as a value"),
        // (a fn's is in, G209; a struct's isn't)
        ("struct B<const N: usize> { b: [u8; N] } fn main() {}", "a const generic parameter"),
        ("trait L {} impl<const N: u8> L for [u8; 3] {} fn main() {}", "other than `const N: usize`"),
    ] {
        let (_, d) = run(src);
        assert!(show(&d).contains(what) && show(&d).contains("not supported"), "{src}:\n{}", show(&d));
    }
    let (_, d) = run("trait L { fn l(&self); } impl<const N: usize> L for [u8; N] { fn l(&self) {} } fn main() { [1i32; 2].l(); }");
    assert!(show(&d).contains("E0599"), "{}", show(&d));
}

/// G139: `self: Box<Self>` is a method at a `Box<X>` step only (no
/// autobox: E0599), checked against the trait's receiver (E0053); other
/// explicit `self` types stay unsupported.
#[test]
fn box_self_receiver_limits() {
    for (src, what) in [
        ("trait Sh { fn a(&self) -> u32; fn b(self: Box<Self>) -> u32 { self.a() } } struct Q(u32); impl Sh for Q { fn a(&self) -> u32 { self.0 } } fn main() { let _ = Q(2).b(); }", "E0599"),
        ("trait T { fn f(self: Box<Self>) -> i32; } struct S; impl T for S { fn f(self) -> i32 { 1 } } fn main() {}", "E0053"),
        ("struct N(i32); impl N { fn get(self: &Box<Self>) -> i32 { 0 } } fn main() {}", "this `self` type is not supported"),
    ] {
        let (_, d) = run(src);
        assert!(show(&d).contains(what), "{src}:\n{}", show(&d));
    }
    let (_, d) = run("trait Sh { fn b(self: Box<Self>) -> u32; } struct Q(u32); impl Sh for Q { fn b(self: Box<Self>) -> u32 { self.0 } } fn main() { let x: Box<dyn Sh> = Box::new(Q(3)); let _ = x.b(); }");
    assert!(d.is_empty(), "{}", show(&d));
}

/// G120: an impl whose bound fails at the known trait arguments is no
/// candidate for a projection (core's blanket TryFrom beside `i8:
/// TryFrom<u8>`; a user crate can't write the pair, rustc's E0119).
#[test]
fn projection_prunes_failing_blanket() {
    let src = "trait Tf<T>: Sized { type E; fn tf(v: T) -> Result<Self, Self::E>; }
        impl<T, U: Into<T>> Tf<U> for T { type E = (); fn tf(v: U) -> Result<T, ()> { Ok(v.into()) } }
        impl Tf<u8> for i8 { type E = u32; fn tf(v: u8) -> Result<i8, u32> { if v < 128 { Ok(v as i8) } else { Err(v as u32) } } }
        fn main() { let a = i8::tf(200u8); let b: Result<i8, u32> = a; let c = u32::tf(7u8); let d: Result<u32, ()> = c; let _ = (b, d); }";
    let (c, d) = run(src);
    assert!(c.is_some(), "{}", show(&d));
}

/// G122: unsizing a type with an inference variable in it to a dyn: no
/// panic; without the impl, E0277.
#[test]
fn dyn_unsize_infer_var() {
    let src = "trait Sh { fn a(&self) -> i64; } struct Wr<T> { v: T } fn main() { let w = Wr { v: 3i32 }; let d: &dyn Sh = &w; let _ = (d.a(), w.v); }";
    assert_eq!(codes(src), ["E0277"]);
}

/// G112: diagnostics name the formatter `Formatter`, not rsrt.h's `rs_formatter`.
#[test]
fn formatter_named_in_diagnostics() {
    let (_, d) = run("use std::fmt; struct P; impl fmt::Display for P { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.nope() } } fn main() {}");
    assert!(d.len() == 1 && d[0].msg.contains("`&mut Formatter`"), "{}", show(&d));
}

#[test]
fn errors_have_codes() {
    assert_eq!(codes("fn main() { let x: i32 = true; }"), ["E0308"]);
    assert_eq!(codes("fn main() { y; }"), ["E0425"]);
    assert_eq!(codes("fn main() { let x = 1; x.foo(); }"), ["E0599"]);
    assert_eq!(codes("fn f(a: i32) {} fn main() { f(1, 2); }"), ["E0061"]);
    assert_eq!(codes("fn main() { let a: u32 = 1; let b: i64 = 2; let c = a + b; }"), ["E0308"]);
    assert_eq!(codes("struct P { x: i32 } fn main() { let p = P { x: 1 }; p.y; }"), ["E0609"]);
    assert_eq!(codes("struct P { x: i32 } fn main() { let p = P { }; }"), ["E0063"]);
    assert_eq!(codes("fn main() { let x: Foo = 1; }"), ["E0412"]);
    assert_eq!(codes("fn main() { break; }"), ["E0268"]);
    assert_eq!(codes("enum E { A, B } fn main() { let e = E::A; match e { E::A => {} } }"), ["E0004"]);
    assert_eq!(codes("fn main() { let x = 5u32; let y = -x; }"), ["E0600"]);
    assert_eq!(codes("fn main() { let x = None; }"), ["E0282"]);
    assert_eq!(codes("fn f() -> i32 { return; } fn main() {}"), ["E0069"]);
    // generics are M5's; a trait bound other than Copy is step 2's
    assert_eq!(codes("fn f<T>(x: T) {} fn main() {}"), Vec::<String>::new());
    assert_eq!(codes("fn f<T: Hash>(x: T) {} fn main() {}"), ["-"]);
    assert_eq!(codes("fn main() { let o = Some(1); let Some(x) = o; }"), ["E0005"]);
    assert_eq!(codes("fn f() -> Option<i32> { let r: Result<i32, i32> = Ok(1); let x = r?; Some(x) } fn main() {}"), ["E0277"]);
    assert_eq!(codes("struct S; fn main() { println!(\"{}\", S); }"), ["E0277"]);
    assert_eq!(codes("fn main() { let x = 300u8; }"), ["-"]);
}

/// An `as` operand's expected type is only a hint (rustc's
/// ExpectCastableToType): a labeled block's or a `loop`'s `break` values and
/// tail have their own type, and a mismatch among them is still an error.
#[test]
fn labeled_block_under_cast() {
    let none = Vec::<String>::new();
    assert_eq!(codes("fn f(c: bool) -> u32 { ('b: { if c { break 'b 'x'; } 'y' }) as u32 } fn main() {}"), none);
    assert_eq!(codes("fn f(c: bool) -> u32 { -('b: { if c { break 'b 5i8; } 6i8 }) as u32 } fn main() {}"), none);
    assert_eq!(codes("fn f(c: bool) -> u32 { (loop { if c { break 1u8; } }) as u32 } fn main() {}"), none);
    assert_eq!(codes("fn f(c: bool) -> u32 { ('b: { if c { break 'b 'x'; } 5u8 }) as u32 } fn main() {}"), ["E0308"]);
    assert_eq!(codes("fn f(c: bool) -> u32 { ('b: { if c { break 'b 1u8; } }) as u32 } fn main() {}"), ["E0308"]);
    assert_eq!(codes("fn f() -> u32 { (loop { break; }) as u32 } fn main() {}"), ["E0605"]);
    // a required type still coerces each break value and the tail
    assert_eq!(codes("fn f(c: bool) -> usize { let s: &[i32] = 'b: { if c { break 'b &[1, 2]; } &[3] }; s.len() } fn main() {}"), none);
}

/// An error in one body doesn't stop the checking of the next.
#[test]
fn errors_in_every_body() {
    assert_eq!(codes("fn a() -> i32 { true } fn b() { let x: u8 = \"s\"; } fn c() { 1 + ; } fn d() { y; } fn main() {}"), ["E0308", "E0308", "-", "E0425"]);
}

/// `impl fmt::Display` / `impl fmt::Debug` (compiler-known before M5).
#[test]
fn fmt_impls() {
    let ok = "use std::fmt;
struct P(i32);
impl fmt::Display for P { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, \"{}\", self.0)?; f.write_str(\"!\") } }
impl std::fmt::Debug for P { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.pad(\"P\") } }
fn main() { println!(\"{} {:?} {:>4}\", P(1), P(2), P(3)); }";
    assert_eq!(codes(ok), Vec::<String>::new());
    let (c, _) = run(ok);
    let c = c.unwrap();
    for b in c.bodies.iter() {
        let ds = crate::borrowck::check_body(&c.tcx, b);
        assert!(ds.iter().all(|d| d.level != crate::diag::Level::Error), "{}", show(&ds));
    }
    let pre = "use std::fmt::{self, Display, Formatter};\n";
    let with = |s: &str| std::format!("{}{} fn main() {{}}", pre, s);
    assert_eq!(codes(&with("impl Display for i32 { fn fmt(&self, f: &mut Formatter) -> fmt::Result { Ok(()) } }")), ["E0117"]);
    assert_eq!(codes(&with("struct S; impl Display for S { fn show(&self) {} }")), ["E0046", "E0407"]);
    assert_eq!(codes(&with("struct S; impl Display for S {}")), ["E0046"]);
    assert_eq!(codes(&with("#[derive(Debug)] struct S; impl fmt::Debug for S { fn fmt(&self, f: &mut Formatter) -> fmt::Result { Ok(()) } }")), ["E0119"]);
    assert_eq!(codes(&with("struct S; impl Display for S { fn fmt(&self, f: &mut Formatter) -> i32 { 0 } }")), ["E0053"]);
    assert_eq!(codes(&with("struct S; impl Clone for S { fn clone(&self) -> S { S } }")), Vec::<String>::new());
    assert_eq!(codes(&with("struct S; impl PartialOrd for S {}")), ["E0046", "E0277"]);
    assert_eq!(codes(&with("fn f(x: i32) { write!(x, \"a\"); }")), ["-"]);
    assert_eq!(codes("use std::collections::TryReserveError; fn main() {}"), ["-"]);
    assert_eq!(codes("use std::collections::HashMap; fn main() {}"), Vec::<String>::new());
    assert_eq!(codes("struct S; fn main() { println!(\"{}\", S); }"), ["E0277"]);
    assert_eq!(codes("fn main() { std::process::exit(0); }"), Vec::<String>::new());
    assert_eq!(codes("use std::process; fn main() { process::exit(0); }"), Vec::<String>::new());
    assert_eq!(codes("fn main() { let m = std::i32::MAX; let e = core::fmt::Error; }"), Vec::<String>::new());
}

#[test]
fn no_main() {
    assert_eq!(codes("fn f() {}"), ["E0601"]);
}

fn regions_of(src: &str, name: &str) -> crate::ty::SigRegions {
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    let f = c.tcx.fns.iter().find(|f| f.symbol == name).unwrap_or_else(|| panic!("no {}", name));
    f.regions.clone().unwrap()
}

#[test]
fn sig_regions() {
    let r = regions_of("fn longest<'a>(x: &'a str, y: &'a str) -> &'a str { x } fn main() {}", "rs.longest");
    assert_eq!((r.count, r.refs, r.elided), (1, std::vec![1, 1, 1], std::vec![]));
    let r = regions_of("fn mix<'a>(x: &'a str, y: &str, z: &'_ u8) -> &'a str { x } fn main() {}", "rs.mix");
    assert_eq!((r.count, r.refs, r.elided), (3, std::vec![1, 2, 3, 1], std::vec![2, 3]));
    let r = regions_of("fn f(x: &i32, y: &mut u8) -> i32 { *x } fn main() {}", "rs.f");
    assert_eq!((r.count, r.refs), (2, std::vec![1, 2]));
    let r = regions_of("fn f(x: &str) -> &str { x } fn main() {}", "rs.f");
    assert_eq!((r.count, r.refs), (1, std::vec![1, 1]));
    let r = regions_of("struct S { v: i32 } impl S { fn get(&self, x: &i32) -> &i32 { &self.v } } fn main() {}", "rs.S.get");
    assert_eq!((r.count, r.refs), (2, std::vec![1, 2, 1]));
    let r = regions_of("fn g(x: &&i32, p: *const &u8) {} fn main() {}", "rs.g");
    assert_eq!((r.count, r.refs), (3, std::vec![1, 2, 3]));
    let r = regions_of("fn h(x: Option<&i32>) -> Option<&i32> { x } fn main() {}", "rs.h");
    assert_eq!((r.count, r.refs), (1, std::vec![1, 1]));
    let r = regions_of("fn s() -> &'static str { \"x\" } fn main() {}", "rs.s");
    assert_eq!((r.count, r.refs), (0, std::vec![0]));
    let r = regions_of("fn b<'a, 'b: 'a>(x: &'a i32, y: &'b i32) where 'a: 'b {} fn main() {}", "rs.b");
    assert_eq!((r.count, r.refs, r.bounds), (2, std::vec![1, 2], std::vec![(2, 1), (1, 2)]));
    let r = regions_of("fn t(x: (&i32, [&u8; 2]), f: fn(&i32)) {} fn main() {}", "rs.t");
    assert_eq!((r.count, r.refs), (2, std::vec![1, 2]));
    assert_eq!(codes("fn bad(x: &i32, y: &i32) -> &i32 { x } fn main() {}"), ["E0106"]);
    assert_eq!(codes("fn bad() -> &i32 { loop {} } fn main() {}"), ["E0106"]);
    assert_eq!(codes("fn bad(x: &'b i32) {} fn main() {}"), ["E0261"]);
    assert_eq!(codes("fn same<'a>(x: &'a i32, y: &'a i32) -> &i32 { x } fn main() {}"), ["E0106"]);
    assert_eq!(codes("fn hr(f: for<'a> fn(&'a i32)) {} fn main() {}"), ["-"]);
}

/// SigRegions.self_ty: an impl method's self type and its slots in the
/// method's numbering; None for free fns and trait methods.
#[test]
fn sig_regions_self_ty() {
    let src = "struct F<'a, 'b>(&'a &'b ()); struct S; struct W<T>(T); trait Tr { fn d(&self) -> u8 { 0 } fn r(&self); } \
               impl<'a, 'b> F<'a, 'b> { fn f<'c>(&self, x: &'c u8) {} } impl<'a> F<'a, 'static> { fn g() {} } impl F<'_, '_> { fn h(self) {} } \
               impl S { fn s() {} } impl<T> W<T> { fn w(&self) {} } impl<'a> Tr for F<'a, 'a> { fn r(&self) {} } fn free(x: &u8) {} fn main() {}";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    let st = |name: &str| {
        let f = c.tcx.fns.iter().find(|f| f.symbol == name).unwrap_or_else(|| panic!("no {}", name));
        f.regions.as_ref().unwrap().self_ty.as_ref().map(|(t, slots)| {
            let n = match c.tcx.kind(*t) {
                crate::ty::TyKind::Adt(a, _) => c.sy.str(c.tcx.adts[a.0 as usize].name).to_string(),
                k => std::format!("{:?}", k),
            };
            (n, slots.clone())
        })
    };
    let some = |n: &str, v: &[u32]| Some((n.to_string(), v.to_vec()));
    assert_eq!(st("rs.F.f"), some("F", &[1, 2]));
    assert_eq!(st("rs.F.g"), some("F", &[1, 0]));
    assert_eq!(st("rs.F.h"), some("F", &[1, 2]));
    assert_eq!(st("rs.S.s"), some("S", &[]));
    assert_eq!(st("rs.W.w"), some("W", &[]));
    assert_eq!(st("rs.free"), None);
    // a trait impl's method; a trait's default method and declaration
    assert_eq!(st("rs.F.Tr.r"), some("F", &[1, 1]));
    assert_eq!(st("rs.Tr.d"), None);
    if c.tcx.fns.iter().any(|f| f.symbol == "rs.Tr.r") {
        assert_eq!(st("rs.Tr.r"), None);
    }
}

fn adt_regions_of(src: &str, name: &str) -> crate::ty::AdtRegions {
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    let a = c.tcx.adts.iter().position(|a| c.sy.str(a.name) == name).unwrap_or_else(|| panic!("no {}", name));
    c.tcx.adt_regions(crate::ty::AdtId(a as u32)).cloned().unwrap_or_else(|| panic!("no regions for {}", name))
}

#[test]
fn lifetime_adts() {
    let p = "struct P<'a> { src: &'a str, pos: usize } ";
    let r = adt_regions_of(&std::format!("{}fn main() {{}}", p), "P");
    assert_eq!((r.count, r.fields, r.bounds), (1, std::vec![std::vec![std::vec![1], std::vec![]]], std::vec![]));
    let src = "enum T<'a, 'b: 'a> { W(&'a str, &'b [&'static u8]), N(i64), E } struct H<'x> { t: Option<T<'x, 'x>>, r: &'x mut [i32] } fn main() {}";
    let r = adt_regions_of(src, "T");
    assert_eq!((r.count, r.bounds), (2, std::vec![(2, 1)]));
    assert_eq!(r.fields, std::vec![std::vec![std::vec![1], std::vec![2, 0]], std::vec![std::vec![]], std::vec![]]);
    let r = adt_regions_of(src, "H");
    assert_eq!(r.fields, std::vec![std::vec![std::vec![1, 1], std::vec![1]]]);
    // no entry without lifetime parameters
    let (c, _) = run("struct S { s: &'static str } fn main() {}");
    let c = c.unwrap();
    let a = c.tcx.adts.iter().position(|a| c.sy.str(a.name) == "S").unwrap();
    assert!(c.tcx.adt_regions(crate::ty::AdtId(a as u32)).is_none());

    // signatures: an ADT gives one slot per lifetime parameter
    let im = "impl<'a> P<'a> { fn new(s: &'a str) -> P<'a> { P { src: s, pos: 0 } } fn rest(&self) -> &str { &self.src[self.pos..] } \
              fn word(&mut self) -> Option<&'a str> { None } fn me(self) -> Self { self } fn two<'b>(&self, x: &'b u8) -> &'b u8 { x } } ";
    let src = std::format!("{}{}fn el(p: P) -> &str {{ p.src }} fn an(p: &P<'_>) -> usize {{ p.pos }} fn main() {{}}", p, im);
    let r = regions_of(&src, "rs.P.new");
    assert_eq!((r.count, r.refs), (1, std::vec![1, 1]));
    let r = regions_of(&src, "rs.P.rest");
    assert_eq!((r.count, r.refs), (2, std::vec![2, 1, 2]));
    let r = regions_of(&src, "rs.P.word");
    assert_eq!((r.count, r.refs), (2, std::vec![2, 1, 1]));
    let r = regions_of(&src, "rs.P.me");
    assert_eq!((r.count, r.refs), (1, std::vec![1, 1]));
    let r = regions_of(&src, "rs.P.two");
    assert_eq!((r.count, r.refs, r.elided), (3, std::vec![3, 1, 2, 2], std::vec![3]));
    let r = regions_of(&src, "rs.P.new");
    assert!(r.elided.is_empty());
    let r = regions_of(&src, "rs.el");
    assert_eq!((r.count, r.refs, r.elided), (1, std::vec![1, 1], std::vec![1]));
    let r = regions_of(&src, "rs.an");
    assert_eq!((r.count, r.refs, r.elided), (2, std::vec![1, 2], std::vec![1, 2]));
    // `impl P<'_>`: an anonymous impl lifetime, numbered first
    let src = std::format!("{}impl P<'_> {{ fn get<'q>(&self, x: &'q i32) -> &str {{ self.src }} }} fn main() {{}}", p);
    let r = regions_of(&src, "rs.P.get");
    assert_eq!((r.count, r.refs, r.elided), (3, std::vec![3, 1, 2, 3], std::vec![1, 3]));

    // errors
    assert_eq!(codes("struct S { x: &i32 } fn main() {}"), ["E0106"]);
    assert_eq!(codes("struct S { x: &'_ i32 } fn main() {}"), ["E0106"]);
    assert_eq!(codes(&std::format!("{}struct U<'a> {{ p: P }} fn main() {{}}", p)), ["E0106"]);
    assert_eq!(codes("struct S<'a> { x: &'b i32 } fn main() {}"), ["E0261"]);
    assert_eq!(codes("struct S<'a> { x: i32 } fn main() {}"), ["E0392"]);
    assert_eq!(codes("enum E<'a, 'b> { A(&'a u8), B } fn main() {}"), ["E0392"]);
    assert_eq!(codes(&std::format!("{}struct Q {{ p: P<'static, 'static> }} fn main() {{}}", p)), ["E0107"]);
    assert_eq!(codes(&std::format!("{}impl<'a> P<'a> {{ fn f<'a>(&self) {{}} }} fn main() {{}}", p)), ["E0496"]);
    assert_eq!(codes(&std::format!("{}impl<'a> P<'a> {{ fn h(p: Self) -> &str {{ p.src }} }} fn main() {{}}", p)), ["E0106"]);
    assert_eq!(codes(&std::format!("{}fn k() -> P {{ loop {{}} }} fn main() {{}}", p)), ["E0106"]);
    assert_eq!(codes(&std::format!("{}fn k(p: P<'z>) {{}} fn main() {{}}", p)), ["E0261"]);
}

/// `let` annotations naming lifetimes: StmtKind::Ascribe with each slot's.
#[test]
fn let_ascribe() {
    let src = "struct P<'a> { s: &'a str } \
               impl<'a> P<'a> { fn get(&self) -> &'a str { let t: &'a str = self.s; let me: &Self = self; let _q: Self = P { s: me.s }; t } } \
               fn f<'x>(v: &'x i32) -> i32 { let a: &'x i32 = v; let b: &i32 = v; let c: (&'static str, &'_ i32) = (\"s\", v); \
               let n: i32 = 3; let p: P<'static> = P { s: \"k\" }; *a + *b + n + c.0.len() as i32 + p.s.len() as i32 } \
               fn main() { let r: &'static i32 = &7; println!(\"{} {}\", f(r), P { s: \"z\" }.get()); }";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    let asc = |name: &str| -> Vec<(u32, Vec<u32>)> {
        let b = c.bodies.iter().find(|b| c.tcx.func(b.func).symbol == name).unwrap();
        let mut v = Vec::new();
        for k in &b.blocks {
            for st in &k.stmts {
                if let crate::ir::StmtKind::Ascribe(l, rs) = &st.kind {
                    v.push((l.0, rs.clone()));
                }
            }
        }
        v
    };
    let m = u32::MAX;
    assert_eq!(asc("rs.f"), std::vec![(2, std::vec![1]), (4, std::vec![0, m]), (6, std::vec![0])]);
    assert_eq!(asc("rs.P.get"), std::vec![(2, std::vec![1]), (3, std::vec![m, 1]), (4, std::vec![1])]);
    assert_eq!(asc("rs.main"), std::vec![(1, std::vec![0])]);
    assert_eq!(codes("fn g() { let x: &'q i32 = &1; } fn main() {}"), ["E0261"]);
}

/// Borrowck on the IR of every corpus program: it must accept them all.
#[test]
fn corpus_borrowck() {
    let mut bad = Vec::new();
    for (name, src) in corpus(&["M1", "M2", "M3", "M5"]) {
        let (c, d) = run(&src);
        let Some(c) = c else {
            bad.push(std::format!("{}: analysis failed\n{}", name, show(&d)));
            continue;
        };
        // instances are checked as their generic bodies (which `Collect` has)
        for b in c.bodies.iter().filter(|b| c.tcx.func(b.func).instance_of.is_none()) {
            let ds = crate::borrowck::check_body(&c.tcx, b);
            let errs: Vec<&Diag> = ds.iter().filter(|d| d.level == crate::diag::Level::Error).collect();
            if !errs.is_empty() {
                let sym = &c.tcx.func(b.func).symbol;
                let errs: Vec<Diag> = errs.into_iter().cloned().collect();
                bad.push(std::format!("{} {}:\n{}{}", name, sym, show(&errs), crate::ir::print::print_body(&c.tcx, &c.sy, b)));
            }
        }
    }
    assert!(bad.is_empty(), "{} bodies rejected:\n{}", bad.len(), bad.join("\n"));
}

/// The borrowck corpus through sema and borrowck: prints agreement (the
/// expectations are G's to meet; this only checks that sema's IR gets there).
#[test]
#[ignore]
fn borrowck_corpus_report() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/borrowck");
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    for p in names {
        if p.extension().map(|e| e != "rs").unwrap_or(true) {
            continue;
        }
        let src = std::fs::read_to_string(&p).unwrap();
        let exp = src.lines().find(|l| l.starts_with("//@ expect:")).map(|l| l[11..].trim().to_string()).unwrap_or_default();
        let (c, d) = run(&src);
        let got = match c {
            None => std::format!("sema: {}", show(&d).replace('\n', " | ")),
            Some(c) => {
                let mut codes = Vec::new();
                for b in c.bodies.iter() {
                    for d in crate::borrowck::check_body(&c.tcx, b) {
                        if d.level == crate::diag::Level::Error {
                            codes.push(String::from(d.code.unwrap_or("reject")));
                        }
                    }
                }
                if codes.is_empty() { String::from("accept") } else { codes.join(",") }
            }
        };
        std::println!("{:40} expect {:8} got {}", p.file_name().unwrap().to_string_lossy(), exp, got);
    }
}

/// `==` on compound types: synthesized `rs.eq.N`, operands borrowed (not
/// moved), borrowck accepts every body.
#[test]
fn compound_eq() {
    let src = "#[derive(PartialEq)] enum E { A, B(i32, &'static str), C { x: [u8; 2] } }
#[derive(PartialEq)] struct S { e: E, t: (bool, char) }
fn main() {
    let a = S { e: E::B(1, \"x\"), t: (true, 'c') };
    let b = S { e: E::C { x: [1, 2] }, t: (true, 'c') };
    let same = a == b || a != b;
    let v = [1, 2, 3];
    let w = &v[..2] == &v[1..];
    let o = Some(a) == None;
    let _ = (same, w, o, b);
}
";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    let eqs = c.tcx.fns.iter().filter(|f| f.symbol.starts_with("rs.eq.")).count();
    assert!(eqs >= 4, "{} eq fns", eqs);
    for b in c.bodies.iter() {
        let ds = crate::borrowck::check_body(&c.tcx, b);
        let errs: Vec<Diag> = ds.into_iter().filter(|d| d.level == crate::diag::Level::Error).collect();
        assert!(errs.is_empty(), "{}:\n{}{}", c.tcx.func(b.func).symbol, show(&errs), crate::ir::print::print_body(&c.tcx, &c.sy, b));
    }
    assert_eq!(codes("struct N; #[derive(PartialEq)] struct S { n: N } fn main() { let a = S { n: N }; let b = a == S { n: N }; }"), ["E0369"]);
    assert!(codes("fn main() { let a = (1, 2); let b = a < (1, 3); }").is_empty());
    // slices against arrays, either way round
    assert_eq!(codes("fn main() { let v = [1, 2]; let b = &v[..0] == &[]; let c = &[1, 2] != &v[..]; }"), Vec::<String>::new());
    // turbofish on variants
    assert_eq!(codes("fn main() { let b = None::<i32> == None; let c = Option::<u8>::None; let d = Some::<u8>(3); }"), Vec::<String>::new());
    assert_eq!(codes("fn main() { let c = None::<u8, u8>; }"), ["E0107"]);
}

/// Slice and array patterns: exhaustiveness by length, borrowck accepts.
#[test]
fn slice_patterns() {
    let src = "fn describe(s: &[i32]) -> i32 {
    match s { [] => 0, [x] => *x, [first, .., last] if first == last => 100, [first, rest @ .., last] => first * 10 + last + rest.len() as i32 }
}
fn classify(v: &[bool]) -> u8 {
    match v { [true, ..] => 1, [.., true] => 2, [false, false] => 3, [_, _, _, ..] => 4, [_] | [] | [_, _] => 5 }
}
fn main() {
    let v = [1, 2, 3];
    let [a, b, c] = v;
    let [[x, _], [_, y]] = [[1, 2], [3, 4]];
    let s: &mut [i32] = &mut [1, 2, 3];
    if let [first, .., last] = s { *first = 0; *last = 1; }
    if let [_, mid @ ..] = &v[..] { let _ = mid.len(); }
    let _ = (describe(&v), classify(&[true]), a + b + c + x + y);
}
";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    for b in c.bodies.iter() {
        let ds = crate::borrowck::check_body(&c.tcx, b);
        let errs: Vec<Diag> = ds.into_iter().filter(|d| d.level == crate::diag::Level::Error).collect();
        assert!(errs.is_empty(), "{}:\n{}{}", c.tcx.func(b.func).symbol, show(&errs), crate::ir::print::print_body(&c.tcx, &c.sy, b));
    }
    assert_eq!(codes("fn f(s: &[i32]) -> i32 { match s { [] => 0, [x, ..] if *x > 0 => 1, [_] => 2 } } fn main() {}"), ["E0004"]);
    assert_eq!(codes("fn f(s: &[i32]) { let [a, ..] = s; } fn main() {}"), ["E0005"]);
    assert_eq!(codes("fn main() { let [a, b] = [1, 2, 3]; }"), ["E0527"]);
    assert_eq!(codes("fn main() { let [a, b, c, ..] = [1, 2]; }"), ["E0528"]);
    assert_eq!(codes("fn main() { let [a, b] = 5; }"), ["E0529"]);
    // `name @ ..` is a Proj::Subslice place: borrowed beside its elements
    // (`&mut` too), and by value from an array
    let rest = "fn f(s: &mut [u8]) { if let [h, t @ ..] = s { *h = 0; t[0] = 1; } }
fn g(v: &[i32]) -> usize { match v { [first, mid @ .., last] => mid.len() + (*first + *last) as usize, _ => 0 } }
fn main() { let [a, r @ ..] = [1, 2, 3]; let [x, ref y @ ..] = [4u8, 5, 6]; let _ = (r.len() + a as usize, x, y.len()); }";
    let (c, d) = run(rest);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    for b in c.bodies.iter() {
        let ds = crate::borrowck::check_body(&c.tcx, b);
        let errs: Vec<Diag> = ds.into_iter().filter(|d| d.level == crate::diag::Level::Error).collect();
        assert!(errs.is_empty(), "{}:\n{}{}", c.tcx.func(b.func).symbol, show(&errs), crate::ir::print::print_body(&c.tcx, &c.sy, b));
    }
    let (_, d) = run("fn f(s: &[u8]) -> u8 { match s { [] => 0, [_] => 1 } } fn main() {}");
    assert!(d.len() == 1 && d[0].msg.contains("`[_, _, ..]`"), "{}", show(&d));
}

/// M5 step 1: generic bodies are built once (with `Callee::Generic` for
/// calls at their own parameters); each concrete use is one instance.
#[test]
fn generic_instances() {
    let src = "fn dup<T: Copy>(x: T) -> (T, T) { (x, x) }\n\
               fn twice<T: Copy>(x: T) -> (T, T) { dup(x) }\n\
               struct W<T> { v: T }\n\
               impl<T> W<T> { fn get(self) -> T { self.v } fn mk<U>(v: T, _u: U) -> W<T> { W { v } } }\n\
               fn main() { twice(1); twice(2); twice(1u8); dup(true); W::mk(1, 'c').get(); W::<u8>::mk(1, 2u16); }\n";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    let sym = |b: &Body| c.tcx.func(b.func).symbol.clone();
    let generic: Vec<String> = c.bodies.iter().filter(|b| c.tcx.func(b.func).generics > 0).map(sym).collect();
    assert_eq!(generic, ["rs.dup", "rs.twice", "rs.W.get", "rs.W.mk"]);
    let insts: Vec<&Body> = c.bodies.iter().filter(|b| c.tcx.func(b.func).instance_of.is_some()).collect();
    // twice<i32>, twice<u8>, dup<i32>, dup<u8>, dup<bool>, get<i32>, mk<i32, char>, mk<u8, u16>
    assert_eq!(insts.len(), 8, "{:?}", insts.iter().map(|b| sym(b)).collect::<Vec<_>>());
    let text = crate::ir::print::print_crate(&c.tcx, &c.sy, &c.bodies);
    // the generic body calls dup at its own T; `x` is copied (T: Copy)
    assert!(text.contains("rs.dup::<T0>(copy _1)"), "{}", text);
    for b in insts {
        let generic_call = b.blocks.iter().any(|bl| matches!(bl.term.kind, crate::ir::TermKind::Call { func: crate::ir::Callee::Generic(..), .. }));
        assert!(!generic_call, "{}", crate::ir::print::print_body(&c.tcx, &c.sy, b));
        assert!(b.locals.iter().all(|l| !mono::has_param(&c.tcx, l.ty)));
    }
}

#[test]
fn generic_errors() {
    assert_eq!(codes("fn main<T>() {}"), ["E0131"]);
    assert_eq!(codes("fn id<T>(x: T) -> T { x }\nfn main() { id::<i32, u8>(1); }"), ["E0107"]);
    // a method turbofish counts the method's own parameters, not those
    // `F::E` in its signature adds (inherent and trait methods)
    let proj = "trait T { type E; }\nimpl T for i32 { type E = u8; }\nstruct W;\nimpl W { fn g<F: T>(&self) -> Option<F::E> { None } }\ntrait G { fn k<F: T>(&self) -> Option<F::E> { None } }\nimpl G for W {}\n";
    assert_eq!(codes(&std::format!("{proj}fn main() {{ let _ = W.g::<i32>(); let _ = W.k::<i32>(); }}")), [] as [&str; 0]);
    assert_eq!(codes(&std::format!("{proj}fn main() {{ let _ = W.g::<i32, u8>(); }}")), ["E0107"]);
    assert_eq!(codes("fn n<T>() -> Option<T> { None }\nfn main() { let _x = n(); }"), ["E0282"]);
    assert_eq!(codes("fn f<T>(x: T, y: T) -> bool { x == y }\nfn main() {}"), ["E0369"]);
    assert_eq!(codes("fn f<T>(x: T) { println!(\"{}\", x); }\nfn main() {}"), ["E0277"]);
    assert_eq!(codes("fn f<T, T>(x: T) {}\nfn main() {}"), ["E0403"]);
    let poly = "fn f<T>(x: T, n: u32) -> u32 { if n == 0 { 0 } else { f((x, 1), n - 1) } }\nfn main() { f(1, 3); }";
    let (_, d) = run(poly);
    assert!(d.iter().any(|d| d.msg.contains("recursion limit")), "{}", show(&d));
}

/// Instances and the generic store of the files in `RSC_MEASURE`
/// (space-separated paths): `cargo test generic_store_report -- --ignored --nocapture`.
#[test]
#[ignore]
fn generic_store_report() {
    let paths = std::env::var("RSC_MEASURE").unwrap_or_default();
    for p in paths.split_whitespace() {
        let src = std::fs::read(p).unwrap();
        let mut s = Sema::new(opts(), Interner::new());
        let mut sink = Collect::default();
        let ok = s.run("t.rs", src, &mut sink);
        let store = s.generic_store.bytes();
        let all: usize = sink.0.iter().map(mono::body_bytes).sum();
        std::println!(
            "{}: ok {}, fns {}, generic bodies {}, instances {}, generic store {} B, all bodies {} B",
            p, ok, s.tcx.fns.len(), s.generic_store.len(), s.instances_built, store, all
        );
    }
}

/// M5 step 2: trait method declarations are generic FnDefs (Self =
/// Param(0)), so codegen skips them; calls on a `T: Tr` stay
/// `Callee::Trait` in the generic body and go to the impl in instances.
#[test]
fn trait_static_dispatch() {
    let src = "trait Tr<A> { fn get(&self, a: A) -> u32; fn dflt(&self) -> u32 { 7 } }\n\
               struct S;\n\
               impl Tr<u8> for S { fn get(&self, a: u8) -> u32 { a as u32 } }\n\
               fn call<T: Tr<u8>>(x: &T) -> u32 { let f: fn(&T) -> u32 = T::dflt; x.get(1) + f(x) }\n\
               fn main() { call(&S); }\n";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    for (sym, g) in [("rs.Tr.get", 2), ("rs.Tr.dflt", 2), ("rs.std.fmt.Display.fmt", 1), ("rs.std.fmt.Debug.fmt", 1)] {
        let f = c.tcx.fns.iter().find(|f| f.symbol == sym).unwrap_or_else(|| panic!("no {}", sym));
        assert_eq!(f.generics, g, "{}", sym);
    }
    let body = |sym: &str| c.bodies.iter().find(|b| c.tcx.func(b.func).symbol == sym).unwrap_or_else(|| panic!("no body {}", sym));
    let g = crate::ir::print::print_body(&c.tcx, &c.sy, body("rs.call"));
    assert!(g.contains("trait rs.Tr.get::<T0, u8>"), "{}", g);
    assert!(g.contains("fn rs.Tr.dflt::<T0, u8>"), "{}", g);
    let i = crate::ir::print::print_body(&c.tcx, &c.sy, body("rs.call.inst"));
    assert!(i.contains("rs.S.Tr.get(") && i.contains("fn rs.Tr.dflt.inst"), "{}", i);
    // the default body is an instance of the declaration
    assert!(c.bodies.iter().any(|b| c.tcx.func(b.func).instance_of.as_ref().is_some_and(|(g, _)| c.tcx.func(*g).symbol == "rs.Tr.dflt")));
}

#[test]
fn trait_errors() {
    let t = "trait Sh { fn area(&self) -> u32; fn d(&self) -> u32 { 1 } }\nstruct S;\n";
    let with = |s: &str| std::format!("{}{}\nfn main() {{}}", t, s);
    assert_eq!(codes(&with("fn f<T: Sh>(x: T) {} fn g() { f(1); }")), ["E0277"]);
    assert_eq!(codes(&with("fn f<T>(x: T) -> u32 { x.area() }")), ["E0599"]);
    assert_eq!(codes(&with("impl Sh for S {}")), ["E0046"]);
    assert_eq!(codes(&with("impl Sh for S { fn area(&self) -> u32 { 1 } fn z(&self) {} }")), ["E0407"]);
    assert_eq!(codes(&with("impl Sh for S { fn area(&self) -> u32 { 1 } } impl<T> Sh for T { fn area(&self) -> u32 { 2 } }")), ["E0119"]);
    assert_eq!(codes(&with("trait Sh2 { fn area(&self) -> u32; } impl Sh for S { fn area(&self) -> u32 { 1 } } impl Sh2 for S { fn area(&self) -> u32 { 2 } } fn g() { S.area(); }")), ["E0034"]);
    assert_eq!(codes(&with("impl Sh for S { fn area(&self) -> u8 { 1 } }")), ["E0053"]);
    assert_eq!(codes(&with("impl Sh for S { fn area(&self, x: u8) -> u32 { 1 } }")), ["E0050"]);
    assert_eq!(codes(&with("impl Sh for S { fn area() -> u32 { 1 } }")), ["E0186"]);
    assert_eq!(codes(&with("impl Sh for S { fn area(&self) -> u32 { 1 } fn d<U>(&self) -> u32 { 2 } }")), ["E0049"]);
    assert_eq!(codes(&with("fn f<T: Nope>(x: T) {}")), ["E0405"]);
    assert_eq!(codes(&with("fn f<T: S>(x: T) {}")), ["E0404"]);
    assert_eq!(codes(&with("trait N: Sh {} impl N for S {}")), ["E0277"]);
    assert_eq!(codes(&with("fn f<T: Copy>(x: T) {} fn g() { f(S); }")), ["E0277"]);
    assert_eq!(codes(&with("struct W<T>(T); impl<T: std::fmt::Display> std::fmt::Display for W<T> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { Ok(()) } } fn g() { println!(\"{}\", W(S)); }")), ["E0277"]);
    assert_eq!(codes(&with("#[derive(Debug)] struct P<T>(T); fn f<T>(x: P<T>) { println!(\"{:?}\", x); }")), ["E0277"]);
}

#[test]
fn drop_errors() {
    let t = "struct D(u32);\nimpl Drop for D { fn drop(&mut self) {} }\nstruct W<T>(T);\n";
    let with = |s: &str| std::format!("{}{}\nfn main() {{}}", t, s);
    assert_eq!(codes(&with("")), Vec::<String>::new());
    assert_eq!(codes(&with("fn g(mut d: D) { d.drop(); }")), ["E0040"]);
    assert_eq!(codes(&with("fn g(mut d: D) { Drop::drop(&mut d); }")), ["E0040"]);
    assert_eq!(codes(&with("fn g(mut d: D) { D::drop(&mut d); }")), ["E0040"]);
    assert_eq!(codes(&with("impl Drop for u32 { fn drop(&mut self) {} }")), ["E0120"]);
    assert_eq!(codes(&with("impl Drop for W<u32> { fn drop(&mut self) {} }")), ["E0366"]);
    assert_eq!(codes(&with("impl<T: Copy> Drop for W<T> { fn drop(&mut self) {} }")), ["E0367"]);
    assert_eq!(codes(&with("struct C<T: Copy>(T); impl<T: Copy> Drop for C<T> { fn drop(&mut self) {} }")), Vec::<String>::new());
    assert_eq!(codes(&with("#[derive(Clone, Copy)] struct C; impl Drop for C { fn drop(&mut self) {} }")), ["E0184"]);
    assert_eq!(codes(&with("impl Drop for D { fn drop(&mut self) {} }")), ["E0119"]);
    assert_eq!(codes(&with("struct P { d: D } fn g(p: P) -> D { p.d }")), Vec::<String>::new());
}

#[test]
fn drop_glue() {
    let src = "struct D(u32);\nimpl Drop for D { fn drop(&mut self) {} }\n\
        struct P { a: D, n: u32 }\nstruct N { n: u32 }\nenum E { A(P), B(u32) }\n\
        struct W<T>(T);\nimpl<T> Drop for W<T> { fn drop(&mut self) {} }\n\
        fn g<T>(x: T) { let _y = x; }\n\
        fn main() { let _e = E::B(1); let _n = N { n: 1 }; let _a = [Some(D(1)), None]; g(W(2u8)); g(3u8); }";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    let tcx = &c.tcx;
    let body_of = |f| c.bodies.iter().find(|b| b.func == f);
    // each glue's header, `fn rs.drop.N(_1: &mut T) -> ()`
    let mut glue: Vec<String> = Vec::new();
    for &(t, f) in &tcx.drop_glue {
        assert_eq!(tcx.needs_drop(t), Some(true));
        assert_eq!(tcx.drop_glue_of(t), Some(f));
        let b = body_of(f).unwrap_or_else(|| panic!("no glue body"));
        let text = crate::ir::print::print_body(tcx, &c.sy, b);
        let head = text.lines().next().unwrap();
        let a = head.find("&mut ").unwrap() + 5;
        let e = head.rfind(") -> ").unwrap();
        glue.push(String::from(&head[a..e]));
    }
    assert!(tcx.drop_glue.windows(2).all(|w| w[0].0 < w[1].0));
    glue.sort();
    // every concrete type that needs a drop, parts included
    assert_eq!(glue, ["D", "E", "Option<D>", "P", "W<u8>", "[Option<D>; 2]"]);
    // instantiation keeps g::<W<u8>>'s Drops and removes g::<u8>'s (the
    // sink here doesn't elaborate the generic body: both of its Drops stay)
    let count = |b: &Body| crate::ir::print::print_body(tcx, &c.sy, b).matches("drop(").count();
    let generic = c.bodies.iter().filter(|b| tcx.func(b.func).symbol == "rs.g").map(count).next();
    let mut drops: Vec<usize> = c
        .bodies
        .iter()
        .filter(|b| tcx.func(b.func).instance_of.is_some() && tcx.func(b.func).symbol.starts_with("rs.g.inst"))
        .map(count)
        .collect();
    drops.sort();
    assert_eq!((generic, drops), (Some(2), alloc::vec![0, 2]));
}

/// A sink with source files to load.
struct Files(Vec<(&'static str, &'static str)>, Collect);

impl BodySink for Files {
    fn body(&mut self, tcx: &mut Tcx, sy: &Interner, body: Body) {
        self.1.body(tcx, sy, body);
    }
    fn load_file(&mut self, path: &str) -> Option<Vec<u8>> {
        self.0.iter().find(|f| f.0 == path).map(|f| f.1.as_bytes().to_vec())
    }
}

fn run_files(root: &str, files: &[(&'static str, &'static str)]) -> Vec<(String, u32)> {
    let mut diags = Vec::new();
    let mut sink = Files(files.to_vec(), Collect::default());
    let src = files.iter().find(|f| f.0 == root).unwrap().1;
    analyze(root, src.as_bytes().to_vec(), opts(), &mut diags, &mut sink);
    diags.iter().map(|d| (String::from(d.code.unwrap_or("-")), d.span.file.0)).collect()
}

#[test]
fn mod_files() {
    let ok = [
        ("d/main.rs", "mod geom; mod util; mod inl { pub mod deep; }\nuse geom::shapes::Sq;\nfn main() { let s = Sq(3); let _ = s.area() + util::twice(4) + inl::deep::K + util::up(); }"),
        ("d/geom/mod.rs", "pub mod shapes;"),
        ("d/geom/shapes.rs", "pub struct Sq(pub u32);\nimpl Sq { pub fn area(&self) -> u32 { self.0 * self.0 } }"),
        ("d/util.rs", "pub mod inner;\npub fn twice(x: u32) -> u32 { x * 2 }\npub fn up() -> u32 { inner::ONE + super::inl::deep::K }"),
        ("d/util/inner.rs", "pub const ONE: u32 = 1;"),
        ("d/inl/deep.rs", "pub const K: u32 = 7;"),
    ];
    assert_eq!(run_files("d/main.rs", &ok), []);
    // the error is reported in the module's file (file 2: util.rs)
    let bad = [("main.rs", "mod a; mod util;\nfn main() {}"), ("a.rs", ""), ("util.rs", "pub fn f() -> u32 { \"no\" }")];
    assert_eq!(run_files("main.rs", &bad), [(String::from("E0308"), 2)]);
    let missing = [("main.rs", "mod nope;\nfn main() {}")];
    assert_eq!(run_files("main.rs", &missing), [(String::from("E0583"), 0)]);
}

#[test]
fn use_self_in_enum_list() {
    let src = "mod a { pub enum Opt<T> { No, Yes(T) } }\nmod b { use super::a::Opt::{self, No, Yes}; pub fn g(x: Opt<u32>) -> u32 { match x { No => 0, Yes(v) => v } } }\nfn main() { let _ = b::g(a::Opt::Yes(2)); }";
    assert_eq!(codes(src), Vec::<String>::new());
}

/// Hello's analysis time with std-lite embedded, and std-lite's share
/// (parse only, then parse + collect without user items). Run with
/// RSC_MEASURE=1 cargo test --release -- --ignored std_cost --nocapture.
#[test]
#[ignore]
fn std_cost() {
    if std::env::var("RSC_MEASURE").is_err() {
        return;
    }
    let hello = "fn main() {\n    println!(\"Hello, world!\");\n}\n";
    let n = 500;
    let time = |f: &mut dyn FnMut()| {
        f();
        let t = std::time::Instant::now();
        for _ in 0..n {
            f();
        }
        t.elapsed().as_secs_f64() * 1e3 / n as f64
    };
    let total = time(&mut || {
        let (c, _) = run(hello);
        assert!(c.is_some());
    });
    let parse = time(&mut || {
        let mut sy = Interner::new();
        let mut ast = crate::syntax::ast::Ast::new();
        let mut d = Vec::new();
        for (i, (_, text)) in stdsrc::STD_FILES.iter().enumerate() {
            crate::syntax::parse_items(text.to_vec(), FileId(i as u32 + 1), Edition::E2021, &mut ast, &mut sy, &mut d);
        }
    });
    // the phases: parse (crate + std), collect, the rest
    static T: std::sync::Mutex<Vec<std::time::Instant>> = std::sync::Mutex::new(Vec::new());
    fn probe(p: Phase) {
        if matches!(p, Phase::Parsed | Phase::Collected) {
            T.lock().unwrap().push(std::time::Instant::now());
        }
    }
    let (mut tp, mut tc, mut tr) = (0.0, 0.0, 0.0);
    for _ in 0..n {
        T.lock().unwrap().clear();
        let mut o = opts();
        o.probe = Some(probe);
        let t0 = std::time::Instant::now();
        let mut diags = Vec::new();
        analyze("t.rs", hello.as_bytes().to_vec(), o, &mut diags, &mut Collect::default());
        let t3 = std::time::Instant::now();
        let v = T.lock().unwrap().clone();
        tp += (v[0] - t0).as_secs_f64();
        tc += (v[1] - v[0]).as_secs_f64();
        tr += (t3 - v[1]).as_secs_f64();
    }
    let k = 1e3 / n as f64;
    std::println!("phases: parse {:.3} ms, collect {:.3} ms, bodies and the rest {:.3} ms", tp * k, tc * k, tr * k);
    let lines: usize = stdsrc::STD_FILES.iter().map(|f| f.1.iter().filter(|&&b| b == b'\n').count()).sum();
    std::println!("hello analysis {:.3} ms; std-lite parse {:.3} ms ({} lines)", total, parse, lines);
}

#[test]
fn std_files_listed() {
    // every rsc/std/*.rs is embedded (std/host/ is not)
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("std");
    let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let n = e.ok()?.file_name().into_string().ok()?;
            n.strip_suffix(".rs").map(String::from)
        })
        .collect();
    on_disk.sort();
    let listed: Vec<String> = stdsrc::STD_FILES.iter().map(|f| String::from(f.0)).collect();
    assert_eq!(listed, on_disk, "src/sema/stdsrc.rs's STD_FILES and rsc/std/*.rs differ");
}

#[test]
fn vec_macro_and_lazy_std() {
    // `vec!` is with_capacity plus pushes; the std-lite bodies it uses
    // (and only those) are built
    let t = ir("fn main() {
    let v = vec![1u8, 2, 3];
    let w: Vec<u32> = vec![7; 4];
    let e: Vec<i32> = vec![];
    println!(\"{} {} {}\", v.len(), w.len(), e.len());
}");
    for f in ["fn rs.std.vec.Vec.with_capacity.inst", "fn rs.std.vec.Vec.push.inst", "fn rs.std.vec.Vec.len.inst"] {
        assert!(t.contains(f), "no {f} in:\n{t}");
    }
    assert!(!t.contains("fn rs.std.vec.Vec.pop"), "an unused std fn was built:\n{t}");
    // String is Clone (std-lite's impl); a type that isn't, an error
    assert_eq!(codes("fn main() { let s = vec![String::new(); 3]; }"), Vec::<String>::new());
    assert_eq!(codes("struct N; fn main() { let s = vec![N; 3]; }"), ["E0277"]);
    assert_eq!(codes("fn main() { let v: Vec<u8> = vec![1u16]; }"), ["E0308"]);
}

#[test]
fn ptr_write_drops_nothing() {
    // ptr_write is a plain store: Vec's push into uninitialized capacity,
    // and insert's shifts over slots already read out, drop nothing
    let t = ir("struct N(i32);
impl Drop for N { fn drop(&mut self) { println!(\"drop {}\", self.0); } }
fn main() { let mut v = Vec::new(); v.push(N(1)); v.insert(0, N(2)); }");
    for f in ["fn rs.std.vec.Vec.push.inst(", "fn rs.std.vec.Vec.insert.inst("] {
        let at = t.find(f).unwrap_or_else(|| panic!("no {f} in:\n{t}"));
        let body = &t[at..at + t[at..].find("\n}\n").unwrap()];
        // (the moved-from param's scope-end drop goes at elaboration)
        assert!(!body.contains("drop((*"), "a drop through a pointer in {f}:\n{body}");
        assert!(body.contains(") = move _"), "no store in {f}:\n{body}");
    }
}

#[test]
fn std_refs_have_bodies() {
    // Over the std_* corpus: a concrete body makes no generic call, every
    // fn it calls or takes the address of (not extern) has a body, so
    // codegen's "no body" never fires; and no intrinsic is ever referenced
    // (the builder lowers them in place)
    use crate::ir::{Callee, ConstKind, Operand, Rvalue, StmtKind, TermKind};
    let progs: Vec<_> = corpus(&["M5"]).into_iter().filter(|(n, _)| n.starts_with("std_")).collect();
    assert!(progs.len() >= 20, "the std_* corpus has {} programs", progs.len());
    for (name, src) in progs.iter() {
        let (c, d) = run(src);
        let c = c.unwrap_or_else(|| panic!("{name}:\n{}", show(&d)));
        let have: std::collections::BTreeSet<FnId> = c.bodies.iter().map(|b| b.func).collect();
        let mut refs: Vec<FnId> = Vec::new();
        let op = |o: &Operand, refs: &mut Vec<FnId>| {
            if let Operand::Const(k) = o {
                if let ConstKind::FnAddr(f) | ConstKind::GenericFnAddr(f, _) = k.kind {
                    refs.push(f);
                }
            }
        };
        // (a generic body's references are resolved per instance)
        for b in c.bodies.iter().filter(|b| c.tcx.func(b.func).generics == 0) {
            for bl in b.blocks.iter() {
                for s in bl.stmts.iter() {
                    if let StmtKind::Assign(_, rv) = &s.kind {
                        match rv {
                            Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => op(o, &mut refs),
                            Rvalue::Aggregate(_, os) => os.iter().for_each(|o| op(o, &mut refs)),
                            _ => {}
                        }
                    }
                }
                if let TermKind::Call { func, args, .. } = &bl.term.kind {
                    // (codegen's "a generic call reached codegen")
                    assert!(!matches!(func, Callee::Generic(..) | Callee::Trait(..)), "{name}: a generic call in {}", c.tcx.func(b.func).symbol);
                    if let Callee::Fn(f) = func {
                        refs.push(*f);
                    }
                    args.iter().for_each(|o| op(o, &mut refs));
                }
            }
        }
        for f in refs {
            let fd = c.tcx.func(f);
            assert!(!fd.symbol.contains(".intrinsics."), "{name}: a reference to intrinsic {}", fd.symbol);
            if fd.kind != crate::ty::FnKind::Extern {
                assert!(have.contains(&f), "{name}: {} is referenced and has no body", fd.symbol);
            }
        }
    }
}

/// A method on an integer or float literal's type through a trait in
/// scope with an impl that may apply (docs/rsc-m5-format.md gap C): a
/// blanket one (`5.show()`, then i32), or the one impl for an integer type,
/// which makes the literal that type; two such impls: i32, E0277.
#[test]
fn literal_receiver_methods() {
    let pre = "use std::fmt::Display;\ntrait Show { fn show(&self) -> u8; }\nimpl<T: Display> Show for T { fn show(&self) -> u8 { 1 } }\ntrait Bits { fn bits(&self) -> u32; }\nimpl Bits for u8 { fn bits(&self) -> u32 { 8 } }\n";
    let t = ir(&std::format!("{pre}fn main() {{ let x = 5; let _ = x.show(); let _ = 2.5.show(); let y = 7; let _ = y.bits(); }}"));
    let at = t.find("fn rs.main(").unwrap();
    let m = &t[at..at + t[at..].find("\n}\n").unwrap()];
    assert_eq!(m.matches("rs.impl.Show.show.inst").count(), 2, "{m}");
    assert!(m.contains("rs.impl.Bits.bits(") && m.contains(": u8; // y"), "{m}");
    let two = "impl Bits for u16 { fn bits(&self) -> u32 { 16 } }\nfn main() { let z = 5; let _ = z.bits(); }";
    assert_eq!(codes(&std::format!("{pre}{two}")), ["E0277"]);
}

/// `format!`: a String, built by std's String::new and written through an
/// `rs_string_sink` (rs_string_sink_init, then the pieces on the sink, one
/// pointer for all), then moved out; no format string is an error.
#[test]
fn format_macro() {
    let t = ir("fn main() { let n = 1; let s = format!(\"a{}b{:x}\", n, 255); let _ = s; }");
    let at = t.find("fn rs.main(").unwrap();
    let m = &t[at..at + t[at..].find("\n}\n").unwrap()];
    for x in ["= rs.std.string.String.new()", "rs_string_sink_init(move _", "rs_fmt_i32(copy _", "rs_write(copy _"] {
        assert!(m.contains(x), "{x}:\n{m}");
    }
    assert_eq!(codes("fn main() { let _ = format!(); }"), ["-"]);
    assert_eq!(codes("fn main() { let _: i32 = format!(\"x\"); }"), ["E0308"]);
}

/// `write!`/`writeln!` into a String (`String` or `&mut String`):
/// format!'s sink over the String's place, then `Ok(())` (`s` marked used
/// mutably, for borrowck's E0596).
#[test]
fn write_string() {
    let t = ir("use std::fmt::Write;\nfn f(o: &mut String) { let _ = writeln!(o, \"{}\", 1); }\nfn main() { let mut s = String::new(); let _ = write!(s, \"a\"); f(&mut s); }");
    for name in ["fn rs.main(", "fn rs.f("] {
        let at = t.find(name).unwrap();
        let m = &t[at..at + t[at..].find("\n}\n").unwrap()];
        assert!(m.contains("rs_string_sink_init(move _") && m.contains("rs_write(copy _"), "{name}:\n{m}");
    }
    let w = "use std::fmt::Write;\n";
    // std::fmt::Write is a trait (stdsrc::FMT): write_str required,
    // write_char provided
    assert_eq!(codes("use std::fmt::Write;\nstruct C;\nimpl Write for C { fn write_str(&mut self, _s: &str) -> std::fmt::Result { Ok(()) } }\nfn main() { let _ = C.write_char('x'); }"), [] as [&str; 0]);
    assert_eq!(codes("use std::fmt::Write;\nstruct C;\nimpl Write for C {}\nfn main() {}"), ["E0046"]);
    // String's impl (std/fmt.rs), by path, by method and through a bound
    let by_path = "fn g<W: std::fmt::Write>(w: &mut W) -> std::fmt::Result { w.write_str(\"x\") }\nfn main() { let mut s = String::new(); let _ = std::fmt::Write::write_str(&mut s, \"a\"); let _ = std::fmt::Write::write_char(&mut s, 'b'); let _ = g(&mut s); }";
    assert_eq!(codes(by_path), [] as [&str; 0]);
    assert_eq!(codes(&std::format!("{w}fn main() {{ let mut s = String::new(); let _ = s.write_str(\"a\"); let _ = s.write_char('é'); }}")), [] as [&str; 0]);
    // (known divergence: no `Write` in scope is accepted, rustc's E0599)
    assert_eq!(codes("fn main() { let mut s = String::new(); let _ = write!(s, \"x\"); }"), [] as [&str; 0]);
    assert_eq!(codes(&std::format!("{w}fn main() {{ let mut n = 1; let _ = write!(n, \"x\"); }}")), ["-"]);
}

/// Operator overloading: `a + b`, `-a` on an ADT are its std::ops impl's
/// calls by value, `a += b` the `*Assign` one on a two-phase `&mut a`; in a
/// generic body the trait's method (resolved per instance); a scalar's
/// operator stays built in; no impl is E0369 (E0600 unary); with one impl
/// the right operand is coerced to its Rhs (`s + &t`: `&String` to `&str`).
#[test]
fn ops_overload() {
    let t = ir("use std::ops::{Add, AddAssign, Neg};
#[derive(Clone, Copy)]
struct V(i32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0) } }
impl AddAssign for V { fn add_assign(&mut self, o: V) { self.0 += o.0; } }
impl Neg for V { type Output = V; fn neg(self) -> V { V(-self.0) } }
fn g<T: Add<Output = T>>(a: T, b: T) -> T { a + b }
fn main() { let a = V(1); let mut b = -(a + a); b += a; let _ = g(a, b); let _ = 1 + 2; }");
    let body = |name: &str| -> String {
        let at = t.find(name).unwrap_or_else(|| panic!("no {name} in:\n{t}"));
        String::from(&t[at..at + t[at..].find("\n}\n").unwrap()])
    };
    let m = body("fn rs.main(");
    for x in ["= rs.V.Add.add(copy _1, copy _1)", "rs.V.Neg.neg(", "= &two-phase mut _2;", "rs.V.AddAssign.add_assign(move _", "CheckedAdd(const 1_i32, const 2_i32)"] {
        assert!(m.contains(x), "{x}:\n{m}");
    }
    assert!(body("fn rs.g(").contains("trait rs.std.ops.Add.add::<T0, T0, T0>(move _1, move _2)"), "{t}");
    let v = "use std::ops::Add;\nstruct V;\nstruct W;\nimpl Add for V { type Output = V; fn add(self, o: V) -> V { o } }\n";
    // one impl: the right operand is coerced to its Rhs (E0308, as rustc's)
    assert_eq!(codes(&std::format!("{v}fn main() {{ let _ = V + W; }}")), ["E0308"]);
    let s = "struct S;\nimpl Add<&str> for S { type Output = S; fn add(self, _o: &str) -> S { self } }\n";
    assert_eq!(codes(&std::format!("{v}{s}fn main() {{ let t = String::new(); let _ = S + &t; let _ = S + \"x\"; }}")), [] as [&str; 0]);
    assert_eq!(codes(&std::format!("{v}fn main() {{ let _ = W - W; let mut w = W; w *= W; }}")), ["E0369", "E0369"]);
    // two bounds of one operator trait: the operand's type picks (gap E)
    assert_eq!(codes(&std::format!("{v}fn f<T: Add<i32, Output = T> + Add<T, Output = T>>(a: T, b: T) -> T {{ a + b + 1 }}\nimpl Add<i32> for V {{ type Output = V; fn add(self, _o: i32) -> V {{ self }} }}\nfn main() {{ let _ = f(V, V); }}")), [] as [&str; 0]);
    assert_eq!(codes(&std::format!("{v}fn main() {{ let _ = -V; let _ = !W; }}")), ["E0600", "E0600"]);
}

/// A guard is lowered once, not once per literal case of the arms after
/// it (fuzz rsc-bloat-match-guard-dup): the rows from the first that
/// doesn't test the switch's place are compiled where the earlier ones
/// fail (with a catch-all among them, so no exhaustiveness error can come
/// from them); without one, each case keeps its copy.
#[test]
fn match_guard_once() {
    let src = |tail: &str| std::format!("fn g(x: i8) -> bool {{ x > 3 }}
fn late(x: i8) -> u64 {{
    match x {{ 1 => 1, p if g(p) => 2, 9 | 10 | 11 | 12 => 4, {tail} }}
}}
fn main() {{ late(5); }}");
    let calls = |t: &str| {
        let at = t.find("fn rs.late(").unwrap_or_else(|| panic!("no late in:\n{t}"));
        let f = &t[at..at + t[at..].find("\n}\n").unwrap()];
        f.matches("rs.g(").count()
    };
    assert_eq!(calls(&ir(&src("_ => 3"))), 1);
    // `i8::MIN..=0 | 2..=8 | 13..` with no catch-all: the guard's copies
    // stay (the tail's tree must know what `1` matched)
    assert!(calls(&ir(&src("i8::MIN..=0 => 5, 2..=8 => 6, 13.. => 7"))) > 1);
}

/// rustc's tests/ui/pattern/complexity_limit.rs, without its unstable
/// limit attribute (stable rustc then runs for minutes): 30 independent
/// bool fields. rsc stops at its own limit with rustc's message.
#[test]
fn pattern_complexity_limit() {
    let mut src = String::from("struct S {");
    for i in 0..30 {
        src.push_str(&format!(" f{:02}: bool,", i));
    }
    src.push_str(" }\nfn f(s: S) {\n    match s {\n");
    for v in ["true", "false"] {
        for i in 0..30 {
            src.push_str(&format!("        S {{ f{:02}: {}, .. }} => {{}}\n", i, v));
        }
    }
    src.push_str("    }\n}\nfn main() {}\n");
    let (_, d) = run(&src);
    let msgs: Vec<&str> = d.iter().map(|x| x.msg.as_str()).collect();
    assert_eq!(msgs, ["reached pattern complexity limit"], "{}", show(&d));
    assert_eq!(d[0].code, None);
}

#[test]
fn const_generic_struct_errors() {
    // a generic literal in a const takes its arguments from the declared
    // type; a field of another type is still E0308
    let pair = "struct Pair<T> { a: T, b: T }\n";
    assert_eq!(codes(&std::format!("{pair}const C: Pair<u8> = Pair {{ a: 1u16, b: 2 }};\nfn main() {{ let _ = C.a; }}")), ["E0308"]);
    assert_eq!(codes(&std::format!("{pair}const C: Option<Pair<u8>> = Some(Pair {{ a: 1, b: 2u32 }});\nfn main() {{ let _ = C; }}")), ["E0308"]);
    assert_eq!(codes(&std::format!("{pair}const C: Pair<u8> = Pair {{ a: 1, b: 2 }};\nfn main() {{ let x: u8 = C.a + C.b; let _ = x; }}")), Vec::<String>::new());
}

#[test]
fn trait_path_call_selects_impl() {
    // `Ext::sw(self, ..)`: Self comes from the argument, then the trait's
    // own argument from the one impl (or where-clause bound) for that Self
    let ok = "trait Ext<T> { fn sw(&mut self, a: usize, b: usize); fn rev(&mut self); }
impl<T> Ext<T> for [T] {
    fn sw(&mut self, a: usize, b: usize) { let _ = (a, b); }
    fn rev(&mut self) { let n = self.len(); for i in 0..n / 2 { Ext::sw(self, i, n - 1 - i); } }
}
trait Get<A> { fn get(&self) -> A; }
struct S;
impl Get<u8> for S { fn get(&self) -> u8 { 7 } }
fn via<X: Get<u16>>(x: &X) -> u16 { Get::get(x) }
fn main() { let mut a = [1, 2, 3]; a.rev(); let v: u8 = Get::get(&S); let _ = v; let _ = via::<S2>; }
struct S2;
impl Get<u16> for S2 { fn get(&self) -> u16 { 9 } }";
    assert_eq!(codes(ok), Vec::<String>::new(), "{}", show(&run(ok).1));
    // two impls for one Self: still ambiguous
    let amb = "trait Get<A> { fn get(&self) -> A; }
struct S;
impl Get<u8> for S { fn get(&self) -> u8 { 7 } }
impl Get<u16> for S { fn get(&self) -> u16 { 8 } }
fn main() { let _ = Get::get(&S); }";
    assert_eq!(codes(amb), ["E0282"]);
}

#[test]
fn rustc_import_crashes() {
    // (G's rustc import; both were invalid IR in the debug build)
    // a tuple ctor as a fn value (G48: its synthesized fn); of a type with
    // lifetimes, not supported (not an empty aggregate)
    let (_, d) = run("struct S<T>(T);\nfn main() { let c = 66; let f = S; let _ = f(&c); }");
    assert!(!d.iter().any(|x| x.level == crate::diag::Level::Error), "{}", show(&d));
    let (_, d) = run("struct S<'a>(&'a u8);\nfn main() { let c = 66; let f = S; let _ = f(&c); }");
    assert!(d.iter().any(|x| x.msg.contains("a constructor of a type with lifetimes used as a function value")), "{}", show(&d));
    // a compound assignment through a generic struct's `&mut [T]` field
    let ok = "struct MutSlice<'a, T: 'a> { data: &'a mut [T] }
fn main() { let mut data = [1, 2, 3]; let slice = MutSlice { data: &mut data }; slice.data[0] += 4; println!(\"{}\", slice.data[0]); }";
    assert_eq!(codes(ok), Vec::<String>::new(), "{}", show(&run(ok).1));
}

#[test]
fn ascribe_paths_and_casts() {
    // lifetimes written in a cast, a pattern path and a UFCS path reach
    // borrowck as Ascribe (rustc's AscribeUserType), as `let` annotations do
    let n = |src: &str| ir(src).matches("Ascribe(").count();
    let foo = "struct Foo<'a> { field: &'a u32 }\n";
    assert_eq!(n("fn main() { let x = 1u32; let y: &u32 = (&x) as &'static u32; let _ = y; }"), 1);
    assert_eq!(n(&std::format!("{foo}fn main() {{ let y = 2; let f = Foo {{ field: &y }}; let Foo::<'static> {{ field: _z }} = f; }}")), 1);
    assert_eq!(n(&std::format!("{foo}fn main() {{ let y = 2; let f = Foo {{ field: &y }}; match f {{ Foo::<'static> {{ field: _z }} => {{}} }} }}")), 1);
    assert_eq!(n(&std::format!("{foo}impl<'a> Foo<'a> {{ fn new(x: &'a u32) -> Self {{ Foo {{ field: x }} }} }}\nfn g<'a>(x: &'a u32) -> Foo<'a> {{ Foo::<'a>::new(x) }}\nfn main() {{}}")), 1);
    // nothing named: none
    assert_eq!(n(&std::format!("{foo}fn main() {{ let y = 2; let f = Foo {{ field: &y }}; let Foo {{ field: _z }} = f; let _ = 1u8 as u32; }}")), 0);
}

#[test]
fn clone_trait() {
    // Clone is std::clone's trait, in the prelude: compiler-known for Copy
    // types, tuples, arrays and derived ADTs; user impls, generic ones too
    assert_eq!(codes("struct N; fn main() { let n = N; let _m = n.clone(); }"), ["E0599"]);
    assert_eq!(codes("struct N; fn g<T: Clone>(x: &T) -> T { x.clone() } fn main() { let _ = g(&N); }"), ["E0277"]);
    assert_eq!(codes("struct N; fn main() { let _v = vec![N; 2]; }"), ["E0277"]);
    assert_eq!(codes("#[derive(Clone)] struct P<T>(T); struct N; fn main() { let p = P(N); let _q = p.clone(); }"), ["E0599"]);
    let ok = "struct W<T> { v: T }
impl<T: Clone> Clone for W<T> { fn clone(&self) -> W<T> { W { v: self.v.clone() } } }
#[derive(Clone)] struct D { w: W<u8>, t: (u8, char) }
fn main() { let x = 5; let _y = x.clone(); let d = D { w: W { v: 1 }, t: (2, 'c') }; let e = d.clone(); let _ = e.w.v;
  let _a = [d.clone(), e]; let _v = vec![W { v: 2u16 }; 3]; let _c = std::clone::Clone::clone(&3u8); }";
    assert_eq!(codes(ok), Vec::<String>::new(), "{}", show(&run(ok).1));
}

#[test]
fn eq_traits_errors() {
    // derive's requirements are checked where the type is defined
    assert_eq!(codes("#[derive(PartialEq, Eq)] struct S { x: f32 } fn main() {}"), ["E0277"]);
    assert_eq!(codes("struct N; #[derive(PartialEq)] struct S { n: N } fn main() {}"), ["E0369"]);
    assert_eq!(codes("struct N; #[derive(Clone)] enum E { A(N) } fn main() {}"), ["E0277"]);
    assert!(codes("#[derive(PartialEq, Eq, Clone)] struct P<T> { a: T, b: (T, u8), c: [T; 2] } fn main() {}").is_empty());
    // `==` needs PartialEq; Eq is never implemented for floats
    assert_eq!(codes("struct S; fn main() { let _ = S == S; }"), ["E0369"]);
    assert_eq!(codes("fn f<T: Eq>(_: T) {} fn main() { f(1.0f64); }"), ["E0277"]);
    assert_eq!(codes("fn f<T>(a: T, b: T) -> bool { a == b } fn main() {}"), ["E0369"]);
    assert!(codes("fn f<T: PartialEq>(a: T, b: T) -> bool { a == b } fn main() { f((1u8, 2.5f32), (1, 2.5)); }").is_empty());
    // cross-type: `PartialEq<Rhs>` with Rhs other than Self
    let cross = "struct M(u32); struct F(u32);
impl PartialEq<F> for M { fn eq(&self, o: &F) -> bool { self.0 == o.0 * 3 } }
fn main() { let _ = M(3) == F(1); ";
    assert!(codes(&[cross, "}"].concat()).is_empty());
    assert_eq!(codes(&[cross, "let _ = F(1) == M(3); }"].concat()), ["E0369"]);
    assert_eq!(codes("#[derive(PartialEq)] struct F(u32); struct M(u32); fn main() { let _ = F(1) == M(3); }"), ["E0308"]);
}

/// `/` and `%` by a constant: a nonzero divisor has no zero check, and a
/// signed one other than -1 no overflow check; -1 and a variable divisor
/// keep theirs.
#[test]
fn div_const_checks() {
    let fn_ir = |t: &str, name: &str| -> String {
        let start = t.find(&cat(&["fn rs.", name, "("])).unwrap_or_else(|| panic!("no {} in:\n{}", name, t));
        let rest = &t[start..];
        String::from(&rest[..rest.find("\n}\n").map_or(rest.len(), |e| e + 3)])
    };
    let t = ir("fn half(x: i32) -> i32 { x / 2 }
fn rem2(x: i32) -> i32 { x % 2 }
fn uhalf(x: u32) -> u32 { x / 2 + x % 2 }
fn neg(x: i32) -> i32 { x / -1 }
fn var(x: i32, y: i32) -> i32 { x / y }
fn uvar(x: u8, y: u8) -> u8 { x % y }
fn main() { let _ = half(1) + rem2(1) + neg(1) + var(1, 1); let _ = uhalf(1); let _ = uvar(1, 1); }");
    for f in ["half", "rem2", "uhalf"] {
        let b = fn_ir(&t, f);
        assert!(!["DivByZero", "RemByZero", "Overflow(Div)", "Overflow(Rem)"].iter().any(|k| b.contains(k)), "{}:\n{}", f, b);
    }
    let b = fn_ir(&t, "neg");
    assert!(b.contains("Overflow(Div)") && !b.contains("DivByZero"), "neg:\n{}", b);
    let b = fn_ir(&t, "var");
    assert!(b.contains("Overflow(Div)") && b.contains("DivByZero"), "var:\n{}", b);
    let b = fn_ir(&t, "uvar");
    assert!(b.contains("RemByZero") && !b.contains("Overflow(Rem)"), "uvar:\n{}", b);
}

#[test]
fn statics_are_places() {
    // a use is `*_t`, `_t` the static's data address (DataDef::Static)
    let t = ir("struct B { a: u32, s: &'static str }
static X: B = B { a: 5, s: \"hi\" };
enum E { P { w: u8 }, Q(u16) }
static Y: E = E::P { w: 3 };
static Z: E = E::Q(9);
fn main() { let r: &'static u32 = &X.a; let _ = *r + X.a; let _ = &Y; let _ = &Z; }");
    assert!(t.contains("_2 = const &static B = (0x5, \"hi\");\n        _1 = &(*_2).0;"), "{t}");
    let (c, d) = run("struct B { a: u32, s: &'static str }
static X: B = B { a: 5, s: \"hi\" };
enum E { P { w: u8 }, Q(u16) }
static Y: E = E::P { w: 3 };
static Z: E = E::Q(9);
static UNUSED: u8 = 1;
fn main() { let _ = &X.a; let _ = &Y; let _ = &Z; }");
    let c = c.unwrap_or_else(|| panic!("{}", show(&d)));
    use crate::ty::{DataDef, DataVal};
    let vals: Vec<&DataVal> = c.tcx.data.iter().filter_map(|x| match x { DataDef::Static { val, .. } => Some(val), _ => None }).collect();
    assert_eq!(vals.len(), 3, "{vals:?}");
    assert!(matches!(vals[0], DataVal::Agg(v) if v[0] == DataVal::Int(5) && matches!(v[1], DataVal::Str(_))), "{vals:?}");
    assert_eq!(*vals[1], DataVal::Variant(0, alloc::vec![DataVal::Int(3)]));
    assert_eq!(*vals[2], DataVal::Variant(1, alloc::vec![DataVal::Int(9)]));
    // statics are evaluated used or not; not patterns; not assignable
    assert_eq!(codes("static U: u8 = 255 + 1; fn main() {}"), ["E0080"]);
    // a constant's literal out of range is rustc's overflowing_literals
    // (an error with no code), not E0080; one past the maximum under `-`
    for (src, want) in [
        ("const C: u8 = 256; fn main() {}", &["-"][..]),
        ("static S: i8 = 128; fn main() {}", &["-"]),
        ("const C: i8 = -128; const D: i8 = -(127); const E: u8 = 255; fn main() {}", &[]),
        ("const C: i8 = -129; fn main() {}", &["-"]),
        ("fn main() { const C: u16 = 65536; }", &["-"]),
    ] {
        let (_, d) = run(src);
        assert_eq!(d.iter().map(|d| d.code.unwrap_or("-")).collect::<Vec<_>>(), want, "{src}\n{}", show(&d));
        assert!(d.iter().all(|d| d.msg.starts_with("literal out of range for `")), "{src}\n{}", show(&d));
    }
    // `#![allow(overflowing_literals)]`: accepted, the literal wraps
    let (c, d) = run("#![allow(overflowing_literals)]\nstatic S: u8 = 256 + 7; static T: i8 = 200; fn main() { let _x: u8 = 300; let _ = &S; let _ = &T; }");
    assert!(d.is_empty(), "{}", show(&d));
    let c = c.unwrap();
    let vals: Vec<&DataVal> = c.tcx.data.iter().filter_map(|x| match x { DataDef::Static { val, .. } => Some(val), _ => None }).collect();
    assert_eq!(vals, [&DataVal::Int(7), &DataVal::Int(crate::sema::consts::int_bits(-56, crate::ty::IntTy::I8))]);
    assert_eq!(codes("static S: u8 = 1; fn main() { match 1u8 { S => {} _ => {} } }"), ["E0530"]);
}

#[test]
fn ufcs_trait_args_inferred() {
    // fuzz bug 11: Rhs is a variable; the one impl that may apply (here the
    // compiler-known `PartialEq<Option<u8>>`) fixes it
    let ok = "fn main() {
    let a: Option<u8> = Some(1);
    let r: Result<i64, u8> = Ok(2);
    let _ = (PartialEq::eq(&a, &None), PartialEq::ne(&r, &Ok(2)));
    let _ = <Option<u8> as PartialEq>::eq(&a, &None);
    let _ = <u8>::clone(&3);
}";
    assert_eq!(codes(ok), Vec::<String>::new(), "{}", show(&run(ok).1));
    assert_eq!(codes("fn main() { let _ = <u8 as PartialEq>::nope(&1, &2); }"), ["E0576"]);
}

/// A field of a UFCS Deref/Index call's result (H's report): its base is
/// `&?Target` until the pending projection is selected, as a method
/// receiver's is.
#[test]
fn ufcs_projection_field() {
    let ok = "use std::ops::{Deref, Index};
#[derive(Clone)]
struct P { x: i32, y: i32 }
struct W<T> { i: T }
impl<T> Deref for W<T> { type Target = T; fn deref(&self) -> &T { &self.i } }
struct Row { ps: Vec<P> }
impl Index<usize> for Row { type Output = P; fn index(&self, k: usize) -> &P { &self.ps[k] } }
fn main() {
    let w = W { i: P { x: 1, y: 2 } };
    let r = Row { ps: Vec::new() };
    let _ = (Deref::deref(&w).x, <W<P> as Deref>::deref(&w).y, Index::index(&r, 1).x, Index::index(&r, 0).clone().y);
}";
    assert_eq!(codes(ok), Vec::<String>::new(), "{}", show(&run(ok).1));
}

/// Fuzz bug 15: a call's arguments that read through a deref (`w[0]`,
/// Index's reference) are copied to a temporary first, as rustc's
/// as_operand does, so the shared loan ends before the call activates the
/// receiver's two-phase `&mut` (else a false E0502).
#[test]
fn call_args_through_deref_in_temps() {
    let t = ir("fn add(v: &mut Vec<u32>, a: u32) { v.push(a); }
fn main() { let mut w: Vec<u32> = Vec::new(); w.push(7); w.push(w[0]); w.insert(0, w[1]); let r = &mut w; add(r, 3); }");
    let calls: Vec<&str> = t.lines().filter(|l| l.contains(".push.inst(") || l.contains(".insert.inst(")).collect();
    assert!(calls.len() >= 3, "{t}");
    for c in calls {
        let args = &c[c.find('(').unwrap()..];
        assert!(!args.contains("(*"), "a deref place passed as an argument: {c}\n{t}");
    }
}

/// Bug 18: with a user PartialEq, an array's `==` compares the elements
/// by `ne` (rustc's `!any(x != y)`), through a tuple element too; a
/// tuple's `==` calls `eq`.
#[test]
fn eq_ne_choice() {
    let t = ir("struct P(i32);
impl PartialEq for P { fn eq(&self, o: &Self) -> bool { self.0 == o.0 } fn ne(&self, o: &Self) -> bool { self.0 != o.0 } }
fn main() { let a = [P(1)]; let _x = a == a; let b = [(P(1), 0)]; let _y = b == b; let t = (P(1), 0); let _z = t == t; }");
    let eq = |sig: &str| -> &str {
        t.split("\nfn ").find(|f| f.starts_with("rs.eq.") && f.contains(sig)).unwrap_or_else(|| panic!("no {sig} eq in:\n{t}"))
    };
    for arr in [eq("(_1: &[P; 1]"), eq("(_1: &[(P, i32); 1]")] {
        assert!(arr.contains("rs.P.PartialEq.ne(") && !arr.contains("PartialEq.eq("), "{arr}\n{t}");
    }
    let tup = eq("(_1: &(P, i32)");
    assert!(tup.contains("rs.P.PartialEq.eq(") && !tup.contains("PartialEq.ne("), "{tup}\n{t}");
}

/// Moves out of a Box's contents (M5 step 5b; rustc's built-in Box allows
/// them): `move (*_b)` on the Box place itself, and a `box_frees` entry
/// per T moved out of (whole or partly, through nested Boxes too), a
/// box_free instance in a concrete body and `box_free<T>` in a generic one.
/// Copy reads, borrows and ref bindings through a Box record none.
#[test]
fn box_moves() {
    let body = |t: &str, name: &str| -> String {
        let at = t.find(name).unwrap_or_else(|| panic!("no {name} in:\n{t}"));
        String::from(&t[at..at + t[at..].find("\n}\n").unwrap()])
    };
    let t = ir("struct A { x: String, n: u32 }
enum L { N(u32, Box<L>), E }
fn main() {
    let a: Box<A> = Box::new(A { x: String::new(), n: 3 });
    let _n = a.n;
    let _x = a.x;
    let b = Box::new(String::new());
    let _s = *b;
    let l = Box::new(L::N(1, Box::new(L::E)));
    match *l { L::N(_, next) => { let _ = next; } L::E => {} }
    let bb = Box::new(Box::new(String::new()));
    let _t = **bb;
}
fn take<T>(b: Box<T>) -> T { *b }");
    let m = body(&t, "fn rs.main(");
    assert!(m.contains("= move (*_") && !m.contains(".0)"), "{m}");
    for want in ["box_free A = rs.std.boxed.box_free.inst", "box_free String = ", "box_free L = ", "box_free Box<String> = "] {
        assert!(m.contains(want), "{want}: {m}");
    }
    assert_eq!(m.matches("box_free String = ").count(), 1, "{m}");
    let g = body(&t, "fn rs.take(");
    assert!(g.contains("box_free T0 = rs.std.boxed.box_free::<T0>;"), "{g}");
    let ok = "struct A { x: u32, s: String } fn main() { let a = Box::new(A { x: 1, s: String::new() });
let v = a.x + 1; let r = &a.s; let k = *Box::new(5u8); println!(\"{} {} {}\", v, r, k);
match *a { A { x, ref s } => { let _ = (x, s); } } }";
    assert_eq!(codes(ok), Vec::<String>::new(), "{}", show(&run(ok).1));
    assert!(!ir(ok).contains("box_free "), "{}", ir(ok));
}

#[test]
fn ord_traits_errors() {
    // derive's requirements, at the definition (rustc's codes and counts)
    assert_eq!(codes("#[derive(PartialEq)] struct N; #[derive(PartialEq, PartialOrd)] struct S { n: N } fn main() {}"), ["E0277"]);
    assert_eq!(codes("#[derive(PartialOrd)] struct S; fn main() {}"), ["E0277"]);
    assert_eq!(codes("#[derive(PartialEq, PartialOrd, Ord)] struct S; fn main() {}"), ["E0277"]);
    assert_eq!(codes("#[derive(PartialEq, Eq, Ord)] struct S; fn main() {}"), ["E0277"]);
    assert_eq!(codes("#[derive(PartialEq, Eq, PartialOrd, Ord)] struct S { x: f32 } fn main() {}"), ["E0277", "E0277"]);
    let (_, d) = run("#[derive(PartialOrd)] struct S; fn main() {}");
    assert_eq!(d[0].msg, "can't compare `S` with `S`");
    // `<` needs PartialOrd; floats aren't Ord
    assert_eq!(codes("struct S; fn main() { let _ = S < S; }"), ["E0369"]);
    assert_eq!(codes("fn f<T>(a: T, b: T) -> bool { a < b } fn main() {}"), ["E0369"]);
    assert_eq!(codes("fn main() { let _ = 1.0f32.cmp(&2.0); }"), ["E0599"]);
    assert_eq!(codes("fn f<T: Ord>(_: T) {} fn main() { f(1.5); }"), ["E0277"]);
    assert_eq!(codes("fn main() { let _ = 1u8 < 2u16; }"), ["E0308"]);
    // bounds, supertraits and the impl-less std fns
    let ok = "use std::cmp::{max, Ordering};
fn a<T: PartialOrd>(x: T, y: T) -> bool { x < y }
fn b<T: Ord>(x: T, y: T) -> T { if x <= y { x.max(y) } else { max(x, y) } }
fn c<T: Ord>(x: &T, y: &T) -> bool { x.cmp(y) == Ordering::Less && x.partial_cmp(y) == Some(Ordering::Less) }
fn main() { let _ = (a(1, 2), b('a', 'b'), c(&(1, 2), &(1, 3)), a(\"x\", \"y\")); }";
    assert_eq!(codes(ok), Vec::<String>::new(), "{}", show(&run(ok).1));
}

#[test]
fn param_bounds_filled() {
    // `T: 'a` as (n, a): n the parameter (the impl's first), a the
    // lifetime (impl's first, 1-based; 0 'static); sorted, deduped
    let (c, d) = run("struct S<'x, A>(&'x A);
impl<'x, A: 'x> S<'x, A> { fn m<'y, B: 'y + 'x>(&self, _: B, _: &'y u8) where A: 'static, B: 'y {} }
fn f<'a, 'b, T: 'b, U>(_: &'a T, _: &'b U) where U: 'static, T: 'a {}
fn g<T>(_: T) where for<'z> T: 'z {}
fn main() {}");
    let c = c.unwrap_or_else(|| panic!("{}", show(&d)));
    let pb = |name: &str| -> Vec<(u32, u32)> {
        let f = c.tcx.fns.iter().find(|f| f.symbol.ends_with(name)).unwrap_or_else(|| panic!("no {name}"));
        f.regions.as_ref().map(|r| r.param_bounds.clone()).unwrap_or_default()
    };
    assert_eq!(pb(".m"), [(0, 0), (0, 1), (1, 1), (1, 2)]);
    assert_eq!(pb(".f"), [(0, 1), (0, 2), (1, 0)]);
    assert_eq!(pb(".g"), [(0, 0)]);
}

#[test]
fn std_sources_squeezed() {
    // the embedded std keeps every line (line numbers), drops the spaces
    // that begin them and whole-line comments, and nothing else
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("std");
    for (name, got) in super::stdsrc::STD_FILES.iter() {
        let src = std::fs::read_to_string(dir.join(std::format!("{name}.rs"))).unwrap();
        let want: Vec<&str> = src.split('\n').map(|l| { let t = l.trim_start_matches(' '); if t.starts_with("//") { "" } else { t } }).collect();
        let got: Vec<&str> = core::str::from_utf8(got).unwrap().split('\n').collect();
        assert_eq!(got, want, "{name}");
        // squeezing would change a string literal spanning lines: none
        for (n, l) in src.lines().enumerate() {
            let code = if l.trim_start().starts_with("//") { "" } else { l };
            let (mut quotes, mut esc, mut chr) = (0, false, 0);
            for c in code.chars() {
                match c {
                    _ if esc => esc = false,
                    '\\' => esc = true,
                    '\'' if quotes % 2 == 0 => chr += 1,
                    '"' if chr % 2 == 0 => quotes += 1,
                    _ => {}
                }
            }
            assert!(quotes % 2 == 0 || code.contains("//"), "std/{name}.rs:{}: a string literal spanning lines", n + 1);
        }
    }
    let cmp = core::str::from_utf8(super::stdsrc::CMP).unwrap();
    assert!(cmp.contains("\nfn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;\n"), "{cmp}");
}

#[test]
fn assoc_deref_index_errors() {
    // associated types (as hidden trait parameters) and std::ops, with
    // rustc's codes
    let w = "use std::ops::{Deref, Index}; struct W(u8); impl Deref for W { type Target = u8; fn deref(&self) -> &u8 { &self.0 } }
struct G; impl Index<usize> for G { type Output = u8; fn index(&self, _: usize) -> &u8 { &0 } }";
    let with = |m: &str| std::format!("{w} fn main() {{ {m} }}");
    assert!(codes(&with("let w = W(1); let _ = *w + 1; let g = G; let _ = g[0];")).is_empty());
    // without DerefMut (IndexMut) a mutable use is through `deref`: borrowck's
    let bck = |src: &str| -> Vec<String> {
        let (c, d) = run(src);
        let c = c.unwrap_or_else(|| panic!("{}", show(&d)));
        let mut out = Vec::new();
        for b in c.bodies.iter() {
            for d in crate::borrowck::check_body(&c.tcx, b) {
                if d.level == crate::diag::Level::Error {
                    out.push(String::from(d.code.unwrap_or("-")));
                }
            }
        }
        out
    };
    assert_eq!(bck(&with("let mut w = W(1); *w = 2;")), ["E0594"]);
    assert_eq!(bck(&with("let mut g = G; let r = &mut g[0]; *r = 1;")), ["E0596"]);
    assert_eq!(codes(&with("let g = G; let _ = g[1u8];")), ["E0308"]);
    assert_eq!(codes("use std::ops::Deref; struct W; impl Deref for W { fn deref(&self) -> &u8 { &0 } } fn main() {}"), ["E0046"]);
    assert_eq!(codes("use std::ops::Deref; struct W; impl Deref for W { type Target = u8; type X = u8; fn deref(&self) -> &u8 { &0 } } fn main() {}"), ["E0437"]);
    assert_eq!(codes("fn f<T: Clone>(_: T::Missing) {} fn main() {}"), ["E0220"]);
    assert_eq!(codes("struct W; fn main() { let _ = *W; }"), ["E0614"]);
    // a bound's associated type is a parameter of the fn, not in a turbofish
    let ok = "use std::ops::Deref; struct W(u8); impl Deref for W { type Target = u8; fn deref(&self) -> &u8 { &self.0 } }
fn get<T: Deref<Target = u8>>(t: &T) -> u8 { **t } fn tgt<T: Deref>(t: &T) -> &T::Target { &**t }
fn main() { let _ = get::<W>(&W(1)) + *tgt(&W(2)); }";
    assert_eq!(codes(ok), Vec::<String>::new(), "{}", show(&run(ok).1));
}

#[test]
fn clone_of_copy_is_a_copy() {
    // `x.clone()` of a Copy type is a copy, here and in an instance of a
    // generic body; a non-Copy type's calls its rs.clone.N; and the
    // compiler-bound traits are in scope inside std-lite's own modules
    let t = ir("fn f<T: Clone>(x: &T) -> T { x.clone() }
#[derive(Clone)] struct S(u32);
fn main() { let x = 5u8; let _y = x.clone(); let _w = f(&7u16); let _s = f(&S(4)); }");
    let body = |name: &str| -> &str {
        let at = t.find(name).unwrap_or_else(|| panic!("no {name} in:\n{t}"));
        &t[at..at + t[at..].find("\n}\n").unwrap()]
    };
    assert!(!body("fn rs.main(").contains("rs.clone"), "{t}");
    assert!(!body("fn rs.f.inst(").contains("rs.clone"), "{t}");
    assert!(body("fn rs.f.inst.2(").contains("rs.clone."), "{t}");
}

/// Fuzz bug 12: a derived `PartialEq` (Rhs = Self) beside a user
/// `impl PartialEq<i32>`: the argument's type selects, for a method call
/// and an operator (an unsuffixed integer takes the i32 impl). Without an
/// impl for the right side: rustc's "can't compare" (E0277) with several
/// impls, E0308 against the Rhs with one, E0369 with none.
#[test]
fn cross_impl_selection() {
    let pre = "#[derive(PartialEq, PartialOrd)] struct S { a: i32 }
impl PartialEq<i32> for S { fn eq(&self, o: &i32) -> bool { self.a == *o } }
impl PartialOrd<i32> for S { fn partial_cmp(&self, o: &i32) -> Option<std::cmp::Ordering> { self.a.partial_cmp(o) } }
struct M(u8);
impl PartialEq<u8> for M { fn eq(&self, o: &u8) -> bool { self.0 == *o } }
struct N(u8);
";
    let t = ir(&cat(&[pre, "fn main() { let s = S { a: 1 }; let t = S { a: 2 }; let _ = (s.eq(&t), s.eq(&5), s == 0, s == t, s < 0, s.lt(&t), M(1) == 2); }"]));
    let at = t.find("fn rs.main(").unwrap();
    let main = &t[at..at + t[at..].find("\n}\n").unwrap()];
    assert_eq!(main.matches("rs.S.PartialEq.eq(").count(), 2, "{t}");
    assert!(main.contains("rs.eq."), "{t}");
    // `s < 0`, `s.lt(&t)`: PartialOrd::lt's default, at Rhs i32 and at S
    assert!(main.contains("PartialOrd.lt.inst(") && main.contains("PartialOrd.lt.inst.2(") && main.contains("rs.M.PartialEq.eq("), "{t}");
    assert!(t.contains("rs.S.PartialOrd.partial_cmp("), "{t}");
    for (e, code) in [("s == true", "E0277"), ("s < 1.5", "E0277"), ("s.eq(&true)", "E0277"), ("M(1) == M(1)", "E0308"), ("M(1) == 1u16", "E0308"), ("N(1) == N(1)", "E0369")] {
        let src = cat(&[pre, "fn main() { let s = S { a: 1 }; let _ = ", e, "; let _ = s.a; }"]);
        assert_eq!(codes(&src), [code], "{e}");
    }
}

/// Fuzz bug 13: Clone keeps the lifetimes. A reference's clone is a copy
/// (`&&'static str` gives the `&'static str`), and the generated clone of
/// a type with lifetimes is `fn(&'1 T<'a>) -> T<'a>`, not `T<'static>`
/// (a generic one's over references too: `Option<(&'static str, N)>`).
#[test]
fn clone_keeps_regions() {
    let src = "fn f(s: &&'static str) -> &'static str { s.clone() }
fn g(o: &Option<&'static str>) -> Option<&'static str> { o.clone() }
#[derive(Clone)] struct N(u8);
#[derive(Clone)] struct W<'a>(&'a str, N);
fn w<'a>(x: &W<'a>) -> W<'a> { x.clone() }
fn bad<'a>(x: &W<'a>) -> W<'static> { x.clone() }
#[derive(Clone)] struct P<T>(T, N);
fn h(o: &Option<(&'static str, N)>) -> Option<(&'static str, N)> { o.clone() }
fn p<'a>(o: &Option<P<&'a str>>) -> Option<P<&'a str>> { o.clone() }
fn main() { let _ = (f(&\"a\"), g(&None), w(&W(\"b\", N(1))), h(&None), p(&None)); }";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("{}", show(&d)));
    let mut bad = Vec::new();
    for b in c.bodies.iter().filter(|b| c.tcx.func(b.func).instance_of.is_none()) {
        if crate::borrowck::check_body(&c.tcx, b).iter().any(|d| d.level == crate::diag::Level::Error) {
            bad.push(c.tcx.func(b.func).symbol.clone());
        }
    }
    assert_eq!(bad, ["rs.bad"]);
}

/// A generic impl's supertrait at the impl's own type: `impl<T: Eq> Eq
/// for W<T>` finds `impl<T: PartialEq> PartialEq for W<T>` (matching
/// `W<T>` against itself binds the impl's `T`), as does `W<T> == W<T>` in
/// a generic body. Without the bound or the impl: E0277.
#[test]
fn generic_impl_supertraits() {
    let w = "struct W<T> { v: T }
impl<T: PartialEq> PartialEq for W<T> { fn eq(&self, o: &W<T>) -> bool { self.v == o.v } }
";
    let ok = cat(&[w, "impl<T: Eq> Eq for W<T> {}
fn f<T: Eq>(a: W<T>, b: W<T>) -> bool { a == b }
fn main() { let _ = f(W { v: 1u8 }, W { v: 2u8 }); }"]);
    assert_eq!(codes(&ok), Vec::<String>::new());
    assert_eq!(codes(&cat(&[w, "impl<T> Eq for W<T> {}\nfn main() {}"])), ["E0277"]);
    assert_eq!(codes("struct W<T> { v: T }\nimpl<T> Eq for W<T> {}\nfn main() {}"), ["E0277"]);
}

/// Default: `rs.default.N` builds a derived struct from its fields'
/// defaults (a scalar's zero inline, a field type's own rs.default.M or
/// user impl called) and an enum's `#[default]` variant; rustc's errors.
#[test]
fn default_trait() {
    let t = ir("#[derive(Default)] struct P { x: i32, o: Option<u8>, k: K, q: Q }
#[derive(Default)] enum E { A, #[default] B }
#[derive(Default)] struct Q(E);
struct K(u8);
impl Default for K { fn default() -> K { K(1) } }
fn f<T: Default>() -> T { T::default() }
fn main() { let p: P = Default::default(); let _: (u8, E) = f(); let _ = (p.x, p.o, p.k.0, p.q.0, E::A); }");
    let body = |name: &str| -> &str {
        let at = t.find(name).unwrap_or_else(|| panic!("no {name} in:\n{t}"));
        &t[at..at + t[at..].find("\n}\n").unwrap()]
    };
    let p = body("-> P {");
    assert!(p.contains("const 0_i32") && p.contains("None") && p.contains("rs.K.Default.default()") && p.contains("rs.default."), "{t}");
    assert!(body("-> E {").contains("E::B {}"), "{t}");
    let cases: [(&str, &[&str]); 7] = [
        ("fn g() -> [u8; 33] { Default::default() }", &["E0277"]),
        ("#[derive(Default)] enum E { A, B }", &["E0665"]),
        ("#[derive(Default)] enum E { #[default] A(u8), B }", &["-"]),
        ("#[derive(Default)] enum E { #[default] A, #[default] B }", &["-"]),
        ("struct N; #[derive(Default)] struct S { n: N }", &["E0277"]),
        ("struct N; fn g() -> N { Default::default() }", &["E0277"]),
        ("struct N; fn g() -> N { N::default() }", &["E0599"]),
    ];
    for (src, want) in cases {
        assert_eq!(codes(&cat(&[src, "\nfn main() {}"])), want, "{src}");
    }
}

/// From/Into at a partly known source (fuzzer bug 14): the one impl whose
/// header unifies is selected (not the reflexive `impl<T> From<T> for T`,
/// whose T can't be both), through the blanket Into's `U: From<T>`, before
/// the literal defaults (`Some(3)` is `Option<u8>`).
#[test]
fn from_into_partly_known() {
    let t = ir("struct S(Option<u8>);
impl From<Option<u8>> for S { fn from(o: Option<u8>) -> S { S(o) } }
struct R(Result<f64, &'static str>);
impl From<Result<f64, &'static str>> for R { fn from(r: Result<f64, &'static str>) -> R { R(r) } }
fn main() {
    let a: S = None.into();
    let b: R = Ok(1.5).into();
    let c = S::from(None);
    let d: S = Some(3).into();
    let e: S = From::from(None);
    let _ = (a.0, b.0, c.0, d.0, e.0);
}");
    assert!(t.contains("const 3_u8") && !t.contains("3_i32"), "{t}");
    // still an error when no impl's source unifies
    assert_eq!(codes("struct S(Option<u8>);
impl From<Option<u8>> for S { fn from(o: Option<u8>) -> S { S(o) } }
fn main() { let d: S = Some(\"x\").into(); let _ = d.0; }"), ["E0277"]);
}

/// Free and block-local consts are evaluated used or not, as rustc does
/// (statics already were); an associated const waits for a use, and so
/// does a form rsc can't evaluate (but in a static at the crate root).
#[test]
fn unused_consts_evaluated() {
    let cases: [(&str, &[&str]); 10] = [
        ("const C: i32 = \"no\";\nfn main() {}", &["E0308"]),
        ("const C: i32 = 1 / 0;\nfn main() {}", &["E0080"]),
        ("fn main() { const D: i32 = 1 / 0; }", &["E0080"]),
        ("fn main() { if true { const D: u8 = 1 % 0; } }", &["E0080"]),
        ("const C: i32 = 1;\nconst D: i32 = C + 1;\nfn main() {}", &[]),
        ("struct S;\nimpl S { const K: u8 = 1; }\nfn main() {}", &[]),
        // a form rsc can't evaluate is reported on a use only
        ("const C: i32 = { let y = 1; y };\nfn main() {}", &[]),
        ("fn main() { static A: &char = &'A'; }", &[]),
        // (a reference in a static: its own data, G58)
        ("static A: &char = &'A';\nfn main() {}", &[]),
        ("const N: usize = { let y = 1; y };\nfn main() { let _ = [0u8; N]; }", &["-"]),
    ];
    for (src, want) in cases {
        assert_eq!(codes(src), want, "{src}");
    }
}

/// From/Into: the lossless scalar conversions are a cast (`rs.from.N`),
/// `x.into()` the blanket impl's instance, a user From beside the
/// reflexive one isn't a conflict (`impl<T> From<T> for W<T>` neither),
/// and `?` converts the error; rustc's errors.
#[test]
fn from_into() {
    let t = ir("struct W<T>(T);
impl<T> From<T> for W<T> { fn from(t: T) -> W<T> { W(t) } }
struct E(u8);
impl From<u8> for E { fn from(c: u8) -> E { E(c) } }
fn f(r: Result<u8, u8>) -> Result<u8, E> { Ok(r?) }
fn main() { let a: u32 = 5u8.into(); let w: W<i8> = W::from(1i8); let _ = (a, w.0, u64::from('a'), f(Ok(1))); }");
    assert!(t.contains("as u32 (IntToInt)") && t.contains("Into.into.inst(") && t.contains("rs.E.From.from("), "{t}");
    let cases: [(&str, &str); 5] = [
        ("fn g() { let _x: u8 = 300u16.into(); }", "E0277"),
        ("fn g() { let _ = u32::from(5i8); }", "E0277"),
        ("struct M; impl From<M> for M { fn from(m: M) -> M { m } }", "E0119"),
        ("struct A; fn g() -> Result<u8, A> { let r: Result<u8, u16> = Ok(1); Ok(r?) }", "E0277"),
        ("fn g() { let x = 5u8; let _y = x.into(); }", "E0282"),
    ];
    for (src, want) in cases {
        assert_eq!(codes(&cat(&[src, "\nfn main() {}"])), [want], "{src}");
    }
}

/// H's reports: a comparison through PartialEq borrows its operands (`a
/// == W { .. }` twice: no E0382), and assert_eq!/assert_ne! compare as
/// `==` does (a user impl, another type on the right), each side Debug.
#[test]
fn cmp_operands_and_assert_eq() {
    let src = "#[derive(Debug)] struct W<T> { v: T }
impl<T: PartialEq> PartialEq for W<T> { fn eq(&self, o: &W<T>) -> bool { self.v == o.v } }
impl PartialEq<u8> for W<u8> { fn eq(&self, o: &u8) -> bool { self.v == *o } }
fn main() { let a = W { v: 1u8 }; let _ = a == W { v: 2 }; let _ = a != W { v: 1 };
assert_eq!(a, W { v: 1 }); assert_eq!(a, 1u8); assert_ne!(a, 2); let _ = a.v; }";
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("{}", show(&d)));
    for b in c.bodies.iter().filter(|b| c.tcx.func(b.func).instance_of.is_none()) {
        let ds = crate::borrowck::check_body(&c.tcx, b);
        assert!(!ds.iter().any(|d| d.level == crate::diag::Level::Error), "{}", show(&ds));
    }
    assert_eq!(codes("struct N; fn main() { assert_eq!(N, N); }"), ["E0369"]);
    assert_eq!(codes("#[derive(PartialEq)] struct N; fn main() { assert_eq!(N, N); }"), ["E0277"]);
    assert_eq!(codes("fn main() { assert_eq!(1u8, 2u16); }"), ["E0308"]);
}

/// AscribeCall: the lifetimes and type arguments written at a call, in
/// the callee's numbering (an impl's lifetimes first, left free), the
/// caller's lifetimes as Ascribe's; none when nothing is named.
#[test]
fn ascribe_call() {
    let t = ir("struct P<'p>(&'p u8);
impl<'p> P<'p> { fn m<'q, U>(&self, u: U) -> u8 { 0 } }
fn f<'x, 'y: 'x, T>(t: T) -> u8 { 0 }
fn g<'a>(r: &'a u8) -> u8 {
    let p = P(r);
    f::<'a, 'static, &'a u8>(r) + p.m::<&'a u8>(r) + f::<'_, '_, _>(r) + f(r) + P::m::<'a, u8>(&p, 1)
}
fn main() { let _ = g(&1); }");
    let start = t.find("fn rs.g(").unwrap();
    let body = &t[start..start + t[start..].find("\n}\n").unwrap()];
    let asc: Vec<&str> = body.lines().map(|l| l.trim()).filter(|l| l.starts_with("AscribeCall")).collect();
    assert_eq!(asc, ["AscribeCall(['1, '0], [['1]]);", "AscribeCall([_], [['1]]);", "AscribeCall([_, '1], [[]]);"], "{}", body);
}

/// `let PAT: T = ..` with PAT not a plain binding: AscribePlace on the
/// place, nothing when T names no lifetime (and no per-binding Ascribe).
#[test]
fn ascribe_place() {
    let t = ir("fn f<'a>(x: &'a u32, y: &'static u32) -> u32 { let _: &'a u32 = y; let (a, ref b): (&'a u32, u32) = (x, 1); let (c, _): (&u32, u8) = (x, 2); *a + *b + *c }
fn main() { let _ = f(&1, &2); }");
    let start = t.find("fn rs.f(").unwrap();
    let body = &t[start..start + t[start..].find("\n}\n").unwrap()];
    // `_` and the tuple: the place; `(&u32, u8)` names none
    let asc: Vec<&str> = body.lines().map(|l| l.trim()).filter(|l| l.starts_with("Ascribe")).collect();
    assert_eq!(asc.len(), 2, "{}", body);
    assert!(asc.iter().all(|l| l.starts_with("AscribePlace(") && l.ends_with(", '1);")), "{}", body);
}


/// Match lowering's false edges (rustc's lower_match_tree): from each
/// leaf's pre-binding block, and from its guard's failure, to the next
/// leaf's start (or-alternatives are leaves); an `if let`'s last leaf to
/// its else; a `match`'s last none. The arms after one without a guard
/// are lowered too (reached by false edges only), and a failure there is
/// no E0004.
/// Under a by-reference default binding mode (a non-reference pattern
/// against a reference), `mut x` binds by value in 2021 (a copy, or a
/// move out of the place: E0507); 2024 rejects it and an explicit `ref`.
#[test]
fn binding_mode_mut_reset() {
    let src = "fn f(p: &(u8, u8), q: &Option<u8>) -> u8 { let (a, mut b) = p; b += 1; let mut n = 0; if let Some(mut c) = q { c += 1; n = c; } *a + b + n }
fn main() { let _ = f(&(1, 2), &Some(3)); }";
    assert_eq!(codes(src), Vec::<String>::new());
    // (a non-Copy `mut b` is borrowck's E0507: rustc_pattern_move_ref_patterns_*)
    let e24 = |src: &str| {
        let mut diags = Vec::new();
        let mut sink = Collect::default();
        let o = Options { edition: Edition::E2024, ..opts() };
        analyze("t.rs", src.as_bytes().to_vec(), o, &mut diags, &mut sink);
        diags.iter().map(|d| String::from(d.code.unwrap_or("-"))).collect::<Vec<String>>()
    };
    assert_eq!(e24(src), ["-", "-"]);
    assert_eq!(e24("fn main() { let p = (1u8, 2u8); let (ref a, b) = &p; let _ = *a + *b; }"), ["-"]);
    assert_eq!(e24("fn main() { let p = (1u8, 2u8); let (a, ref b) = p; let (c, d) = &p; let _ = a + *b + *c + *d; }"), Vec::<String>::new());
}

#[test]
fn match_false_edges() {
    let t = ir("fn f(x: Option<i32>) -> i32 { match x { None => 0, Some(1) => 1, Some(n) => n } }
fn g(b: bool) -> i32 { match b { _ => 0, true if b => 1, false => 2 } }
fn h(x: u8) -> u8 { match x { 0 | 1 => 1, _ => 2 } }
fn i(x: u8) -> u8 { if let 3 = x { 1 } else { 0 } }
fn main() { let _ = f(None) + g(true); let _ = h(0) + i(1); }");
    let body = |name: &str| -> String {
        let start = t.find(&cat(&["fn rs.", name, "("])).unwrap_or_else(|| panic!("no {}", name));
        let rest = &t[start..];
        String::from(&rest[..rest.find("\n}\n").map_or(rest.len(), |e| e + 3)])
    };
    let edges = |b: &str| b.matches("falseEdge").count();
    // three arms, one leaf each: an edge from the first two
    assert_eq!(edges(&body("f")), 2, "{}", body("f"));
    // `_`'s leaf, the guarded arm's (pre-binding and failure): its guard is
    // lowered though the first arm always matches
    let g = body("g");
    assert_eq!(edges(&g), 3, "{}", g);
    assert!(g.contains("Fake"), "{}", g);
    // `0 | 1` is two leaves
    assert_eq!(edges(&body("h")), 2, "{}", body("h"));
    // if-let: its leaf to the else
    assert_eq!(edges(&body("i")), 1, "{}", body("i"));
    assert_eq!(codes("fn f(b: bool) -> i32 { match b { _ => 0, true => 1 } } fn main() { let _ = f(true); }"), Vec::<String>::new());
}

/// std-lite as a library (lib, all_std) into a `.rmeta` with sema's
/// section and each generic body as analysis leaves it.
fn std_rmeta() -> Vec<u8> {
    struct Lib(crate::meta::RmetaWriter);
    impl BodySink for Lib {
        fn body(&mut self, _: &mut Tcx, _: &Interner, _: Body) {}
        fn generic_body(&mut self, _: &mut Tcx, _: &Interner, b: &mut Body) {
            self.0.body(b);
        }
    }
    let mut sink = Lib(crate::meta::RmetaWriter::new(crate::meta::rmeta::STD));
    let mut diags = Vec::new();
    let o = Options { all_std: true, lib: true, ..opts() };
    let c = analyze("std.rs", Vec::new(), o, &mut diags, &mut sink).unwrap_or_else(|| panic!("std:\n{}", show(&diags)));
    assert!(!c.std_sema.is_empty());
    sink.0.finish(&c.tcx, &c.sy, &c.std_sema, None)
}

/// `rs.`'s symbols unnumbered (`rs.dbg.N` by type, `.inst.N`): ids and
/// the symbols taken differ between std embedded and imported.
fn unnumber(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), String::new(), 0);
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'.';
    while i < b.len() {
        if word(b[i]) && (i == 0 || !word(b[i - 1])) {
            let j = (i..b.len()).find(|&j| !word(b[j])).unwrap_or(b.len());
            let w = &s[i..j];
            if w.starts_with("rs.") {
                let parts: Vec<&str> = w.split('.').filter(|p| p.is_empty() || !p.bytes().all(|c| c.is_ascii_digit())).collect();
                out.push_str(&parts.join("."));
            } else {
                out.push_str(w);
            }
            i = j;
        } else {
            out.push(b[i] as char);
            i += 1;
        }
    }
    out
}

/// `{closure#N}` as `{closure#K}`, K its index among its parent's
/// closures: ids are global, and std's (imported first, or built when
/// reached) shift the user's.
fn per_parent(c: &Crate, s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("{closure#") {
        let (head, tail) = rest.split_at(i + 9);
        let n = tail.bytes().take_while(|b| b.is_ascii_digit()).count();
        let id: usize = tail[..n].parse().unwrap();
        let parent = c.tcx.closures[id].parent;
        let k = c.tcx.closures[..id].iter().filter(|d| d.parent == parent).count();
        out.push_str(head);
        out.push_str(&std::format!("{}", k));
        rest = &tail[n..];
    }
    out.push_str(rest);
    out
}

/// The user's bodies and std's instances, printed (unnumbered), with
/// their fns' symbols.
fn printed(c: &Crate, bodies: &[Body]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = bodies.iter().filter(|b| c.tcx.func(b.func).file == crate::diag::FileId(0) || c.tcx.func(b.func).instance_of.is_some()).map(|b| (unnumber(&c.tcx.func(b.func).symbol), unnumber(&per_parent(c, &crate::ir::print::print_body(&c.tcx, &c.sy, b))))).collect();
    v.sort();
    v
}

/// run-pass and borrowck with std imported from its `.rmeta` analyze as
/// with std embedded: the same diagnostics, the same IR (but for the bodies std.o
/// has: glue and shims of std's types, Foreign in the import).
#[test]
fn std_import_matches_embedded() {
    let rm = std_rmeta();
    let mut failed = Vec::new();
    let mut progs = Vec::new();
    for d in ["tests/run-pass", "tests/borrowck"] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d);
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs")).collect();
        names.sort();
        progs.extend(names.into_iter().map(|p| (p.display().to_string(), std::fs::read_to_string(&p).unwrap())));
    }
    for (name, src) in progs.iter() {
        let r = std::panic::catch_unwind(|| {
            let (mut d0, mut s0) = (Vec::new(), Collect::default());
            let c0 = analyze("t.rs", src.as_bytes().to_vec(), opts(), &mut d0, &mut s0);
            let mut s1 = Collect::default();
            let mut s = Sema::new(opts(), Interner::new());
            s.std_lib = Some(crate::meta::StdLib::open(rm.clone()).unwrap());
            let ok = s.run("t.rs", src.as_bytes().to_vec(), &mut s1);
            let mut d1 = core::mem::take(&mut s.diags);
            crate::syntax::sort_diags(&mut d1);
            // std's synthesized fns are found, not built again
            let synth: Vec<&FnSrc> = s.fninfo.iter().map(|i| &i.src).filter(|x| matches!(x, FnSrc::Debug(_) | FnSrc::Eq(_) | FnSrc::Cmp(..) | FnSrc::Display(_) | FnSrc::FmtImpl(..) | FnSrc::Clone(_) | FnSrc::Default(_) | FnSrc::From(..))).collect();
            if let Some(x) = synth.iter().enumerate().find(|(i, x)| synth[..*i].contains(x)) {
                return std::format!("synthesized twice: {:?}", x.1);
            }
            let c1 = ok.then(|| Crate { tcx: s.tcx, sy: s.sy, std_sema: Vec::new() });
            if show(&d0) != show(&d1) {
                return std::format!("diagnostics:\n{}---\n{}", show(&d0), show(&d1));
            }
            match (c0, c1) {
                (Some(a), Some(b)) => {
                    let (x, mut y) = (printed(&a, &s0.0), printed(&b, &s1.0));
                    let foreign: Vec<String> = b.tcx.fns.iter().filter(|g| g.kind == crate::ty::FnKind::Foreign).map(|g| unnumber(&g.symbol)).collect();
                    let mut out = String::new();
                    for e in x {
                        match y.iter().position(|f| *f == e) {
                            Some(k) => {
                                y.remove(k);
                            }
                            None if foreign.contains(&e.0) => {}
                            None => out.push_str(&std::format!("embedded only:\n{}\n", e.1)),
                        }
                    }
                    for e in y {
                        out.push_str(&std::format!("imported only:\n{}\n", e.1));
                    }
                    out
                }
                (None, None) => String::new(),
                _ => String::from("one analyzed, the other not"),
            }
        });
        match r {
            Ok(s) if s.is_empty() => {}
            Ok(s) => failed.push(std::format!("{}: {}", name, s)),
            Err(_) => failed.push(std::format!("{}: panicked", name)),
        }
    }
    assert!(failed.is_empty(), "{} of {} differ:\n{}", failed.len(), progs.len(), failed.join("\n"));
}

/// A cut sema section is an error, not a panic (nor a hang).
#[test]
fn std_import_cut_is_an_error() {
    let rm = std_rmeta();
    let mut lib = crate::meta::StdLib::open(rm).unwrap();
    let (mut tcx, mut sy) = (Tcx::new(), Interner::new());
    lib.import(&mut tcx, &mut sy).unwrap();
    let sec = lib.sema().unwrap();
    for k in 0..16 {
        let cut = sec.len() * k / 16;
        let mut s = Sema::new(opts(), Interner::new());
        lib.import(&mut s.tcx, &mut s.sy).unwrap();
        assert!(s.import_std(&sec[..cut], &lib.remap).is_err(), "{cut} of {} bytes", sec.len());
    }
    let mut s = Sema::new(opts(), Interner::new());
    lib.import(&mut s.tcx, &mut s.sy).unwrap();
    assert_eq!(s.import_std(&sec, &lib.remap), Ok(()));
}

/// std's lang ids: found in std's build, set back as given, and the same
/// in a crate that imports std.
#[test]
fn std_lang_ids_round_trip() {
    let mut s = Sema::new(Options { all_std: true, lib: true, ..opts() }, Interner::new());
    assert!(s.run("std.rs", Vec::new(), &mut Collect::default()), "{}", show(&s.diags));
    let ids = s.lang_ids();
    // (but spec_adt, made when a body needs it; and contract 3.2's, 30..35,
    // until std has std::iter: then only when std has it)
    let has_iter = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/std/iter.rs")).exists();
    // (and 3.5.3's io::Write and FmtAdapter, 37 and 38, until std::io)
    let has_io = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/std/io.rs")).exists();
    assert!(ids.iter().enumerate().all(|(i, x)| x.is_some() || i == 20 || (30..35).contains(&i) && !has_iter || (37..39).contains(&i) && !has_io), "{:?}", ids);
    let mut t = Sema::new(opts(), Interner::new());
    t.set_lang_ids(ids);
    assert_eq!(t.lang_ids(), ids);
    // and a crate importing std from its .rmeta has the same (std's ids
    // are the writer's)
    let mut u = Sema::new(opts(), Interner::new());
    u.std_lib = Some(crate::meta::StdLib::open(std_rmeta()).unwrap());
    assert!(u.run("t.rs", b"fn main() {}".to_vec(), &mut Collect::default()), "{}", show(&u.diags));
    assert_eq!(u.lang_ids(), ids);
}

/// With std imported: a move out of a Box frees it through std's
/// `box_free` (lang id `box_free`), and a derive(Clone) over std types
/// calls std's impls as imported (Foreign, or generic to instantiate).
#[test]
fn std_import_box_move_and_clone() {
    let src = "#[derive(Clone)]\nstruct P { name: String, v: Vec<i32>, b: Box<u8> }\nfn main() {\n    let p = P { name: String::from(\"a\"), v: vec![1], b: Box::new(2) };\n    let q = p.clone();\n    let b = Box::new(String::from(\"x\"));\n    let s = *b;\n    println!(\"{} {} {} {}\", q.name, q.v.len(), q.b, s);\n}\n";
    let lib = crate::meta::StdLib::open(std_rmeta()).unwrap();
    let (mut diags, mut sink) = (Vec::new(), Collect::default());
    let c = analyze_with_std("t.rs", src.as_bytes().to_vec(), opts(), Some(lib), &mut diags, &mut sink).unwrap_or_else(|| panic!("{}", show(&diags)));
    assert!(diags.is_empty(), "{}", show(&diags));
    let main = sink.0.iter().find(|b| c.tcx.func(b.func).symbol == "rs.main").expect("main");
    let frees: Vec<&str> = main
        .box_frees
        .iter()
        .map(|(_, cl)| match cl {
            crate::ir::Callee::Fn(f) => c.tcx.func(*f).instance_of.as_ref().map_or("", |x| c.tcx.func(x.0).symbol.as_str()),
            _ => "",
        })
        .collect();
    assert_eq!(frees, ["rs.std.boxed.box_free"], "main's box_frees");
    for s in ["rs.std.string.String.Clone.clone", "rs.std.boxed.Box.Clone.clone"] {
        let fs: Vec<&crate::ty::FnDef> = c.tcx.fns.iter().filter(|g| g.symbol == s || g.instance_of.as_ref().is_some_and(|x| c.tcx.func(x.0).symbol == s)).collect();
        assert!(!fs.is_empty(), "no {s}");
        assert!(fs.iter().all(|g| g.kind == crate::ty::FnKind::Foreign || g.generics > 0 || g.instance_of.is_some()), "{s}: built again");
    }
}

/// C1 (and C2's needs_drop): a call of a no-argument fn whose body is a constant (`__rsc_spec()`,
/// `min_non_zero_cap()`) is the constant at instantiation, and only the arm
/// a branch on it takes becomes instances: `collect` of a Range (TrustedLen)
/// builds `extend_trusted` alone, of a Filter `extend_desugared` alone.
#[test]
fn const_calls_prune_arms() {
    let src = "fn main() {\n    let v: Vec<u32> = (0..10u32).collect();\n    let w: Vec<u32> = v.iter().filter(|x| **x > 3).cloned().collect();\n    println!(\"{} {}\", v.len(), w.len());\n}\n";
    let lib = crate::meta::StdLib::open(std_rmeta()).unwrap();
    let (mut diags, mut sink) = (Vec::new(), Collect::default());
    let c = analyze_with_std("t.rs", src.as_bytes().to_vec(), opts(), Some(lib), &mut diags, &mut sink).unwrap_or_else(|| panic!("{}", show(&diags)));
    assert!(diags.is_empty(), "{}", show(&diags));
    let insts = |s: &str| -> Vec<String> {
        // each instance's parameters, as its IR prints them
        let of = |b: &&crate::ir::Body| c.tcx.func(b.func).instance_of.as_ref().is_some_and(|x| c.tcx.func(x.0).symbol == s);
        let head = |b: &crate::ir::Body| {
            let t = crate::ir::print::print_body(&c.tcx, &c.sy, b);
            let l = t.lines().next().unwrap_or("");
            l[l.find('(').map_or(0, |i| i + 1)..l.rfind(") ->").unwrap_or(l.len())].to_string()
        };
        let mut v: Vec<String> = sink.0.iter().filter(of).map(head).collect();
        v.sort();
        v
    };
    assert_eq!(insts("rs.std.vec.Vec.extend_trusted"), ["_1: &mut Vec<u32>, _2: Range<u32>"]);
    let d = insts("rs.std.vec.Vec.extend_desugared");
    assert!(d.len() == 1 && d[0].starts_with("_1: &mut Vec<u32>, _2: Cloned<Filter<"), "{d:?}");
    for s in ["rs.std.iter.Iterator.__rsc_spec", "rs.std.iter.Range.Iterator.__rsc_spec", "rs.std.vec.Vec.min_non_zero_cap"] {
        assert_eq!(insts(s), Vec::<String>::new(), "{s}");
    }
    // C2: `needs_drop::<u32>()` is false, so Vec<u32>'s truncate has no
    // loop of drops, and calls nothing
    let tr: Vec<&crate::ir::Body> = sink.0.iter().filter(|b| c.tcx.func(b.func).instance_of.as_ref().is_some_and(|x| c.tcx.func(x.0).symbol == "rs.std.vec.Vec.truncate")).collect();
    assert!(!tr.is_empty() && tr.iter().all(|b| b.blocks.iter().all(|bl| !matches!(bl.term.kind, crate::ir::TermKind::Call { .. }))), "truncate calls");
}

/// `let _: fn(..) = f;` of a generic fn (or a trait's method): the
/// statement's temporary is the fn pointer at the item's arguments, not
/// its generic signature (an invalid-IR panic before).
#[test]
fn wild_let_fn_ptr() {
    let t = ir("fn id<T>(x: T) -> T { x }\nfn main() { let _: fn(u8) -> u8 = id; let _: fn(i8) -> i8 = id::<i8>; }");
    assert!(t.contains("let _1: fn(u8) -> u8;") && t.contains("let _2: fn(i8) -> i8;"), "{t}");
}

/// The compiler-known operator impls of the primitives (option c): a
/// generic `a + b` at i32 calls an `rs.op` (synthesized), passing that `a + b`'s
/// location (its checks panic there); `<i32 as Mul>::mul` takes Rhs's
/// `= Self` default; bool has no Add; a fn pointer to one is unsupported.
#[test]
fn ops_prim() {
    let g = "use std::ops::{Add, Mul};\nfn sum<T: Add<Output = T>>(a: T, b: T) -> T { a + b }\n";
    let t = ir(&std::format!("{g}fn main() {{ let _ = sum(1i32, 2); let _ = <i32 as Mul>::mul(2, 3); let _ = 4u8.add(5); }}"));
    for x in ["(move _1, move _2, const &loc(t.rs:2:47))", "(const 2_i32, const 3_i32, const &loc(t.rs:3:43))", "(_1: i32, _2: i32, _3: *const u8) -> i32 {", "(_1: u8, _2: u8, _3: *const u8) -> u8 {"] {
        assert!(t.contains(x), "{x}:\n{t}");
    }
    assert_eq!(codes(&std::format!("{g}fn main() {{ let _ = sum(true, false); }}")), ["E0277"]);
    assert_eq!(codes(&std::format!("{g}fn main() {{ let _: fn(i32, i32) -> i32 = <i32 as Add>::add; }}")), ["-"]);
}

/// `#[track_caller]` on an impl's method alone: the method takes a
/// location (its signature still matches the declaration's); a static
/// call passes its own, a generic body's trait call its location once
/// the instance resolves it; the method's address is unsupported.
#[test]
fn track_caller_impl() {
    let v = "use std::ops::Add;\n#[derive(Clone, Copy)]\nstruct V(i32);\nimpl Add for V { type Output = V; #[track_caller] fn add(self, o: V) -> V { V(self.0 + o.0) } }\nfn g<T: Add<Output = T>>(a: T, b: T) -> T { a + b }\n";
    let t = ir(&std::format!("{v}fn main() {{ let _ = g(V(1), V(2)) + V(3); }}"));
    for x in ["fn rs.V.Add.add(_1: V, _2: V, _3: *const u8)", "rs_panic_overflow(const 0_u32, copy _3)", "rs.V.Add.add(move _1, move _2, const &loc(t.rs:5:45))", "const &loc(t.rs:6:21))"] {
        assert!(t.contains(x), "{x}:\n{t}");
    }
    assert_eq!(codes(&std::format!("{v}fn main() {{ let _: fn(V, V) -> V = <V as Add>::add; }}")), ["-"]);
    assert_eq!(codes(&std::format!("{v}fn main() {{ let _: fn(V, V) -> V = V::add; }}")), ["-"]);
}

/// std.rmeta has each intrinsic by its index in INTRS: every one there, at
/// its discriminant. The match has no wildcard, so a new `Intr` fails to
/// compile here until INTRS (and `last`) has it.
#[test]
fn intrs_by_discriminant() {
    use super::stdsrc::{Intr::*, INTRS};
    for (i, &k) in INTRS.iter().enumerate() {
        assert_eq!(k as usize, i, "{:?}", k);
        let last = match k {
            SizeOf | AlignOf | Forget | PtrRead | PtrWrite | PtrAdd | SliceFromRawParts | SliceFromRawPartsMut | StrFromUtf8Unchecked | CharFromU32Unchecked | Alloc | Realloc | Dealloc | PanicStr | PanicBounds | PanicUnwrapNone | PanicUnwrapErr | PanicUnwrapErrOk | PanicExpectErr => false,
            Read | WriteFd | Open | Close | Unlink | StdinFill | StdinConsume | StdoutWrite | StdoutTryFlush | StderrWrite | ArgsLen | Arg | Strerror | Getenv => false,
            Setenv | Unsetenv | Mkdir | Rmdir | Opendir | Getdents | Readlink | Fcntl => false,
            ThreadSpawn | ThreadJoin | ThreadDrop | FutexWait | FutexWake | AtomicCas | AtomicRmw | AtomicLoad | AtomicStore | AtomicCas8 | AtomicRmw8 | AtomicLoad8 | AtomicStore8 | Sleep | Yield => false,
            IsCopy | NeedsDrop | SizeOfVal => false,
            AlignOfVal => true,
        };
        assert_eq!(last, i == INTRS.len() - 1, "{:?}", k);
    }
}

/// Constant `*`, `/` and `%` are 64-bit (each operand in its type's range):
/// u64's whole range, and an overflow (`i64::MIN % -1` too, as rustc) an
/// error. Comparisons are one `partial_cmp`: NaN is unequal to itself.
#[test]
fn const_mul_div_rem_64() {
    for src in [
        "const X: i64 = -9223372036854775807 - 1; const Y: i64 = X % -1; fn main() { let _ = Y; }",
        "const X: i64 = -9223372036854775807 - 1; const Y: i64 = X / -1; fn main() { let _ = Y; }",
        "const Y: u64 = 4294967296 * 4294967296; fn main() { let _ = Y; }",
        "const Y: i64 = 3037000500 * 3037000500; fn main() { let _ = Y; }",
        "const Y: u8 = 16 * 16; fn main() { let _ = Y; }",
    ] {
        assert_eq!(codes(src), ["E0080"], "{src}");
    }
    let (c, d) = run("static A: u64 = 18446744073709551615 / 3;
static B: u64 = 18446744073709551615 % 1000;
static C: u64 = 4294967296 * 4294967295;
static D: i64 = -9223372036854775807 / -1;
static E: i8 = -128 / 2;
static F: i32 = -7 % 3;
static G: bool = (0.0f64 / 0.0) == (0.0f64 / 0.0);
static H: bool = (0.0f64 / 0.0) != 1.0 && 'a' < 'b' && true > false && !(1.5f32 >= 2.0) && 3u8 <= 3;
fn main() { let _ = (&A, &B, &C, &D, &E, &F, &G, &H); }");
    let c = c.unwrap_or_else(|| panic!("{}", show(&d)));
    use crate::ty::{DataDef, DataVal};
    let vals: Vec<&DataVal> = c.tcx.data.iter().filter_map(|x| match x { DataDef::Static { val, .. } => Some(val), _ => None }).collect();
    let want = [6148914691236517205u64, 615, 18446744069414584320, 9223372036854775807, 0xc0, 0xffff_ffff, 0, 1];
    assert_eq!(vals, want.iter().map(|&v| DataVal::Int(v)).collect::<Vec<_>>().iter().collect::<Vec<_>>());
}

// ---------------------------------------------------------------- closures (M6)

#[test]
fn corpus_m6() {
    let (n, failed) = check_corpus(&["M6"]);
    assert!(n > 0);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// The closures of `src` (its `main`), as (kind, [(capture kind, upvar
/// type)]), in ClosureId order.
fn caps(src: &str) -> Vec<(crate::ty::ClosureKind, Vec<(crate::ty::CaptureKind, String)>)> {
    let (c, d) = run(src);
    let c = c.unwrap_or_else(|| panic!("errors:\n{}", show(&d)));
    let s = Sema::new(opts(), c.sy);
    let mut s = s;
    s.tcx = c.tcx;
    s.tcx.closures.iter().map(|cd| (cd.kind, cd.upvars.iter().map(|u| (u.kind, s.ty_str(u.ty))).collect())).collect()
}

#[test]
fn closure_captures() {
    use crate::ty::{CaptureKind::*, ClosureKind::*};
    let p = "struct P { a: i32, b: String }\nfn main() {\n";
    let k = |body: &str| caps(&std::format!("{}{}\n}}", p, body));
    // disjoint fields; a read by reference, a write by mutable reference
    assert_eq!(k("let mut x = P { a: 1, b: String::new() }; let mut c = || x.a += 1; c(); let _ = &x.b;"), [(FnMut, std::vec![(Mut, String::from("&mut i32"))])]);
    // a move out: by value, FnOnce
    assert_eq!(k("let x = P { a: 1, b: String::new() }; let c = || drop(x.b); c();"), [(FnOnce, std::vec![(ByValue, String::from("String"))])]);
    // min-capture: `x.a` and `x` give `x`, the stronger kind
    assert_eq!(k("let mut x = P { a: 1, b: String::new() }; let mut c = || { x.a += 1; let _r = &x; }; c();"), [(FnMut, std::vec![(Mut, String::from("&mut P"))])]);
    // a move closure: by value, cut at the deref; still Fn
    assert_eq!(k("let mut v = (1, 2); let r = &mut v; let c = move || (*r).0 + 1; c();"), [(Fn, std::vec![(ByValue, String::from("&mut (i32, i32)"))])]);
    // through `*r`, `r` an immutable binding of a `&mut`: unique
    assert_eq!(k("let mut v = (1, 2); let r = &mut v; let mut c = || (*r).0 = 3; c();"), [(FnMut, std::vec![(Unique, String::from("&mut i32"))])]);
    // an index ends the place; `let _ = x` captures nothing
    assert_eq!(k("let mut a = [1, 2]; let b = 5; let mut c = || { a[0] += 1; let _ = b; }; c();"), [(FnMut, std::vec![(Mut, String::from("&mut [i32; 2]"))])]);
    // a Copy value read: by reference (non-move), by value (move)
    assert_eq!(k("let n = 3; let c = || n + 1; let d = move || n + 2; c(); d();"), [(Fn, std::vec![(Shared, String::from("&i32"))]), (Fn, std::vec![(ByValue, String::from("i32"))])]);
    // an inner closure's captures are the outer one's uses
    assert_eq!(k("let n = 3; let c = || { let d = || n; d() }; c();"), [(Fn, std::vec![(Shared, String::from("&i32"))]), (Fn, std::vec![(Shared, String::from("&i32"))])]);
}

#[test]
fn closure_errors() {
    // a closure's kind above its bound's
    let e0525 = "fn f<F: Fn()>(f: F) { f() }\nfn main() { let mut n = 0; let c = || n += 1; f(c); }";
    assert_eq!(codes(e0525), ["E0525"]);
    // `break` inside a closure
    assert_eq!(codes("fn main() { loop { let c = || { break; }; c(); } }"), ["E0267"]);
    // the bound's arity
    assert_eq!(codes("fn f<F: Fn(i32)>(f: F) { f(1) }\nfn main() { f(|a, b| {}); }"), ["E0593"]);
    // the Fn traits are compiler-known
    assert_eq!(codes("struct S;\nimpl Fn<()> for S {}\nfn main() {}"), ["E0183"]);
    // a closure that needs no annotation through its bound
    assert!(codes("fn f<F: FnMut(&mut Vec<i32>)>(mut f: F) { let mut v = Vec::new(); f(&mut v); }\nfn main() { f(|v| v.push(1)); }").is_empty());
    // `impl Trait` arguments: a turbofish names only the written parameters
    assert!(codes("fn g<T: Copy>(t: T, f: impl FnOnce(T) -> T) -> T { f(t) }\nfn main() { let _ = g::<u8>(1, |x| x); }").is_empty());
    assert_eq!(codes("fn g(f: impl Fn()) { f() }\nfn main() { g::<u8>(|| {}); }"), ["E0107"]);
    // a return's: top-level only (G35)
    assert!(codes("fn g() -> impl Copy { 1 }\nfn main() { g(); }").is_empty());
    let (_, d) = run("fn g() -> Option<impl Copy> { Some(1) }\nfn main() { g(); }");
    assert!(show(&d).contains("`impl Trait` outside a parameter"), "{}", show(&d));
}

/// An associated type's own bounds (G1): implied where the trait's bound
/// is, and checked at an impl.
#[test]
fn assoc_type_bounds() {
    let tr = "trait It { type Item; fn next(&mut self) -> Option<Self::Item>; }\ntrait IntoIt { type Item; type IntoIter: It<Item = Self::Item>; fn into_it(self) -> Self::IntoIter; }\nstruct C;\nimpl It for C { type Item = u8; fn next(&mut self) -> Option<u8> { None } }\n";
    let ok = alloc::format!("{tr}fn f<T: IntoIt>(t: T) -> Option<T::Item> {{ t.into_it().next() }}\nfn main() {{}}");
    assert!(codes(&ok).is_empty(), "{:?}", codes(&ok));
    let bad = alloc::format!("{tr}struct S;\nimpl IntoIt for S {{ type Item = u32; type IntoIter = C; fn into_it(self) -> C {{ C }} }}\nfn main() {{}}");
    assert_eq!(codes(&bad), ["E0277"]);
    let plain = "trait It { type Item; fn next(&mut self) -> Option<Self::Item>; }\ntrait Src { type I: It; fn src(&self) -> Self::I; }\nfn n<S: Src>(s: &S) -> bool { s.src().next().is_some() }\nfn main() {}";
    assert!(codes(plain).is_empty(), "{:?}", codes(plain));
}

/// A trait's supertraits named before their headers (G8): an `Rhs = Self`
/// default and an associated type are known from the start.
#[test]
fn trait_header_order() {
    let src = "pub trait Step: Copy + Le + Src {}\npub trait Le<Rhs = Self> { fn le_(&self, o: &Rhs) -> bool; }\npub trait Src { type Item; fn get(&self) -> Self::Item; }\nimpl Le for u32 { fn le_(&self, o: &u32) -> bool { *self <= *o } }\nimpl Src for u32 { type Item = u8; fn get(&self) -> u8 { *self as u8 } }\nimpl Step for u32 {}\nfn lt<T: Step>(a: T, b: T) -> bool { a.le_(&b) }\nfn g<T: Step>(a: T) -> T::Item { a.get() }\nfn main() { lt(1u32, 2); g(3u32); }";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
}

/// A Copy supertrait (G12): `T: Step` copies in generic bodies, and an
/// impl for a type that isn't Copy is an error.
#[test]
fn copy_supertrait() {
    let ok = "trait Step: Copy {}\nimpl Step for u32 {}\nstruct R<A> { lo: A }\nimpl<A: Step> R<A> { fn lo(&self) -> A { self.lo } }\nfn main() { R { lo: 1u32 }.lo(); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert_eq!(codes("trait Step: Copy {}\nimpl Step for String {}\nfn main() {}"), ["E0277"]);
}

/// Contract 3.5.2: the I/O intrinsics are calls of the runtime functions
/// of their names, with their own signatures.
#[test]
fn sys_intrinsics() {
    let src = "fn main() { let mut n = 0usize; unsafe { let p = std::intrinsics::rs_arg(0, &mut n as *mut usize); let _ = std::intrinsics::rs_read(0, p as *mut u8, n); } let _ = std::intrinsics::rs_close(3); std::intrinsics::rs_stdin_consume(1); let _ = std::intrinsics::rs_args_len(); }";
    let (c, d) = run(src);
    assert!(d.is_empty(), "{}", show(&d));
    let c = c.unwrap();
    let mut called = Vec::new();
    for b in c.bodies.iter() {
        for bl in b.blocks.iter() {
            if let crate::ir::TermKind::Call { func: crate::ir::Callee::Fn(f), .. } = &bl.term.kind {
                let fd = c.tcx.func(*f);
                if fd.kind == crate::ty::FnKind::Extern {
                    called.push((fd.symbol.clone(), fd.params.len()));
                }
            }
        }
    }
    for (sym, n) in [("rs_arg", 2), ("rs_read", 3), ("rs_close", 1), ("rs_stdin_consume", 1), ("rs_args_len", 0)] {
        assert!(called.iter().any(|x| x.0 == sym && x.1 == n), "{sym}: {called:?}");
    }
}

/// G181: a selection past 64 nested levels is E0275 in the body that asked
/// (it was a silent failure at 32, so a false E0277 or invalid IR).
#[test]
fn selection_depth_limit() {
    let src = "trait Tr { fn d(&self) -> u32; }\nimpl Tr for u8 { fn d(&self) -> u32 { 0 } }\nimpl<T: Tr> Tr for Option<T> { fn d(&self) -> u32 { 1 } }\nfn need<T: Tr>(t: &T) -> u32 { t.d() }\nfn main() { let x: Option<__T__> = None; let _ = need(&x); }".replace("__T__", "Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<u8>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>");
    let (_, d) = run(&src);
    let main = src.find("fn main").unwrap() as u32;
    assert!(d.len() == 1 && d[0].code == Some("E0275") && d[0].span.lo > main, "{}", show(&d));
    // G199: a 66-deep adapter chain (its closures' bounds checked after
    // the IR, the call resolved while building it): one E0275, at main,
    // not E0277s and failed calls (nor invalid IR); 20 deep is fine
    let chain = |n: usize| String::from("trait It { type Item; fn nx(&mut self) -> Option<Self::Item>; fn m<B, F: FnMut(Self::Item) -> B>(self, f: F) -> M<Self, F> where Self: Sized { M(self, f) } fn cnt(mut self) -> u32 where Self: Sized { let mut n = 0; while self.nx().is_some() { n += 1; } n } }\nstruct S(u32);\nimpl It for S { type Item = u32; fn nx(&mut self) -> Option<u32> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } } }\nstruct M<I, F>(I, F);\nimpl<B, I: It, F: FnMut(I::Item) -> B> It for M<I, F> { type Item = B; fn nx(&mut self) -> Option<B> { match self.0.nx() { Some(x) => Some((self.1)(x)), None => None } } }\nfn main() { let n = S(3)") + &".m(|x| x + 1)".repeat(n) + ".cnt(); let _ = n; }";
    let src = chain(66);
    let (_, d) = run(&src);
    let main = src.find("fn main").unwrap() as u32;
    assert!(d.len() == 1 && d[0].code == Some("E0275") && d[0].span.lo > main, "{} {:?}", show(&d), d.first().map(|x| x.span.lo));
    assert!(codes(&chain(20)).is_empty());
}

/// G133 (dyn draft 3.4.1): `impl Tr for dyn X` beside a blanket over a
/// bare parameter is no E0119; an inherent `impl dyn X` stays unsupported.
#[test]
fn impl_for_dyn_limits() {
    let (_, d) = run("trait S { fn a(&self) -> u32; } trait D { fn d(&self) -> u32; } impl<T: S> D for T { fn d(&self) -> u32 { 1 } } impl D for dyn S { fn d(&self) -> u32 { 2 } } fn main() {}");
    assert!(d.is_empty(), "{}", show(&d));
    let (_, d) = run("trait S { fn a(&self) -> u32; } impl dyn S { fn t(&self) -> u32 { 2 } } fn main() {}");
    assert!(show(&d).contains("an inherent `impl` for a `dyn` is not supported"), "{}", show(&d));
}

/// G129: `impl<X: R> Copy for H<X>` of an `X::B` field (`type B: Copy`)
/// makes H<X> Copy for any X (its hidden `X::B` Copy at each use), but
/// `impl<T> Copy for W<T>` of a `T` field (rustc's E0204) still needs T
/// Copy: never a bitwise copy of a non-Copy field.
#[test]
fn copy_impl_args_mask() {
    let src = "struct NC;\ntrait R { type B: Copy; }\nimpl R for NC { type B = u32; }\nstruct H<X: R> { raw: X::B }\nimpl<X: R> Copy for H<X> {}\nimpl<X: R> Clone for H<X> { fn clone(&self) -> H<X> { *self } }\nstruct W<T>(T);\nimpl<T> Copy for W<T> {}\nimpl<T> Clone for W<T> { fn clone(&self) -> W<T> { loop {} } }\nfn main() {}";
    let (c, d) = run(src);
    assert!(d.is_empty(), "{}", show(&d));
    let mut c = c.unwrap();
    let adt = |c: &Analyzed, n: &str| c.tcx.adts.iter().position(|a| c.sy.str(a.name) == n).map(|i| crate::ty::AdtId(i as u32)).unwrap();
    let (nc, h, w) = (adt(&c, "NC"), adt(&c, "H"), adt(&c, "W"));
    let nct = c.tcx.intern(TyKind::Adt(nc, Vec::new()));
    let u = c.tcx.intern(TyKind::Int(crate::ty::IntTy::U32));
    let ht = c.tcx.intern(TyKind::Adt(h, alloc::vec![nct, u]));
    let hn = c.tcx.intern(TyKind::Adt(h, alloc::vec![nct, nct]));
    let wn = c.tcx.intern(TyKind::Adt(w, alloc::vec![nct]));
    let wu = c.tcx.intern(TyKind::Adt(w, alloc::vec![u]));
    assert!(c.tcx.is_copy(ht) && !c.tcx.is_copy(hn) && !c.tcx.is_copy(wn) && c.tcx.is_copy(wu));
}

/// Plan 3.5.2 (G125): `is_copy::<T>()` is `NullaryOp(IsCopy, T)`, which
/// codegen answers with `Tcx::is_copy`; each instance of a generic body has
/// its T substituted (`T`: the generic body itself).
#[test]
fn is_copy_intrinsic() {
    let src = "struct P(u8);\n#[derive(Clone, Copy)] struct Q(u8);\nstruct W<T>(T);\nfn f<T>(x: T) -> bool { let _y = x; std::intrinsics::is_copy::<T>() }\nfn main() { let _ = (f(P(1)), f(Q(1)), f(W(Q(1))), f((Q(1), 2u8)), f((Q(1), P(1))), std::intrinsics::is_copy::<(u8, char)>(), std::intrinsics::is_copy::<P>()); }";
    let (c, d) = run(src);
    assert!(d.is_empty(), "{}", show(&d));
    let c = c.unwrap();
    let mut got = Vec::new();
    for b in c.bodies.iter() {
        let consts: Vec<u64> = b.blocks.iter().flat_map(|bl| bl.stmts.iter()).filter_map(|s| match &s.kind {
            crate::ir::StmtKind::Assign(_, crate::ir::Rvalue::NullaryOp(crate::ir::NullOp::IsCopy, t)) if !crate::sema::traits::any_param(&c.tcx, *t, &|_| true) => Some(c.tcx.is_copy(*t) as u64),
            _ => None,
        }).collect();
        let adt = |t: TyId| match c.tcx.kind(t) {
            TyKind::Adt(a, xs) => c.sy.str(c.tcx.adts[a.0 as usize].name).to_string() + if xs.is_empty() { "" } else { "<Q>" },
            TyKind::Param(_) => "T".to_string(),
            _ => "u8".to_string(),
        };
        match (b.arg_count, c.sy.str(c.tcx.func(b.func).name)) {
            (0, "main") => got.push(("main".to_string(), consts)),
            (1, "f") => got.push((match c.tcx.kind(b.locals[1].ty) {
                TyKind::Tuple(xs) => std::format!("({}, {})", adt(xs[0]), adt(xs[1])),
                _ => adt(b.locals[1].ty),
            }, consts)),
            _ => {}
        }
    }
    got.sort();
    let want: Vec<(String, Vec<u64>)> = [("(Q, P)", &[0][..]), ("(Q, u8)", &[1]), ("P", &[0]), ("Q", &[1]), ("T", &[]), ("W<Q>", &[0]), ("main", &[1, 0])].iter().map(|(n, v)| (n.to_string(), v.to_vec())).collect();
    assert_eq!(got, want);
}

/// Iterator and IntoIterator types for contract 3.2's tests (std's traits).
const ITER_STUB: &str = "struct Down(u32);
impl Iterator for Down { type Item = u32; fn next(&mut self) -> Option<u32> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } } }
struct Strs { v: Vec<String> }
struct StrsIter { v: Vec<String> }
impl Iterator for StrsIter { type Item = String; fn next(&mut self) -> Option<String> { self.v.pop() } }
impl IntoIterator for Strs { type Item = String; type IntoIter = StrsIter; fn into_iter(self) -> StrsIter { StrsIter { v: self.v } } }
";

/// The sema diagnostics and the borrowck errors of `src` (after the stub).
fn iter_codes(src: &str) -> Vec<String> {
    let src = std::format!("{ITER_STUB}{src}");
    let (c, d) = run(&src);
    let mut out: Vec<String> = d.iter().map(|d| String::from(d.code.unwrap_or("-"))).collect();
    if let (Some(c), true) = (c, out.is_empty()) {
        for b in c.bodies.iter() {
            for d in crate::borrowck::check_body(&c.tcx, b) {
                if d.level == crate::diag::Level::Error {
                    out.push(String::from(d.code.unwrap_or("-")));
                }
            }
        }
    }
    out
}

/// `for` over IntoIterator (contract 3.2.2): an iterator, an IntoIterator
/// by value (moved, its items owned), a Vec and `&Vec`, through a generic
/// bound, with labels, break and continue; a range loop unchanged.
#[test]
fn for_into_iter() {
    // (`I: IntoIterator<Item = u32>` too, once std's IntoIter has its
    // `Iterator<Item = Self::Item>` bound)
    let ok = "fn sum<I: Iterator<Item = u32>>(i: I) -> u32 { let mut s = 0; for x in i { s += x; } s }
fn gen<T: Iterator>(t: T) -> Option<T::Item> { let mut l = None; for x in t { l = Some(x); } l }
fn main() {
    let mut n = 0;
    'o: for x in Down(5) { for y in Down(x) { if y == 2 { continue 'o; } if x == 4 { break 'o; } n += y; } }
    let s = Strs { v: Vec::new() };
    let mut all = String::new();
    for t in s { all.push_str(&t); }
    let mut d = Down(3);
    for _ in d.by_ref() {}
    let _ = sum(Down(4)) + n;
    let _ = gen(Down(2));
    for i in 0..3u8 { let _ = i; }
    let v = vec![1, 2];
    for x in &v { let _: &i32 = x; }
    for x in v { let _: i32 = x; }
}";
    assert!(iter_codes(ok).is_empty(), "{:?}", iter_codes(ok));
    // the iterable is moved; the element type is the Item
    assert_eq!(iter_codes("fn main() { let s = Strs { v: Vec::new() }; for _ in s {} let _t = s; }"), ["E0382"]);
    assert_eq!(iter_codes("fn main() { for x in Down(2) { let _: bool = x; } }"), ["E0308"]);
    assert_eq!(iter_codes("fn main() { for _ in 5u8 {} }"), ["E0277"]);
}

/// A range as a value (contract 3.2.3): `Range { start, end }`, an
/// iterator through its impl (`(0..3)` in a `for` too); `a..=b` is std's
/// RangeInclusive; open ranges as values stay unsupported.
#[test]
fn range_values() {
    let ok = "fn main() {
    let r = 2..5u32;
    let _ = r.start + r.end;
    let v: std::ops::Range<u8> = 1..2;
    let _ = v.end;
    let mut n = 0;
    for x in (0..3u32) { n += x; }
    let _ = (0..3u32).next();
    let _ = n;
}";
    assert!(iter_codes(ok).is_empty(), "{:?}", iter_codes(ok));
    assert_eq!(iter_codes("fn main() { let _ = 1u8..2u16; }"), ["E0308"]);
    // `a..=b` is std's RangeInclusive since 3.7.4 (6d3c463, with std-lite's
    // dec2ea2); open ranges as values stay unsupported (G63).
    let (_, d) = run(&std::format!("{ITER_STUB}fn main() {{ let _ = 0..=3; }}"));
    assert!(d.is_empty(), "{}", show(&d));
}

/// G18: a projection of a parameter inferred at the call is normalized
/// beside a blanket impl (`h(V(4))` is `<V as IntoIt>::Iter`, C: V's own
/// impl, the blanket one's bound failing for V).
#[test]
fn projection_beside_blanket() {
    let src = "trait It { type Item; fn nx(&mut self) -> Option<Self::Item>; }
trait IntoIt { type Iter; fn into_it(self) -> Self::Iter; }
impl<I: It> IntoIt for I { type Iter = I; fn into_it(self) -> I { self } }
struct C(u8); impl It for C { type Item = u8; fn nx(&mut self) -> Option<u8> { Some(self.0) } }
struct V(u8); impl IntoIt for V { type Iter = C; fn into_it(self) -> C { C(self.0) } }
fn h<X: IntoIt>(x: X) -> X::Iter { x.into_it() }
fn main() { let mut b = h(V(4)); let _ = b.nx(); let mut c = h(C(1)); let _: Option<u8> = c.nx(); }";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
}

/// `#[derive(Hash)]` (contract 3.3): a field that isn't Hash is E0277;
/// a generic one needs its arguments Hash.
#[test]
fn derive_hash_checks() {
    assert_eq!(codes("#[derive(Hash)]\nstruct F(f32);\nfn main() {}"), ["E0277"]);
    let need = "use std::hash::{Hash, Hasher};\n#[derive(Hash)]\nstruct W<T>(T);\nstruct N;\nfn h<T: Hash, H: Hasher>(t: &T, s: &mut H) { t.hash(s) }\nfn f<H: Hasher>(s: &mut H) { h(&W(N), s) }\nfn main() {}";
    assert_eq!(codes(need), ["E0277"]);
    let ok = "use std::hash::{Hash, Hasher};\n#[derive(Hash)]\nenum E { A, B(u8, String) }\nfn f<H: Hasher>(s: &mut H) { E::B(1, String::new()).hash(s); E::A.hash(s) }\nfn main() {}";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
}

/// G184: `#[derive(Debug)]` needs its fields Debug (E0277 at the derive,
/// formatted or not), at this crate's types; std's are taken as rustc's
/// (raw and fn pointers, Chars, PhantomData aren't all Debug in std-lite).
#[test]
fn derive_debug_fields() {
    let (_, d) = run("struct N;\n#[derive(Debug)]\nstruct L { n: N, v: u8 }\nfn main() {}");
    assert!(d.len() == 1 && d[0].code == Some("E0277") && d[0].msg.contains("`N` doesn't implement `Debug`"), "{}", show(&d));
    assert_eq!(codes("struct N;\n#[derive(Debug)]\nenum E { A(u8), B { x: (u8, &'static N) } }\nfn main() {}"), ["E0277"]);
    assert_eq!(codes("struct N;\n#[derive(Debug)]\nstruct L(Box<[N; 2]>);\nfn main() {}"), ["E0277"]);
    let ok = "use std::fmt;\n#[derive(Debug)]\nstruct L<'a, T> { p: *const u8, f: fn(u8) -> u8, c: std::str::Chars<'a>, t: T, g: G<T>, m: M, k: std::marker::PhantomData<T> }\n#[derive(Debug)]\nstruct G<T>(T);\nstruct M;\nimpl fmt::Debug for M { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str(\"M\") } }\nfn main() {}";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
}

/// G176: a union of Copy fields: read in `unsafe` (E0133 outside), written
/// anywhere, a literal of one field (E0784), its fields Copy (E0740),
/// Clone and Copy derived only; generic ones and patterns unsupported.
#[test]
fn union_checks() {
    let u = "union U { a: u32, b: f32 }\n";
    assert!(codes(&std::format!("{u}fn main() {{ let mut x = U {{ a: 1 }}; x.b = 2.0; let _ = unsafe {{ x.a }}; }}")).is_empty());
    assert_eq!(codes(&std::format!("{u}fn main() {{ let x = U {{ a: 1 }}; let _ = x.b; }}")), ["E0133"]);
    assert_eq!(codes(&std::format!("{u}fn main() {{ let mut x = U {{ a: 1 }}; x.a += 1; }}")), ["E0133"]);
    assert_eq!(codes(&std::format!("{u}fn main() {{ let _ = U {{ a: 1, b: 2.0 }}; let _ = U {{}}; }}")), ["E0784", "E0784"]);
    assert_eq!(codes("union U { a: u32, s: String }\nfn main() {}"), ["E0740"]);
    let (_, d) = run("#[derive(Debug)]\nunion U { a: u32 }\nfn main() {}");
    assert!(show(&d).contains("cannot be derived for unions"), "{}", show(&d));
    let (_, d) = run(&std::format!("{u}fn main() {{ let x = U {{ a: 1 }}; unsafe {{ let U {{ a }} = x; let _ = a; }} }}"));
    assert!(show(&d).contains("a pattern on a union"), "{}", show(&d));
    let (_, d) = run("union U<T: Copy> { a: T }\nfn main() {}");
    assert!(show(&d).contains("a generic union"), "{}", show(&d));
}

/// G208: an impl for a bare parameter has rustc's implicit `Sized`: not
/// for a dyn (E0599 for its method there) unless written `?Sized`.
#[test]
fn impl_param_sized() {
    let src = |q: &str| std::format!("trait A {{ fn a(&self) -> u8; }}\ntrait B {{ fn b(&self) -> u8; }}\nimpl<T: {q}A> B for T {{ fn b(&self) -> u8 {{ 1 }} }}\nfn f(x: &dyn A) -> u8 {{ x.b() }}\nfn main() {{}}");
    assert_eq!(codes(&src("")), ["E0599"]);
    assert!(codes(&src("?Sized + ")).is_empty(), "{:?}", codes(&src("?Sized + ")));
}

/// Type aliases (G21): a cycle is E0391; a generic one without its
/// arguments where nothing infers them is E0107; inside a fn body,
/// unsupported.
#[test]
fn type_alias_errors() {
    assert!(codes("type A = B;\ntype B = A;\nfn main() {}").contains(&String::from("E0391")), "{:?}", codes("type A = B;\ntype B = A;\nfn main() {}"));
    assert_eq!(codes("type R<T> = Result<T, u8>;\nfn f(_: R) {}\nfn main() {}"), ["E0107"]);
    assert!(codes("type R<T> = Option<T>;\nfn main() { let x: R<u8> = None; let _: R = x; }").is_empty());
    let (_, d) = run("fn main() { type L = u8; let _: L = 1; }");
    assert!(show(&d).contains("not supported"), "{}", show(&d));
}

/// G18's kin (B): `sum_iter(v.clone().into_iter())`, a bound's Item
/// matched through std's IntoIterator beside its blanket impl.
#[test]
fn into_iter_as_argument() {
    let src = "fn sum_iter<I: Iterator<Item = i32>>(it: I) -> i32 { let mut s = 0; for x in it { s += x; } s }\nfn main() { let v = vec![1, 2]; let _ = sum_iter(v.clone().into_iter()); }";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
}

/// G22: a bound on a struct's or enum's parameter, checked where a value
/// is built (Copy too); a closure field's signature from the bound; a
/// Drop impl may repeat the bounds.
#[test]
fn adt_param_bounds() {
    let b = "struct B<F: Fn(i32) -> i32> { f: F }\nstruct C<T: Copy>(T);\nenum E<T: Clone> { A(T), N }\n";
    let ok = [
        "fn main() { let b = B { f: |x| x + 1 }; let _ = (b.f)(1); let _ = C(1u8); let _: E<u8> = E::N; }",
        "struct W<I: Iterator>(I);\nimpl<I: Iterator> Drop for W<I> { fn drop(&mut self) {} }\nfn main() { let _ = W(0..2); }",
    ];
    for s in ok {
        let src = cat(&[b, s]);
        assert!(codes(&src).is_empty(), "{}: {:?}", s, codes(&src));
    }
    let bad = [
        "fn main() { let _ = B { f: 5 }; }",
        "fn main() { let _ = C(String::new()); }",
        "struct S;\nfn main() { let _ = E::A(S); }",
        "struct W<I: Iterator>(I);\nimpl<I: Iterator + Clone> Drop for W<I> { fn drop(&mut self) {} }\nfn main() {}",
    ];
    for s in bad {
        let src = cat(&[b, s]);
        let c = codes(&src);
        assert!(c.iter().any(|x| x == "E0277" || x == "E0367"), "{}: {:?}", s, c);
    }
}

/// G24: a reference to a raw pointer without `as`, and `*mut` to
/// `*const`; never `&T` or `*const T` to `*mut T`.
#[test]
fn ref_to_ptr_coercion() {
    let ok = "fn f(_: *mut u8, _: *const u8) {}\nfn main() { let mut x = 1u8; let r = &mut x; f(r, r); let p: *mut u8 = r; let _: *const u8 = p; let _: *const u8 = &x; }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    for s in ["fn main() { let x = 1u8; let _: *mut u8 = &x; }", "fn main() { let x = 1u8; let p: *const u8 = &x; let _: *mut u8 = p; }"] {
        assert_eq!(codes(s), ["E0308"], "{}", s);
    }
}

/// Contract 3.8: `extern "C"` fns are FnSrc::Extern under their plain
/// name (or `#[link_name]`'s); a call needs `unsafe` (E0133); only
/// scalars and raw pointers.
#[test]
fn extern_c_decls() {
    let src = "extern \"C\" { fn abs(x: i32) -> i32; #[link_name = \"getpid\"] fn pid() -> i32; }\nunsafe fn u() -> i32 { abs(1) }\nfn main() { let _ = unsafe { abs(-1) + pid() + u() }; }";
    let (s, d) = run(src);
    assert!(d.is_empty(), "{}", show(&d));
    let s = s.unwrap();
    let ext = |n: &str| s.tcx.fns.iter().any(|f| f.kind == crate::ty::FnKind::Extern && f.symbol == n);
    assert!(ext("abs") && ext("getpid") && !ext("pid"));
    assert_eq!(codes("extern \"C\" { fn abs(x: i32) -> i32; }\nfn main() { let _ = abs(1); }"), ["E0133"]);
    let (_, d) = run("extern \"C\" { fn f(s: &str); }\nfn main() {}");
    assert!(show(&d).contains("not supported"), "{}", show(&d));
}

/// G169: a `static mut` is read and written in `unsafe` (E0133 outside,
/// rustc's message). (A plain static's assignment stays borrowck's E0594.)
#[test]
fn static_mut_unsafe() {
    assert!(codes("static mut X: u32 = 0;\nfn main() { unsafe { X += 1; let _ = X; } }").is_empty());
    assert_eq!(codes("static mut X: u32 = 0;\nfn main() { let _ = X; }"), ["E0133"]);
    assert_eq!(codes("static mut X: u32 = 0;\nfn main() { X = 1; }"), ["E0133"]);
}

/// G3a: an array's IntoIterator, by value (Item T) and by reference
/// (Item `&T`, `&mut T`), in `for`, a method call and a generic bound.
#[test]
fn array_into_iter() {
    let ok = "fn n<I: IntoIterator<Item = u8>>(_: I) {}\nfn main() { for x in [1u8] { let _: u8 = x; } let a = [2u8]; for x in &a { let _: &u8 = x; } let mut b = [3u8]; for x in &mut b { let _: &mut u8 = x; } let _: Option<u8> = a.into_iter().next(); n([4]); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    for s in ["fn main() { for x in [1u8] { let _: &u8 = x; } }", "fn main() { let a = [1u8]; for x in &a { let _: u8 = x; } }"] {
        assert_eq!(codes(s), ["E0308"], "{}", s);
    }
}

/// G34: an `as` target reaches a literal operand (or a negated one) only,
/// not an operation's operands.
#[test]
fn cast_hint_literal_only() {
    let ok = "fn main() { let d: i32 = 1; let _ = (3 - d) as u8; let mut e = 1; let _ = (e + 1) as u8; let l: i32 = 2; if e < l { e += 1; } let cp: u32 = 5; let _ = (0xE0 | cp) as u8; let _ = (cp | 0x80) as u8; let _ = (0xC0 | (cp >> 6)) as u8; }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert_eq!(codes("fn main() { let _ = -1 as u8; }"), ["E0600"]);
}

/// G35: return-position `impl Trait` is the body's type, its bound (and
/// its associated types) checked there; a recursive one is unsupported.
#[test]
fn impl_trait_return() {
    let ok = "fn ev(n: u32) -> impl Iterator<Item = u32> { (0..n).filter(|x| x % 2 == 0) }\nfn add(k: i32) -> impl Fn(i32) -> i32 { move |x| x + k }\nfn main() { let _: u32 = ev(4).sum(); let _ = add(1)(2); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert_eq!(codes("fn f() -> impl Iterator<Item = u32> { 5 }\nfn main() { f(); }"), ["E0277"]);
    assert_eq!(codes("fn f() -> impl Iterator<Item = u32> { 0u8..3 }\nfn main() { f(); }"), ["E0277"]);
}

/// G44: `-> Self` at `impl<'a> D for &'a str` is `&'a str`, not an elided
/// output lifetime (E0106). (An escape through it is borrowck's E0515.)
#[test]
fn self_ref_impl_lifetimes() {
    let ok = "trait D { fn d() -> Self; }\nimpl<'a> D for &'a str { fn d() -> Self { \"x\" } }\nfn main() { let _: &str = D::d(); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
}

/// G13: `I: ExactSizeIterator + DoubleEndedIterator` has one Item (their
/// supertrait's); two unrelated traits' `Item`s stay apart (E0308).
#[test]
fn shared_super_assoc() {
    let ok = "fn f<I: ExactSizeIterator + DoubleEndedIterator>(mut i: I) -> Option<I::Item> { let a = i.next_back(); if i.len() > 0 { i.next() } else { a } }\nfn g<I: ExactSizeIterator<Item = u8> + DoubleEndedIterator>(mut i: I) -> u8 { i.next_back().unwrap() }\nfn main() {}";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    let bad = "trait A { type Item; fn a(&self) -> Self::Item; }\ntrait B { type Item; fn b(&self) -> Self::Item; }\nfn g<T: A + B>(t: &T) { let mut x = t.a(); x = t.b(); }\nfn main() {}";
    assert_eq!(codes(bad), ["E0308"]);
}

/// G47: `use E::*` imports a struct variant for `B { x }` (a type path),
/// in an expression and a pattern; an explicit struct still shadows it.
#[test]
fn glob_struct_variant() {
    let ok = "enum E { A(u8), B { x: u8, y: u8 } }\nuse E::*;\nfn main() { let e = B { x: 2, y: 3 }; let _ = match e { A(v) => v, B { x, y } => x + y }; }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    let shadow = "enum E { B { x: u8 } }\nuse E::*;\nstruct B { y: u16 }\nfn main() { let b = B { y: 1 }; let _ = b.y; let _ = E::B { x: 1 }; }";
    assert!(codes(shadow).is_empty(), "{:?}", codes(shadow));
}

/// G49: an unmet bound on a known type that leaves its associated type
/// unknown is E0277 (rustc's), not E0282; a plain unknown stays E0282.
#[test]
fn unmet_bound_over_annotations() {
    assert_eq!(codes("struct S;\nfn main() { let x: S = \"2\".parse().unwrap(); let _ = x; }"), ["E0277"]);
    assert_eq!(codes("fn main() { let v = Vec::new(); let _ = v.len(); }"), ["E0282"]);
}

/// G58: `&x` in a const or static is x's own static data (a slice's,
/// with its length); the element type still has to match.
#[test]
fn const_refs() {
    let ok = "const A: &[u8] = &[1, 2];\nconst B: &[&str] = &[\"x\"];\nconst C: &u32 = &3;\nstatic E: &[i8] = &[];\nfn main() { let _ = (A.len(), B[0], *C, E.len()); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert!(!codes("const A: &[u8] = &[1, 'c'];\nfn main() { let _ = A; }").is_empty());
}

/// G59: a diagnostic names the checked fn's type parameters (and a
/// bound's associated type as `I::Item`), not stand-ins.
#[test]
fn param_names_in_diagnostics() {
    let (_, d) = run("struct Node<K, V> { k: K, v: V, next: Option<Box<Node<K, V>>> }\nimpl<K, V> Node<K, V> { fn f(&self) { self.next.frob(); } }\nfn main() {}");
    assert!(show(&d).contains("`Option<Box<Node<K, V>>>`"), "{}", show(&d));
    let (_, d) = run("fn f<I: Iterator>(mut i: I) { let x: u8 = i.next().unwrap(); }\nfn main() {}");
    assert!(show(&d).contains("found `I::Item`"), "{}", show(&d));
}

/// G35: a closure in the hidden type carries its captures' borrows to the
/// caller (its region slots counted once its IR is built): `lo` dying
/// before the iterator is E0597; kept alive, nothing.
#[test]
fn impl_trait_closure_borrows() {
    let f = "fn above<'a>(ks: &'a [u32], lo: &'a u32) -> impl Iterator<Item = &'a u32> + 'a { ks.iter().filter(move |k| *k >= lo) }\n";
    let bad = std::format!("{f}fn main() {{ let v = vec![1u32, 5]; let it = {{ let lo = 2; above(&v, &lo) }}; let _ = it.count(); }}");
    assert_eq!(codes_bck(&bad), ["E0597"]);
    let ok = std::format!("{f}fn main() {{ let v = vec![1u32, 5]; let lo = 2; let it = above(&v, &lo); let _ = it.count(); }}");
    assert!(codes_bck(&ok).is_empty(), "{:?}", codes_bck(&ok));
}

/// G75: `?` on `parse()` whose error type is still selection's (`<i64
/// as FromStr>::Err`) converts by From, not unifying it with the fn's.
#[test]
fn try_parse_from() {
    let ok = "use std::num::ParseIntError;\nstruct E;\nimpl From<ParseIntError> for E { fn from(_: ParseIntError) -> E { E } }\nfn f(s: &str) -> Result<i64, E> { let n: i64 = s.parse()?; Ok(n) }\nfn main() { let _ = f(\"1\"); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    let bad = "struct E;\nfn f(s: &str) -> Result<i64, E> { let n: i64 = s.parse()?; Ok(n) }\nfn main() { let _ = f(\"1\"); }";
    assert_eq!(codes(bad), ["E0277"]);
}

/// G77: patterns in fn parameters bind as a closure's; a mismatched
/// one is E0308.
#[test]
fn fn_param_patterns() {
    let ok = "struct P { x: i32 }\nfn f(&(a, b): &(i32, i32), P { x }: P) -> i32 { a + b + x }\nfn main() { let _ = f(&(1, 2), P { x: 3 }); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert_eq!(codes("fn f((a, b): u8) -> u8 { a }\nfn main() {}").first().map(|s| s.as_str()), Some("E0308"));
}

/// G35 under 2021: an `impl Trait` return captures the lifetimes its
/// bounds name (and the elided one through `&`), not the others.
#[test]
fn impl_trait_capture_2021() {
    let ok = "fn f<'a>(x: &'a [u8], y: &[u8]) -> impl Iterator<Item = u8> + 'a { let _ = y.len(); x.iter().copied() }\nfn main() { let a = [1u8]; let mut b = [2u8]; let it = f(&a, &b); b[0] = 3; let _ = it.count(); }";
    assert!(codes_bck(ok).is_empty(), "{:?}", codes_bck(ok));
    assert_eq!(codes_bck("fn f<'a>(x: &'a [u8], y: &[u8]) -> impl Iterator<Item = u8> + 'a { let _ = y.len(); x.iter().copied() }\nfn main() { let mut a = [1u8]; let b = [2u8]; let it = f(&a, &b); a[0] = 3; let _ = it.count(); }"), ["E0506"]);
    assert_eq!(codes_bck("fn e(x: &[u8]) -> impl Iterator<Item = &u8> { x.iter() }\nfn main() { let mut a = [1u8]; let it = e(&a); a[0] = 3; let _ = it.count(); }"), ["E0506"]);
}

/// G105: inherent impls with disjoint self types share a name; ones that
/// can overlap are still E0592, and a receiver no impl fits is E0599.
#[test]
fn disjoint_inherent_impls() {
    let w = "struct W<T>(T);\n";
    let ok = std::format!("{w}impl<'a, T> W<&'a T> {{ fn get(&self) {{}} }}\nimpl<'a, T> W<&'a mut T> {{ fn get(&self) {{}} }}\nimpl W<u8> {{ fn k(&self) {{}} }}\nimpl W<u16> {{ fn k(&self) {{}} }}\nfn main() {{ let mut z = 1; W(&2).get(); W(&mut z).get(); W(1u8).k(); W(1u16).k(); }}");
    assert!(codes(&ok).is_empty(), "{:?}", codes(&ok));
    assert_eq!(codes(&std::format!("{w}impl<T> W<T> {{ fn get(&self) {{}} }}\nimpl W<u8> {{ fn get(&self) {{}} }}\nfn main() {{}}")), ["E0592"]);
    assert_eq!(codes(&std::format!("{w}impl W<u8> {{ fn k(&self) {{}} }}\nfn main() {{ W(1u32).k(); }}")), ["E0599"]);
}

/// G82: associated consts in traits: declared, defaulted, read through
/// a bound, `Self` or a concrete type; rustc's codes for a missing, extra
/// or duplicate one.
#[test]
fn trait_consts() {
    let ok = "trait T { const N: u32 = 5; fn g(&self) -> u32 { Self::N + 1 } }\nstruct A; struct B<X>(X);\nimpl T for A { const N: u32 = 1; }\nimpl<X> T for B<X> {}\nfn h<Y: T>(y: &Y) -> u32 { Y::N + y.g() }\nfn main() { let a = [0u8; A::N as usize]; let _ = h(&A) + h(&B(1u8)) + <B<u8> as T>::N + a.len() as u32; }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    let pre = "trait T { const N: u32; }\nstruct A;\n";
    for (src, want) in [
        ("impl T for A {}\nfn main() {}", "E0046"),
        ("impl T for A { const N: u32 = 1; const M: u8 = 2; }\nfn main() {}", "E0407"),
        ("impl T for A { const N: u32 = 1; const N: u32 = 2; }\nfn main() {}", "E0201"),
        ("impl T for A { const N: u32 = 1; }\nfn f<X>() -> u32 { X::N }\nfn main() {}", "E0599"),
        ("impl T for A { const N: u32 = 1; }\nfn main() { let _: u8 = A::N; }", "E0308"),
    ] {
        assert_eq!(codes(&cat(&[pre, src])), [want], "{}", src);
    }
}

/// G80: calls through `&fn`, a non-capturing closure as a fn pointer, and
/// fn items meeting at one; a capturing closure is E0308 (from its IR).
#[test]
fn fn_ptr_coercions() {
    let ok = "fn a(x: u8) -> u8 { x }\nfn b(x: u8) -> u8 { x + 1 }\nfn ap(f: &fn(u8) -> u8) -> u8 { f(1) }\nfn main() { let f: fn(u8) -> u8 = |x| x * 2; let v = [a, b, |x| x]; let _ = ap(&f) + v[2](3) + (&v[0])(1); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert_eq!(codes("fn main() { let k = 1u8; let f: fn(u8) -> u8 = |x| x + k; let _ = f(1); }"), ["E0308"]);
    assert_eq!(codes("fn main() { let r = &3u8; r(1); }"), ["E0618"]);
}

/// G83: `#[cfg]` on items and statements is evaluated: `cfg(test)` and
/// `cfg(not(test))` twins are not E0428, a test module isn't checked.
#[test]
fn cfg_items() {
    let ok = "#[cfg(test)]\nfn f() -> u8 { 1 }\n#[cfg(not(test))]\nfn f() -> u8 { 2 }\n#[cfg(test)]\nmod tests { fn t() { nope(); } }\nfn main() { #[cfg(windows)]\nlet x = 1u8;\n#[cfg(unix)]\nlet x = 2u8;\nlet _ = f() + x; }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert_eq!(codes("#[cfg(unix)]\nfn f() {}\n#[cfg(target_os = \"linux\")]\nfn f() {}\nfn main() {}"), ["E0428"]);
}

/// `as` between an integer and a thin raw pointer, both ways; a fat one
/// (`*const [u8]`) is E0606, as in rustc.
#[test]
fn int_ptr_casts() {
    let ok = "fn main() { let x = 1u8; let p = &x as *const u8; let a = p as usize; let _ = a as *mut i32; let _ = 0 as *const u8; let _ = p as u8; }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    for s in ["fn main() { let s = [1u8]; let p = &s[..] as *const [u8]; let _ = p as usize; }", "fn main() { let _ = 0usize as *const [u8]; }", "fn main() { let _ = 0 as *const str; }"] {
        assert_eq!(codes(s), ["E0606"], "{}", s);
    }
}

/// G25 (L): a blanket impl beside a direct one doesn't overlap when its
/// bound fails at the direct one's type and no other crate could add the
/// impl (a local trait or type, an Fn trait); `T: Copy` beside char does.
#[test]
fn coherence_negative_bounds() {
    let ok = [
        "trait Pat { fn hit(&mut self, c: char) -> bool; }\nimpl Pat for char { fn hit(&mut self, c: char) -> bool { *self == c } }\nimpl<F: FnMut(char) -> bool> Pat for F { fn hit(&mut self, c: char) -> bool { self(c) } }\nfn main() {}",
        "trait Tr {} trait Other {} impl Tr for char {} impl<T: Other> Tr for T {}\nfn main() {}",
        "trait Tr {} impl Tr for char {} impl<F: Fn()> Tr for F {}\nfn main() {}",
        "struct S;\ntrait Tr {} impl<T: Clone> Tr for T {} impl Tr for S {}\nfn main() {}",
    ];
    for s in ok {
        assert!(codes(s).is_empty(), "{}: {:?}", s, codes(s));
    }
    let bad = [
        "trait Tr {} impl Tr for char {} impl<T: Copy> Tr for T {}\nfn main() {}",
        "trait Tr {} trait Other {} impl Other for char {} impl Tr for char {} impl<T: Other> Tr for T {}\nfn main() {}",
        "#[derive(Clone)] struct S;\ntrait Tr {} impl<T: Clone> Tr for T {} impl Tr for S {}\nfn main() {}",
    ];
    for s in bad {
        assert_eq!(codes(s), ["E0119"], "{}", s);
    }
}

/// A writer for the io tests: std's io::Write (std/io.rs).
const IO_STUB: &str = "use std::io;
struct Buf(Vec<u8>);
impl io::Write for Buf {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { let mut i = 0; while i < b.len() { self.0.push(b[i]); i += 1; } Ok(b.len()) }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
";

/// Contract 3.5.3: `write!`/`writeln!` into an io::Write through
/// FmtAdapter (`sink_write`, each piece its write_str), typed
/// io::Result<()>: on a W, a `&mut W`, and a generic `W: io::Write`.
#[test]
fn io_write_adapter() {
    let main = "fn put<W: io::Write>(w: &mut W, n: i32) -> io::Result<()> { writeln!(w, \"n={} {:?}\", n, \"q\")?; write!(w, \"!\") }
fn main() {
    let mut b = Buf(Vec::new());
    let r: io::Result<()> = write!(b, \"{}-{:>3}\", 1, 2);
    let _ = r;
    let m = &mut b;
    let _ = writeln!(m, \"x\");
    let _ = put(&mut b, 7);
    println!(\"{}\", b.0.len());
}";
    let src = cat(&[IO_STUB, main]);
    let out = ir(&src);
    assert!(out.contains("rs.std.rt.sink_write"), "{}", out);
    // not an io::Write, nor a String or a Formatter
    let (_, d) = run(&cat(&[IO_STUB, "fn main() { let mut x = 5u8; let _ = write!(x, \"a\"); }"]));
    assert!(show(&d).contains("not supported"), "{}", show(&d));
    // `?` on it in a fn returning fmt::Result: the io::Error isn't a fmt::Error
    let c = codes(&cat(&[IO_STUB, "fn f(b: &mut Buf) -> std::fmt::Result { write!(b, \"a\")?; Ok(()) }\nfn main() {}"]));
    assert_eq!(c, ["E0277"]);
}

/// G26: an adapter's Item through a bound's pattern (Copied's `Item = &T`,
/// FilterMap's `Option<B>`), and a method call's projected result known
/// before what follows is checked (Z's adapter-item, copied-adapter,
/// filtermap-map; B's rev().next()).
#[test]
fn adapter_items() {
    for src in [
        "fn main() { let n = (0u32..5).take(2).map(|x| x as u8).count(); }",
        "fn main() { let n = (0u32..5).map(|x| x).map(|y| y as u8).count(); }",
        "fn main() { let w: Vec<u64> = vec![1, 2, 3]; let n = w.iter().copied().take(2).count(); }",
        "fn main() { let w: Vec<u64> = vec![1, 2, 3]; let n = w.iter().cloned().map(|x| x + 1).count(); }",
        "fn main() { let n = (0u64..3).filter_map(|x| Some(x)).map(|y| y as u8).count(); }",
        "fn main() { let v = vec![1, 2]; let x = v.iter().rev().next(); }",
        "fn main() { for x in (0u8..3).rev() { let _ = x as u16; } }",
        "fn main() { let w = vec![1, 2]; let mut it = w.iter().take(2); while let Some(x) = it.next() { let _ = *x; } }",
    ] {
        assert!(codes(src).is_empty(), "{}: {:?}", src, codes(src));
    }
}

/// G27 (B): a closure whose body ends in an `if` without `else` returns
/// `()` (rustc's `else { () }`), known before the call.
#[test]
fn closure_if_without_else() {
    for src in [
        "fn main() { let c = |x: i32| { if x > 0 { } }; c(1); }",
        "fn main() { let c = |x: i32| if x > 0 { }; c(1); }",
        "fn main() { let mut acc = 0; let mut best = 0; let mut update = |x: i32| { acc += x; if x > best { best = x; } }; update(3); update(1); }",
        "fn f() -> i32 { let r = if true { 1 } else { 2 }; r }\nfn main() { let _ = f(); }",
    ] {
        assert!(codes(src).is_empty(), "{}: {:?}", src, codes(src));
    }
    assert!(!codes("fn main() { let x: i32 = if true { 1 }; }").is_empty());
}

/// G28 (L): `&A == &B` through `A: PartialEq<B>` past equal references;
/// pointees with no such impl are still rejected.
#[test]
fn ref_eq_mixed_pointees() {
    let ok = "fn main() { let s = String::from(\"a\"); let t: &str = \"a\"; let _ = (&s == t, &s == &t, \"a\" == &s, &s != \"b\"); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert!(!codes("fn main() { let a = 1u8; let b = \"x\"; let _ = &a == &b; }").is_empty());
}

/// G9 (L): coherence compares two impls' headers with each impl's own
/// parameters: `Ext<T> for V<T>` beside `Ext<&T> for V<T>` don't overlap
/// (T = &T can't hold); `Tr for V<T>` beside `Tr for V<u8>` do.
#[test]
fn coherence_params_apart() {
    let ok = "trait Ext<A> { fn ext(&mut self, a: A); }\nstruct V<T>(T);\nimpl<T> Ext<T> for V<T> { fn ext(&mut self, a: T) {} }\nimpl<'a, T: Copy + 'a> Ext<&'a T> for V<T> { fn ext(&mut self, a: &'a T) {} }\nfn main() { let mut v = V(1u8); v.ext(2u8); v.ext(&3u8); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    for bad in ["trait Tr {}\nstruct V<T>(T);\nimpl<T> Tr for V<T> {}\nimpl Tr for V<u8> {}\nfn main() {}", "trait Tr {}\nimpl<T> Tr for (T, T) {}\nimpl<U> Tr for (U, u8) {}\nfn main() {}"] {
        assert_eq!(codes(bad), ["E0119"], "{}", bad);
    }
}

/// G134 (L): overlap with both headers unified: `Conv<T> for T` beside
/// `impl<E: MyErr> Conv<E> for Bx` meet only at E = Bx, and `Bx: MyErr`
/// fails; with `impl MyErr for Bx` they conflict.
#[test]
fn coherence_unified_bounds() {
    let base = "trait MyErr {}\ntrait Conv<T> { fn conv(t: T) -> Self; }\nimpl<T> Conv<T> for T { fn conv(t: T) -> T { t } }\nstruct Bx(u32);\nimpl<E: MyErr> Conv<E> for Bx { fn conv(_: E) -> Bx { Bx(1) } }\nfn main() {}\n";
    assert!(codes(base).is_empty(), "{:?}", codes(base));
    assert_eq!(codes(&std::format!("impl MyErr for Bx {{}}\n{base}")), ["E0119"]);
    // std's own case, all local as when std is compiled: `From<E: Error>
    // for Box<dyn Error>` beside `From<T> for T`, `From<String>`, `From<&str>`
    let boxed = "use std::fmt;\ntrait Error: fmt::Debug + fmt::Display {}\ntrait Fr<T> { fn fr(t: T) -> Self; }\nimpl<T> Fr<T> for T { fn fr(t: T) -> T { t } }\nstruct Bx<T: ?Sized>(*const T);\nimpl<'a, E: Error + 'a> Fr<E> for Bx<dyn Error + 'a> { fn fr(_: E) -> Self { loop {} } }\nimpl Fr<String> for Bx<dyn Error> { fn fr(_: String) -> Self { loop {} } }\nimpl<'a> Fr<&'a str> for Bx<dyn Error + 'a> { fn fr(_: &'a str) -> Self { loop {} } }\nfn main() {}";
    assert!(codes(boxed).is_empty(), "{:?}", codes(boxed));
}

/// G137: `<Bx<dyn Src<Out = u32>> as Src>::Out` through `type Out =
/// I::Out` is the dyn's own `Out` (no E0282); used where `Out = i64` is
/// needed, still an error.
#[test]
fn dyn_bound_projection() {
    let base = "trait Src { type Out; fn get(&mut self) -> Option<Self::Out>; }\nstruct Bx<T: ?Sized>(Box<T>);\nimpl<I: Src + ?Sized> Src for Bx<I> { type Out = I::Out; fn get(&mut self) -> Option<I::Out> { self.0.get() } }\n";
    let ok = std::format!("{base}fn f(b: &mut Bx<dyn Src<Out = u32>>) {{ let x = b.get(); let _: Option<u32> = x; }}\nfn main() {{}}");
    assert!(codes(&ok).is_empty(), "{:?}", codes(&ok));
    let bad = std::format!("{base}fn f(b: &mut Bx<dyn Src<Out = u32>>) -> Option<i64> {{ b.get() }}\nfn main() {{}}");
    assert!(!codes(&bad).is_empty());
}

/// `&mut Vec<{integer}>: IntoIterator` beside std's blanket impl for an
/// Iterator: `impl Iterator for &mut I` needs `Vec<_>: Iterator`, which
/// fails, so the blanket impl is no candidate (rustc's nested evaluation;
/// a regression once std restored that impl).
#[test]
fn for_mut_ref_beside_blanket() {
    for src in [
        "fn main() { let mut v = vec![1]; for x in &mut v { *x += 10; } }",
        "fn f(v: &mut Vec<i32>) { for x in v { *x += 1; } }\nfn main() {}",
        "fn main() { let mut v = vec![1]; for x in &mut v { assert_eq!(x, &mut 1); } }",
    ] {
        assert!(codes(src).is_empty(), "{}: {:?}", src, codes(src));
    }
}

/// G101: a method's candidate whose impl bound fails at a parameter only
/// that bound fixes (`V: Bor<[T]>` at `St`) is no candidate: no E0034.
#[test]
fn bound_fixed_param_cands() {
    let src = "trait Bor<B: ?Sized> { fn bor(&self) -> &B; }\nstruct St; struct Ve(u8);\nimpl Bor<str> for St { fn bor(&self) -> &str { \"x\" } }\nimpl Bor<[u8]> for Ve { fn bor(&self) -> &[u8] { &[] } }\ntrait A { fn f(&self) -> usize; }\ntrait B<T> { fn f(&self) -> usize; }\nimpl<S: Bor<str>> A for [S] { fn f(&self) -> usize { 1 } }\nimpl<T: Copy, V: Bor<[T]>> B<T> for [V] { fn f(&self) -> usize { 2 } }\nfn main() { let s: &[St] = &[St]; let v: &[Ve] = &[Ve(1)]; s.f(); v.f(); }";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
}

/// G102: a trait's parameter's bound's associated type (`S::Output` of
/// `trait T<S: Cat>`): each impl's from its argument's impl; a generic
/// body's the same as its own `S: Cat`'s.
#[test]
fn trait_param_projection() {
    let src = "trait Cat { type Output; fn cat(&self) -> Self::Output; }\nimpl Cat for u8 { type Output = u16; fn cat(&self) -> u16 { 1 } }\ntrait T<S: Cat> { fn concat(&self) -> S::Output; }\nstruct Q;\nimpl T<u8> for Q { fn concat(&self) -> u16 { 7 } }\nfn g<X: T<S>, S: Cat>(x: &X) -> S::Output { x.concat() }\nfn h<S: Cat, X: T<S>>(x: &X, s: &S) -> S::Output { if true { x.concat() } else { s.cat() } }\nfn main() { let a: u16 = Q.concat(); let b: u16 = g::<Q, u8>(&Q); let c: u16 = h(&Q, &1u8); }";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
    // (then E0053: the unknown Output is `()`)
    assert_eq!(codes("trait Cat { type Output; }\ntrait T<S: Cat> { fn concat(&self) -> S::Output; }\nstruct Q;\nimpl T<i32> for Q { fn concat(&self) -> u16 { 7 } }\nfn main() {}")[0], "E0277");
}

/// 3.4: `dyn Trait` types: object safety (E0038 per rule), E0191, E0225,
/// an unsizing whose bound fails (E0277) and a dyn by value (E0277).
#[test]
fn dyn_types() {
    let tr = "trait Sh { fn area(&self) -> u32; }\nstruct Q;\nimpl Sh for Q { fn area(&self) -> u32 { 1 } }\nstruct R;\n";
    let ok = std::format!("{tr}trait Ok {{ fn g<T>(&self, t: T) where Self: Sized; fn n() -> u32 where Self: Sized; fn v(self); fn r(&mut self) -> u32; }}\nfn f(_: &dyn Ok, a: &(dyn Sh + 'static)) -> u32 {{ a.area() }}\nfn main() {{ let s: &dyn Sh = &Q; s.area(); f2(&Q); }}\nfn f2(s: &dyn Sh) {{}}");
    assert!(codes(&ok).is_empty(), "{:?}", codes(&ok));
    for (t, code) in [
        ("trait G { fn g<T>(&self, t: T); }", "E0038"),
        ("trait G { fn c(&self) -> Self; }", "E0038"),
        ("trait G { fn c(&self, o: &Self); }", "E0038"),
        ("trait G { fn n() -> u32; }", "E0038"),
        ("trait G { const X: u32; }", "E0038"),
        ("trait G: Sub {} trait Sub { fn g<T>(&self, t: T); }", "E0038"),
        ("trait G { type I; fn i(&self) -> Self::I; }", "E0191"),
    ] {
        let src = std::format!("{t}\nfn f(_: &dyn G) {{}}\nfn main() {{}}");
        assert_eq!(codes(&src), [code], "{t}");
    }
    assert_eq!(codes(&std::format!("{tr}trait T2 {{}}\nfn f(_: &(dyn Sh + T2)) {{}}\nfn main() {{}}")), ["E0225"]);
    assert_eq!(codes(&std::format!("{tr}fn main() {{ let _s: &dyn Sh = &R; }}")), ["E0277"]);
    assert_eq!(codes(&std::format!("{tr}fn f(_s: dyn Sh) {{}}\nfn main() {{}}")), ["E0277"]);
}

/// G65: str's and char's to_uppercase/to_lowercase are core's full
/// Unicode mapping here (rsc6/std rejects them, W2: an ASCII-only one was
/// a silent wrong answer), so the calls are accepted, the ASCII forms too.
#[test]
fn std_case_mapping_full_unicode() {
    let ok = "fn main() { let _ = \"Wörld\".to_uppercase(); let _ = \"ß\".to_lowercase(); let s = String::from(\"Ab\"); let _ = s.to_uppercase(); let _ = 'ö'.to_uppercase(); let _ = 'Ö'.to_lowercase(); let _ = \"ab\".to_ascii_uppercase(); let mut b = b'x'; b.make_ascii_uppercase(); }";
    assert_eq!(codes(ok), Vec::<String>::new());
}

/// G209: a fn's const parameter: turbofish (a literal or the caller's
/// own), the arguments' arrays or the expected type decide it; nothing
/// deciding it is E0282, two lengths E0308 (the variable shown `_`).
#[test]
fn const_fn_params() {
    let fs = "fn len<const N: usize>() -> usize { N }\nfn z<const N: usize>() -> [u8; N] { [0; N] }\nfn s<const N: usize>(a: [u32; N], _: [u32; N]) -> u32 { a[0] + len::<N>() as u32 }\n";
    let ok = std::format!("{fs}fn main() {{ let _ = len::<3>(); let _: [u8; 4] = z(); let _ = z::<2>(); let _ = s([1, 2], [3, 4]); }}");
    assert!(codes(&ok).is_empty(), "{:?}", codes(&ok));
    for (m, code) in [("let _ = z();", "E0282"), ("let _ = len();", "E0282"), ("let _: [u8; 3] = z::<4>();", "E0308"), ("let _ = s([1, 2], [3]);", "E0308"), ("let _ = len::<1, 2>();", "E0107")] {
        assert_eq!(codes(&std::format!("{fs}fn main() {{ {m} }}")), [code], "{m}");
    }
    let (_, d) = run(&std::format!("{fs}fn main() {{ let _ = s([1, 2], &[3][..]); }}"));
    assert!(show(&d).contains("[u32; _]"), "{}", show(&d));
}

/// G215: `.clone()` of an iterator holding a closure, at the method's
/// probe before the closure's capture analysis (a debug_assert): Clone
/// when its captures are Copy; a `&mut` capture is E0277 after it.
#[test]
fn clone_pending_closure() {
    let ok = "fn main() { let v = [1u8, 2]; let k = 3u8; let it = v.iter().map(move |x| x + k); let _ = it.clone(); let f = |a: u8| a + k; let _ = f.clone(); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    let bad = "fn main() { let v = [1u8, 2]; let mut n = 0u32; let it = v.iter().map(|x| { n += 1; *x }); let _ = it.clone(); }";
    assert!(codes(bad).first().is_some_and(|c| c == "E0277"), "{:?}", codes(bad));
    // (G217: captures Clone, not Copy: Clone too)
    let ok = "fn main() { let s = String::from(\"a\"); let f = move || s.len(); let g = f.clone(); let _ = f() + g(); let v = [1usize]; let w = vec![2usize]; let _ = v.iter().map(move |x| x + w[0]).clone(); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
}

/// G218: of several impls that unify, those whose where-clauses may hold
/// (two levels): TryFrom's blanket `U: Into<T>` can't at `[u8; 0]:
/// TryFrom<Vec<_>>`, so Vec's impl decides the element type.
#[test]
fn winnow_by_where_clauses() {
    let ok = "use std::convert::{TryFrom, TryInto};\nfn main() { let _e: [u8; 0] = Vec::new().try_into().unwrap(); let _f: [u16; 2] = Vec::from([1, 2]).try_into().unwrap(); let _g = <[u16; 1]>::try_from(Vec::new()); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
}

/// G226: `extern "C" fn` definitions and `extern "C" fn(..)` pointer types
/// of scalars (fn pointers too); others still unsupported.
#[test]
fn extern_c_fn_defs() {
    let ok = "extern \"C\" { fn signal(s: i32, h: extern \"C\" fn(i32)) -> usize; }\nextern \"C\" fn on(_s: i32) {}\nextern fn bare() -> u8 { 1 }\nfn main() { let f: extern \"C\" fn(i32) = on; f(1); let _ = bare(); unsafe { signal(10, on); } }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    for (src, what) in [
        ("extern \"C\" fn s(_x: String) {}\nfn main() {}", "aren't scalars"),
        ("fn f(_g: extern \"C\" fn(String)) {}\nfn main() {}", "aren't scalars"),
        ("extern \"system\" fn s() {}\nfn main() {}", "an `extern` function"),
    ] {
        let (_, d) = run(src);
        assert!(show(&d).contains(what) && show(&d).contains("not supported"), "{src}:\n{}", show(&d));
    }
}

/// G232: a fn item or a fn pointer `as` an integer or a thin raw pointer
/// (its address); not back (`0usize as fn()`), not a closure.
#[test]
fn fn_item_cast() {
    let ok = "extern \"C\" fn h(_: i32) {}\nfn g() {}\nfn main() { let _ = h as usize; let _ = g as u64; let f: fn() = g; let _ = f as usize; let _ = f as *const (); let _ = g as *const u8; }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert_eq!(codes("fn main() { let _ = 0usize as fn(); }"), ["E0606"]);
    assert_eq!(codes("fn main() { let c = || 1; let _ = c as usize; }"), ["E0605"]);
}

/// G234: a struct ending in str or a slice is unsized: a pointer to it is
/// fat (cast from `*const str`, not to or from an integer).
#[test]
fn unsized_newtype() {
    let ok = "struct P { inner: str }\nstruct Q { n: u32, p: P }\nfn main() { let s = \"ab\"; let p = unsafe { &*(s as *const str as *const P) }; let _ = &p.inner; let _ = p as *const P as *const u8 as usize; let q = unsafe { &*(s as *const str as *const Q) }; let _ = q.p.inner.len(); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    assert_eq!(codes("struct P { inner: [u8] }\nfn f(p: &P) -> usize { p as *const P as usize }\nfn main() {}"), ["E0606"]);
    // (Q ends in P: unsized too)
    assert_eq!(codes("struct P { inner: [u8] }\nstruct Q { n: u8, p: P }\nfn main() { let _ = 0usize as *const Q; }"), ["E0606"]);
}

/// G235: `#[repr(C)]` and an integer repr are accepted (a repr'd enum can
/// cross an `extern "C"` signature); packed, align(N) and 64-bit tags are
/// not supported (errors, not a silently different layout).
#[test]
fn repr_attrs() {
    let ok = "#[repr(C)]\nstruct S { a: u8, b: u32 }\n#[repr(C)]\nenum W { A, B }\n#[repr(u16)]\nenum T { X = 3 }\n#[repr(transparent)]\nstruct F(i32);\nextern \"C\" { fn lseek(fd: i32, off: i64, w: W) -> i64; }\nfn main() { let _ = S { a: 1, b: 2 }; let _ = T::X; let _ = F(1); let _ = unsafe { lseek(0, 0, W::B) }; }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
    for r in ["packed", "align(8)", "u64", "C, packed"] {
        let src = ["#[repr(", r, ")]\nstruct S { a: u8, b: u32 }\nfn main() {}"].concat();
        assert_eq!(codes(&src), ["-"], "{}", r);
    }
    // a Rust-repr enum still can't cross into C
    assert_eq!(codes("enum E { A }\nextern \"C\" { fn f(e: E); }\nfn main() {}"), ["-"]);
}

/// G241: Send and Sync are markers every type meets: bounds, where
/// clauses, supertraits and `unsafe impl` (a no-op), and their imports.
#[test]
fn send_sync_markers() {
    let ok = "use std::marker::Send;\ntrait J: Send + Sync {}\nstruct P(*mut u8);\nunsafe impl Send for P {}\nunsafe impl Sync for P {}\nimpl J for P {}\nfn f<T: Send + 'static>(t: T) -> T where T: Sync { t }\nfn main() { let _ = f(P(core::ptr::null_mut())); let _: Box<dyn J + Send> = Box::new(P(core::ptr::null_mut())); }";
    assert!(codes(ok).is_empty(), "{:?}", codes(ok));
}
