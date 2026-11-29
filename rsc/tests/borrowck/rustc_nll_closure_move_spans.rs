//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/nll/closure-move-spans.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// check that moves due to a closure capture give a special note
#![allow(unused_variables, unused_must_use, dead_code)]

fn move_after_move(x: String) {
    || x;
    let y = x;
}

fn borrow_after_move(x: String) {
    || x;
    let y = &x;
}

fn borrow_mut_after_move(mut x: String) {
    || x;
    let y = &mut x;
}

fn fn_ref<F: Fn()>(f: F) -> F { f }
fn fn_mut<F: FnMut()>(f: F) -> F { f }

fn main() {}
