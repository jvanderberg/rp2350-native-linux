//@ milestone: M6
//@ expect: E0382
// From rustc's tests/ui/closures/issue-10398.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x: Box<_> = Box::new(1);
    let f = move|| {
        let _a = x;
        drop(x);
    };
    f();
}
