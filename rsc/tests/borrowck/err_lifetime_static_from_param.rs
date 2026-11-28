//@ milestone: M3
//@ expect: reject
// Returning a parameter's borrow as `'static`.
fn keep(x: &i32) -> &'static i32 {
    x
}

fn main() {
    let a = 1;
    println!("{}", keep(&a));
}
