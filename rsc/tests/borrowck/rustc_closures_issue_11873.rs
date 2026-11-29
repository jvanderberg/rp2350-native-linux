//@ milestone: M6
//@ expect: E0505
// From rustc's tests/ui/closures/issue-11873.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut v = vec![1];
    let mut f = || v.push(2);
    let _w = v;

    f();
}
