//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/borrowck/issue-45199.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test_drop_replace() {
    let b: Box<isize>;
    b = Box::new(1);
    b = Box::new(2);
}

fn test_call() {
    let b = Box::new(1);
    b = Box::new(2);
}

fn test_args(b: Box<i32>) {
    b = Box::new(2);
}

fn main() {}
