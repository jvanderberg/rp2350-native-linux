//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/user-annotations/issue-54124.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test<'a>() {
    let _:fn(&()) = |_:&'a ()| {};
}

fn main() {
    test();
}
