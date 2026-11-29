//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `j >= 0` is no fact for `j - 1`: j = 0 panics.
fn f(j: usize) -> usize {
    if j >= 0 {
        return j - 1;
    }
    7
}

fn main() {
    println!("{}", f(2));
    println!("{}", f(0));
}
