//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/issue-58053.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let i = &3;

    let f = |x: &i32| -> &i32 { x };
    let j = f(i);

    let g = |x: &i32| { x };
    let k = g(i);
}
