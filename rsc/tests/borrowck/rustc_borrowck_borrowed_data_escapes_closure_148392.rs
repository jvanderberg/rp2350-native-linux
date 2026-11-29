//@ milestone: M5
//@ expect: E0521
// From rustc's tests/ui/borrowck/borrowed-data-escapes-closure-148392.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test for issue #148392
// Provides helpful explanations even for anonymous references
// under the scenario of escaping closure

#![allow(unused)]

fn main() {
    let a = 0;
    let mut b = None;
    move || {
        b = Some(&a);
    };
}
