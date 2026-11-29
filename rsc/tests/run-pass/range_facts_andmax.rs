//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `x & 0xff` of a u8 can be 255: `+ 1` is checked.
fn f(x: u8) -> u8 {
    let y = x & 0xff;
    y + 1
}

fn main() {
    println!("{}", f(254));
    println!("{}", f(255));
}
