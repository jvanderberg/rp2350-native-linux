//@ milestone: M3
//@ expect: E0597
// A `let` annotated with the signature's lifetime borrowing a local.
fn f<'a>(x: &'a i32) -> i32 {
    let local = *x + 1;
    let y: &'a i32 = &local;
    *y
}

fn main() {
    println!("{}", f(&1));
}
