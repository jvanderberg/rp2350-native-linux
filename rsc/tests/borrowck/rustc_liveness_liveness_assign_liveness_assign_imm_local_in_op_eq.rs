//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/liveness/liveness-assign/liveness-assign-imm-local-in-op-eq.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test() {
    let v: isize;
    v = 2;
    v += 1;
    v.clone();
}

fn main() {
}
