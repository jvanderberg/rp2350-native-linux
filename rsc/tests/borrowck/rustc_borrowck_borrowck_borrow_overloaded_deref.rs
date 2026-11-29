//@ milestone: M5
//@ expect: E0594,E0596
// From rustc's tests/ui/borrowck/borrowck-borrow-overloaded-deref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test how overloaded deref interacts with borrows when only
// Deref and not DerefMut is implemented.

use std::ops::Deref;
use std::rc::Rc;

fn deref_imm(x: Rc<isize>) {
    let __isize = &*x;
}

fn deref_mut1(x: Rc<isize>) {
    let __isize = &mut *x;
}

fn deref_mut2(mut x: Rc<isize>) {
    let __isize = &mut *x;
}

fn deref_extend<'a>(x: &'a Rc<isize>) -> &'a isize {
    &**x
}

fn deref_extend_mut1<'a>(x: &'a Rc<isize>) -> &'a mut isize {
    &mut **x
}

fn deref_extend_mut2<'a>(x: &'a mut Rc<isize>) -> &'a mut isize {
    &mut **x
}

fn assign1<'a>(x: Rc<isize>) {
    *x = 3;
}

fn assign2<'a>(x: &'a Rc<isize>) {
    **x = 3;
}

fn assign3<'a>(x: &'a mut Rc<isize>) {
    **x = 3;
}

pub fn main() {}
