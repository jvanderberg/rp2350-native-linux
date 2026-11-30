//@ milestone: M5
//@ expect: E0507,E0596
// From rustc's tests/ui/borrowck/suggest-as-ref-on-mut-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// This is not exactly right, yet.

// Ideally we should be suggesting `as_mut` for the first case,
// and suggesting to change `as_ref` to `as_mut` in the second.

fn x(cb: &mut Option<&mut dyn FnMut()>) {
    cb.map(|cb| cb());
}

fn x2(cb: &mut Option<&mut dyn FnMut()>) {
    cb.as_ref().map(|cb| cb());
}

fn main() {}
