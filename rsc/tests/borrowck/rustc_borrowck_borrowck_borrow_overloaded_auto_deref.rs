//@ milestone: M5
//@ expect: E0594,E0596
// From rustc's tests/ui/borrowck/borrowck-borrow-overloaded-auto-deref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test how overloaded deref interacts with borrows when only
// Deref and not DerefMut is implemented.

use std::ops::Deref;
use std::rc::Rc;

struct Point {
    x: isize,
    y: isize
}

impl Point {
    fn get(&self) -> (isize, isize) {
        (self.x, self.y)
    }

    fn set(&mut self, x: isize, y: isize) {
        self.x = x;
        self.y = y;
    }

    fn x_ref(&self) -> &isize {
        &self.x
    }

    fn y_mut(&mut self) -> &mut isize {
        &mut self.y
    }
}

fn deref_imm_field(x: Rc<Point>) {
    let __isize = &x.y;
}

fn deref_mut_field1(x: Rc<Point>) {
    let __isize = &mut x.y;
}

fn deref_mut_field2(mut x: Rc<Point>) {
    let __isize = &mut x.y;
}

fn deref_extend_field(x: &Rc<Point>) -> &isize {
    &x.y
}

fn deref_extend_mut_field1(x: &Rc<Point>) -> &mut isize {
    &mut x.y
}

fn deref_extend_mut_field2(x: &mut Rc<Point>) -> &mut isize {
    &mut x.y
}

fn assign_field1<'a>(x: Rc<Point>) {
    x.y = 3;
}

fn assign_field2<'a>(x: &'a Rc<Point>) {
    x.y = 3;
}

fn assign_field3<'a>(x: &'a mut Rc<Point>) {
    x.y = 3;
}

fn deref_imm_method(x: Rc<Point>) {
    let __isize = x.get();
}

fn deref_mut_method1(x: Rc<Point>) {
    x.set(0, 0);
}

fn deref_mut_method2(mut x: Rc<Point>) {
    x.set(0, 0);
}

fn deref_extend_method(x: &Rc<Point>) -> &isize {
    x.x_ref()
}

fn deref_extend_mut_method1(x: &Rc<Point>) -> &mut isize {
    x.y_mut()
}

fn deref_extend_mut_method2(x: &mut Rc<Point>) -> &mut isize {
    x.y_mut()
}

fn assign_method1<'a>(x: Rc<Point>) {
    *x.y_mut() = 3;
}

fn assign_method2<'a>(x: &'a Rc<Point>) {
    *x.y_mut() = 3;
}

fn assign_method3<'a>(x: &'a mut Rc<Point>) {
    *x.y_mut() = 3;
}

pub fn main() {}
