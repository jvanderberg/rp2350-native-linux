//@ milestone: M5
//@ expect: E0509
// From rustc's tests/ui/borrowck/borrowck-move-out-of-tuple-struct-with-dtor.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused)]
struct S(String);
impl Drop for S {
    fn drop(&mut self) { }
}

fn move_in_match() {
    match S("foo".to_string()) {
        S(_s) => {}
    }
}

fn move_in_let() {
    let S(_s) = S("foo".to_string());
}

fn move_in_fn_arg(S(_s): S) {
}

fn main() {}
