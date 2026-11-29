//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/old-closure-fn-coerce.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_braces)]

fn force<F>(f: F) -> isize where F: FnOnce() -> isize { return f(); }

pub fn main() {
    fn f() -> isize { return 7; }
    assert_eq!(force(f), 7);
    let g = {||force(f)};
    assert_eq!(g(), 7);
}
