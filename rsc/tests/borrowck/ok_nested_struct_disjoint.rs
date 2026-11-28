//@ milestone: M3
//@ expect: accept
// Disjoint paths through nested structs.
struct In {
    x: i32,
    y: i32,
}

struct Out {
    p: In,
    q: In,
}

fn main() {
    let mut o = Out { p: In { x: 1, y: 2 }, q: In { x: 3, y: 4 } };
    let a = &mut o.p.x;
    let b = &mut o.p.y;
    let c = &o.q;
    *a += c.x;
    *b += c.y;
    println!("{} {}", o.p.x, o.p.y);
}
