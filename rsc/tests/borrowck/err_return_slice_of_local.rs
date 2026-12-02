//@ milestone: M3
//@ expect: E0515
// Returning a slice of a local array.
fn make() -> &'static [i32] {
    let a = [1, 2, 3];
    &a[..2]
}

fn main() {
    println!("{:?}", make());
}
