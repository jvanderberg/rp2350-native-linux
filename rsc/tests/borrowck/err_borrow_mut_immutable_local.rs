//@ milestone: M3
//@ expect: E0596
// `&mut` of an immutable local.
fn bump(x: &mut i32) {
    *x += 1;
}

fn main() {
    let x = 1;
    bump(&mut x);
    println!("{}", x);
}
