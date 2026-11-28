//@ milestone: M3
//@ expect: accept
// A function returning two disjoint borrows in a tuple.
struct P {
    a: i32,
    b: i32,
}

fn both(p: &mut P) -> (&mut i32, &mut i32) {
    (&mut p.a, &mut p.b)
}

fn main() {
    let mut p = P { a: 1, b: 2 };
    let (x, y) = both(&mut p);
    *x += *y;
    *y += 1;
    println!("{} {}", p.a, p.b);
}
