//@ milestone: M6
// Values with the same rows share one subtree (G221, Z's
// rsc-bloat-method-guards): `43 | 65 if g` at a later field, or two
// ranges apart, lower g once. Each value still runs it once, with its
// own bindings.
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq)]
struct Pair {
    a: i32,
    b: i32,
}

fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}

fn f(t: (Pair, [i8; 3], u8), n: &Cell<u32>) -> u32 {
    match t {
        (Pair { a: 0xd, b: 1 }, _, x @ (43 | 65)) if call0(|| { n.set(n.get() + 1); x != 65 || t.1[0] > 0 }) => x as u32,
        (Pair { a: 0xd, .. }, _, 43 | 65 | 70) => 2,
        (_, _, 79..=96) => 4,
        _ => 6,
    }
}

fn g(k: u32, n: &Cell<u32>) -> u32 {
    match k {
        x @ (1..=3 | 10..=12 | 40..=41) if { n.set(n.get() + 1); x % 2 == 1 } => 100 + x,
        5..=11 => 1,
        _ => 0,
    }
}

fn main() {
    let n = Cell::new(0);
    let p = Pair { a: 0xd, b: 1 };
    let r = [
        f((p, [1, 0, 0], 43), &n),
        f((p, [1, 0, 0], 65), &n),
        f((p, [-1, 0, 0], 65), &n),
        f((p, [0; 3], 70), &n),
        f((Pair { a: 0xd, b: 2 }, [0; 3], 43), &n),
        f((Pair { a: 1, b: 1 }, [0; 3], 80), &n),
        f((p, [0; 3], 7), &n),
    ];
    println!("{:?} {}", r, n.get());
    let m = Cell::new(0);
    let mut out = Vec::new();
    for k in vec![0, 1, 2, 3, 4, 6, 10, 11, 12, 13, 40, 41, 42] {
        out.push(g(k, &m));
    }
    println!("{:?} {}", out, m.get());
}
