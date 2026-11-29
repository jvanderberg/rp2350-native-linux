//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `i += 2` after `i < n`: a[i] is checked.
fn main() {
    let a = [10, 20, 30, 40, 50, 60];
    let n = a.len();
    let mut i = 1;
    while i < n {
        i += 2;
        println!("{}", a[i]);
    }
}
