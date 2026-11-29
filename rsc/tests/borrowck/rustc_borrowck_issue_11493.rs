//@ milestone: M5
//@ expect: E0716
// From rustc's tests/ui/borrowck/issue-11493.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn id<T>(x: T) -> T { x }

fn main() {
    let x = Some(3);
    let y = x.as_ref().unwrap_or(&id(5));
    let _ = &y;
}
