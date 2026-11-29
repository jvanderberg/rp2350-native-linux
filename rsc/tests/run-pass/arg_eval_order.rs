//@ milestone: M2
// Call arguments are evaluated in order, each read when it is reached: a
// later argument that writes the place an earlier one read doesn't change
// what is passed (fuzz: wrong-output-arg-eval-order).
fn g(a: u32, b: u32) -> u32 {
    a * 10 + b
}

fn bump(x: &mut u32) -> u32 {
    *x += 5;
    0
}

fn main() {
    let mut x = 1;
    println!("{}", g(x, { x = 5; 0 }));
    let mut y = 1;
    println!("{}", g(y, bump(&mut y)));
    let mut p = (1u32, 2u32);
    println!("{}", g(p.0, { p.0 = 7; 0 }));
    println!("{} {} {}", x, y, p.0);
    // a later inert argument: read at the call, as before
    let q = 3;
    println!("{}", g(q, q));
}
