//@ milestone: M6
// The closures note's accepted probes (docs/rsc-m6-closures-borrowck.md
// 1.1), end to end: disjoint captures, unique captures through an
// immutable `r: &mut`, NLL ending a closure's loans at its last call,
// FnMut through `&mut`, a Copy closure passed twice, two closures on
// disjoint fields, a `move` of a Copy field while another is borrowed,
// and a captured reference read out before the variable changes.

struct Point {
    x: i32,
    y: i32,
    n: i32,
}

fn twice<F: FnMut()>(f: &mut F) {
    f();
    f();
}

fn apply<F: Fn(i32) -> i32>(f: F, v: i32) -> i32 {
    f(v)
}

fn main() {
    // probe 1: `x.1` captured, `x.0` assigned while the closure lives
    let mut t = (1, 2);
    let mut inc = || t.1 += 1;
    t.0 = 5;
    inc();
    println!("{} {}", t.0, t.1);

    // probes 4 and 10: `(*r).0` captured uniquely, `(*r).1` borrowed
    let mut u = (1, 2);
    let r = &mut u;
    let mut set = || (*r).0 = 30;
    let second = &(*r).1;
    set();
    println!("{}", second);
    println!("{}", u.0);

    // probe 9: `*r = ..` with `r` not `mut`
    let mut w = (1, 2);
    {
        let r = &mut w;
        let mut c = || *r = (3, 4);
        c();
    }
    println!("{} {}", w.0, w.1);

    // NLL: the closure's loan ends at its last call
    let mut count = 0;
    let mut bump = || count += 1;
    bump();
    bump();
    count += 10;
    println!("{}", count);

    // FnMut through `&mut`
    let mut total = 0;
    let mut add = || total += 5;
    twice(&mut add);
    twice(&mut add);
    println!("{}", total);

    // a Copy closure (it captures `&k`) passed by value twice
    let k = 3;
    let mul = |v| v * k;
    println!("{} {}", apply(mul, 2), apply(mul, 5));

    // probes 12 and 19: closures on disjoint fields, another field held
    let mut p = Point { x: 1, y: 2, n: 0 };
    let held = &p.y;
    let mut fx = || p.x += 100;
    let mut fnn = || p.n += 7;
    fx();
    fnn();
    fx();
    println!("{} {} {}", held, p.x, p.n);

    // probe 14: `move` copies the Copy field `q.n`; `q.y` stays borrowed
    let q = Point { x: 4, y: 5, n: 6 };
    let qy = &q.y;
    let getn = move || q.n * 2;
    println!("{} {} {}", getn(), qy, q.x);

    // a closure returning its capture's reference, read before `g` changes
    let mut g = 10;
    let rd = || &g;
    let gv = *rd();
    g += 1;
    println!("{} {}", gv, g);
}
