//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `j != 1` is no fact for `j - 1`.
fn f(j: usize) -> usize {
    if j != 1 {
        return j - 1;
    }
    7
}

fn main() {
    println!("{}", f(1));
    println!("{}", f(3));
    println!("{}", f(0));
}
