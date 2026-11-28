//@ milestone: M3
//@ expect: E0515
// Arithmetic on an argument isn't a constant: not promoted.
fn plus_one(x: i32) -> &'static i32 {
    &(x + 1)
}

fn main() {
    println!("{}", plus_one(1));
}
