//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `x % 8` into [_; 4]: checked.
fn f(x: usize) -> u32 {
    let b = [1u32, 2, 3, 4];
    b[x % 8]
}

fn main() {
    for x in 0..8 {
        println!("{}", f(x));
    }
}
