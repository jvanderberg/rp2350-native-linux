//! Semantic analysis tests: the corpus analyzes to valid IR (the
//! validator runs on every body in debug builds), type errors carry
//! rustc's codes, and IR snapshots.

extern crate std;

use std::string::String;
use std::vec::Vec;

use super::*;
use crate::syntax::Edition;

fn opts() -> Options {
    Options { edition: Edition::E2021, overflow_checks: true }
}

pub fn run(src: &str) -> (Option<Crate>, Vec<Diag>) {
    let mut diags = Vec::new();
    let c = analyze("t.rs", src.as_bytes().to_vec(), opts(), &mut diags);
    (c, diags)
}

fn codes(src: &str) -> Vec<String> {
    let (_, d) = run(src);
    d.iter().map(|d| String::from(d.code.unwrap_or("-"))).collect()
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
fn hello_snapshot() {
    let got = ir("fn main() {\n    let n = 6 * 7;\n    println!(\"Hello: {}\", n);\n}\n");
    let want = "\
fn rs.main() -> () {
    let _0: ();
    let _1: i32; // n
    let _2: (i32, bool);
    let _3: ();
    let _4: i32;
    let _5: i32;
    let _6: i32;

    bb0: {
        StorageLive(_1);
        StorageLive(_2);
        _2 = CheckedMul(const 6_i32, const 7_i32);
        assert(!move _2.1, Overflow(Mul)) -> bb1;
    }

    bb1: {
        _1 = move _2.0;
        StorageLive(_3);
        StorageLive(_4);
        _4 = rs_write(const &rs_stdout, const \"Hello: \") -> bb2;
    }

    bb2: {
        StorageLive(_5);
        _5 = rs_fmt_i32(const &rs_stdout, const &rs_spec_display, copy _1) -> bb3;
    }

    bb3: {
        StorageLive(_6);
        _6 = rs_write(const &rs_stdout, const \"\\n\") -> bb4;
    }

    bb4: {
        _3 = const ();
        StorageDead(_6);
        StorageDead(_5);
        StorageDead(_4);
        StorageDead(_3);
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}

fn rs_user_main() -> i32 {
    let _0: i32;
    let _1: ();

    bb0: {
        StorageLive(_1);
        _1 = rs.main() -> bb1;
    }

    bb1: {
        _0 = const 0_i32;
        StorageDead(_1);
        return;
    }
}
";
    assert_eq!(got, want, "got:\n{}", got);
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
    assert_eq!(codes("fn f<T>(x: T) {} fn main() {}"), ["-"]);
    assert_eq!(codes("fn main() { let o = Some(1); let Some(x) = o; }"), ["E0005"]);
    assert_eq!(codes("fn f() -> Option<i32> { let r: Result<i32, i32> = Ok(1); let x = r?; Some(x) } fn main() {}"), ["E0277"]);
    assert_eq!(codes("struct S; fn main() { println!(\"{}\", S); }"), ["E0277"]);
    assert_eq!(codes("fn main() { let x = 300u8; }"), ["-"]);
}

#[test]
fn no_main() {
    assert_eq!(codes("fn f() {}"), ["E0601"]);
}
