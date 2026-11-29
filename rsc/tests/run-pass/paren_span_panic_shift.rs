//@ milestone: M2
// A shift overflow inside parens reports the `(`.
fn f(x: i32, a: u32) -> i32 {
    let y = 1 + (x >> a);
    y
}

fn main() {
    println!("{}", f(1, 20));
    println!("{}", f(-2147483647, 40));
}
