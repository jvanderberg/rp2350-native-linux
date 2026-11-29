//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/liveness/liveness-assign/liveness-assign-imm-local-with-drop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test() {
    let b = Box::new(1);
    drop(b);
    b = Box::new(2);
    drop(b);
}

fn main() {
}
