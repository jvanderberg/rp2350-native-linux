//@ milestone: M3
//@ expect: E0384
// Assigning to an immutable parameter.
fn f(n: i32) -> i32 {
    n = n + 1;
    n
}

fn main() {
    println!("{}", f(1));
}
