//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `x & 7` into [_; 7]: checked (7 can be the index).
fn f(x: usize) -> u32 {
    let b = [1u32, 2, 3, 4, 5, 6, 7];
    b[x & 7]
}

fn main() {
    for x in 0..9 {
        println!("{}", f(x));
    }
}
