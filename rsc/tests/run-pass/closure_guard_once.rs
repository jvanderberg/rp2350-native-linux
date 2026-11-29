//@ milestone: M6
// A guard is built once (Z's rsc-bloat-guard-closure-dup): a range arm
// with a guard beside overlapping arms. Each value runs the guard (and
// its closure) once, as rustc's match does.
use std::cell::Cell;

fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}

fn f(k: u32, n: &Cell<u32>) -> u32 {
    match k {
        p @ 0..=99 if call0(|| { n.set(n.get() + 1); p % 3 }) == 0 => 0,
        3..=53 => 1,
        6..=56 => 2,
        9..=59 => 3,
        12..=62 => 4,
        _ => 9,
    }
}

fn g(k: i32, n: &Cell<u32>) -> u32 {
    match k {
        0..=9 => 1,
        x @ 5..=15 if { n.set(n.get() + 1); x % 2 == 0 } => 2,
        x @ 12..=20 if { n.set(n.get() + 10); x > 14 } => 3,
        -5..=30 => 4,
        _ => 5,
    }
}

fn main() {
    let n = Cell::new(0);
    let mut out = Vec::new();
    for k in vec![0, 4, 7, 10, 55, 60, 99, 100, 200] {
        out.push(f(k, &n));
    }
    println!("{:?} {}", out, n.get());
    let m = Cell::new(0);
    let mut out = Vec::new();
    for k in vec![-6, -1, 3, 6, 11, 12, 13, 16, 25, 31] {
        out.push(g(k, &m));
    }
    println!("{:?} {}", out, m.get());
}
