//@ milestone: M3
//@ expect: accept
// NLL: the shared borrow is dead before the mutable one.
fn bump(x: &mut i32) {
    *x += 1;
}

fn main() {
    let mut a = 1;
    let r = &a;
    println!("{}", r);
    bump(&mut a);
    println!("{}", a);
}
