//@ milestone: M3
//@ expect: accept
// Reborrows: &mut *r for a call, then r again.
fn bump(x: &mut i32) {
    *x += 1;
}

fn main() {
    let mut a = 1;
    let r = &mut a;
    bump(&mut *r);
    bump(r);
    *r += 10;
    println!("{}", a);
}
