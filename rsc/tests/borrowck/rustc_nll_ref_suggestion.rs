//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/nll/ref-suggestion.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x = vec![1];
    let y = x;
    x;

    let x = vec![1];
    let mut y = x;
    x;

    let x = (Some(vec![1]), ());

    match x {
        (Some(y), ()) => {},
        _ => {},
    }
    x;
}
