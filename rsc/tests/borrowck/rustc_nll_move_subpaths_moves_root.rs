//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/nll/move-subpaths-moves-root.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x = (vec![1, 2, 3], );
    drop(x.0);
    drop(x);
}
