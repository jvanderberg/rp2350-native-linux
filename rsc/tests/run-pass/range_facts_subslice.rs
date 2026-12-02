//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: a subslice's length isn't its parent's.
fn f(a: &[u8], k: usize) {
    let s = &a[..k];
    for i in 0..a.len() {
        println!("{}", s[i]);
    }
}

fn main() {
    f(&[1, 2, 3, 4, 5], 3);
}
