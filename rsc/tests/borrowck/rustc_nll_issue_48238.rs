//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/issue-48238.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for issue #48238

fn use_val<'a>(val: &'a u8) -> &'a u8 {
    val
}

fn main() {
    let orig: u8 = 5;
    move || use_val(&orig);
}
