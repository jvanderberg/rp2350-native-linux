//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `j > 0 || flag` is no fact for `j - 1`: the || merge keeps both sides.
fn f(j: u32, flag: bool) -> u32 {
    if j > 0 || flag {
        return j - 1;
    }
    7
}

fn main() {
    println!("{}", f(3, false));
    println!("{}", f(0, false));
    println!("{}", f(0, true));
}
