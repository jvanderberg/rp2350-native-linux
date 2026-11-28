//@ milestone: M3
//@ expect: E0597
// A `let` annotated `&'static` borrowing a local.
fn main() {
    let x = 5;
    let r: &'static i32 = &x;
    println!("{}", r);
}
