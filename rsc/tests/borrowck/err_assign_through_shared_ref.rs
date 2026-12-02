//@ milestone: M3
//@ expect: E0594
// Assigning through a shared reference.
fn set(x: &i32) {
    *x = 5;
}

fn main() {
    let a = 1;
    set(&a);
    println!("{}", a);
}
