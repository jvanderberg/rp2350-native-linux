//@ milestone: M3
//@ expect: E0502
fn bump(x: &mut i32) {
    *x += 1;
}

fn main() {
    let mut a = 1;
    let r = &a;
    bump(&mut a);
    println!("{}", r);
}
