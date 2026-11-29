//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `x <= 255` of a u8 is no fact for `x + 1`.
fn f(x: u8) -> u8 {
    if x <= 255 {
        return x + 1;
    }
    0
}

fn main() {
    println!("{}", f(254));
    println!("{}", f(255));
}
