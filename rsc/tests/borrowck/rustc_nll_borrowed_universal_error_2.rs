//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/nll/borrowed-universal-error-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo<'a>(x: &'a (u32,)) -> &'a u32 {
    let v = 22;
    &v
}

fn main() {}
