//@ milestone: M6
//@ expect: E0596
// From rustc's tests/ui/closures/issue-80313-mutable-borrow-in-move-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut my_var = false;
    let callback = move || {
        &mut my_var;
    };
    callback();
}
