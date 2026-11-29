//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/closure_promotion.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x: &'static _ = &|| { let z = 3; z };
}
