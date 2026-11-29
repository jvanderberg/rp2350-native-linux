//@ milestone: M6
//@ expect: E0597
// From rustc's tests/ui/closures/issue-113087.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn some_fn<'a>(_: &'a i32, _: impl FnOnce(&'a i32)) {}

fn main() {
    let some_closure = |_| {};

    for a in [1] {
        some_fn(&a, |c| {
            some_closure(c);
        });
    }
}
