//@ milestone: M3
//@ expect: E0499
// The same place passed as two `&mut` arguments.
fn add(a: &mut i32, b: &mut i32) {
    *a += *b;
}

fn main() {
    let mut x = 1;
    add(&mut x, &mut x);
    println!("{}", x);
}
