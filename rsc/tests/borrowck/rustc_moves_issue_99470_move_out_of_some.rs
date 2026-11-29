//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/moves/issue-99470-move-out-of-some.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x: &Option<Box<i32>> = &Some(Box::new(0));

    match x {
        &Some(_y) => (),
        &None => (),
    }
}
