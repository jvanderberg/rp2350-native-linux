//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/incorrect-loan-error-on-local-update-5550.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/5550
#![allow(unused_assignments)]

pub fn main() {
    let s: String = "foobar".to_string();
    let mut t: &str = &s;
    t = &t[0..3]; // for master: str::view(t, 0, 3) maybe
}
