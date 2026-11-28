//@ milestone: M3
//@ expect: accept
// Copying values out from behind a reference is not a move.
#[derive(Clone, Copy)]
struct P {
    x: i32,
    y: i32,
}

fn main() {
    let p = P { x: 1, y: 2 };
    let r = &p;
    let q = *r;
    let x = r.x;
    println!("{} {} {}", q.y, x, p.x);
}
