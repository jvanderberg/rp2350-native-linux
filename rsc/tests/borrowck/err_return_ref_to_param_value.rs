//@ milestone: M3
//@ expect: E0515
// Returning a reference to a by-value parameter.
fn first(a: [i32; 2]) -> &'static i32 {
    &a[0]
}

fn main() {
    println!("{}", first([1, 2]));
}
