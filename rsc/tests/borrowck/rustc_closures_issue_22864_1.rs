//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/issue-22864-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    struct Fun<F>(F);
    let f = Fun(|x| 3*x);
    let Fun(g) = f;
    println!("{:?}",g(4));
}
