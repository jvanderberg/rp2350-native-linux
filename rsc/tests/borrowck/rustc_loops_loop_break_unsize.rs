//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/loops/loop-break-unsize.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #62312

fn main() {
    let _ = loop {
        break Box::new(()) as Box<dyn Send>;
    };
}
