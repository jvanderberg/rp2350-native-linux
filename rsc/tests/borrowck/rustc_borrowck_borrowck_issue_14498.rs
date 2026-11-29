//@ milestone: M5
//@ expect: E0506,E0594
//@ known: E: the E0594 for `***p = 2` through `&Box<&mut _>` is lost in Box deref lowering
// From rustc's tests/ui/borrowck/borrowck-issue-14498.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// This tests that we can't modify Box<&mut T> contents while they
// are borrowed (#14498).
//
// Also includes tests of the errors reported when the Box in question
// is immutable (#14270).



struct A { a: isize }
struct B<'a> { a: Box<&'a mut isize> }

fn indirect_write_to_imm_box() {
    let mut x: isize = 1;
    let y: Box<_> = Box::new(&mut x);
    let p = &y;
    ***p = 2;
    drop(p);
}

fn borrow_in_var_from_var() {
    let mut x: isize = 1;
    let mut y: Box<_> = Box::new(&mut x);
    let p = &y;
    let q = &***p;
    **y = 2;
    drop(p);
    drop(q);
}

fn borrow_in_var_from_var_via_imm_box() {
    let mut x: isize = 1;
    let y: Box<_> = Box::new(&mut x);
    let p = &y;
    let q = &***p;
    **y = 2;
    drop(p);
    drop(q);
}

fn borrow_in_var_from_field() {
    let mut x = A { a: 1 };
    let mut y: Box<_> = Box::new(&mut x.a);
    let p = &y;
    let q = &***p;
    **y = 2;
    drop(p);
    drop(q);
}

fn borrow_in_var_from_field_via_imm_box() {
    let mut x = A { a: 1 };
    let y: Box<_> = Box::new(&mut x.a);
    let p = &y;
    let q = &***p;
    **y = 2;
    drop(p);
    drop(q);
}

fn borrow_in_field_from_var() {
    let mut x: isize = 1;
    let mut y = B { a: Box::new(&mut x) };
    let p = &y.a;
    let q = &***p;
    **y.a = 2;
    drop(p);
    drop(q);
}

fn borrow_in_field_from_var_via_imm_box() {
    let mut x: isize = 1;
    let y = B { a: Box::new(&mut x) };
    let p = &y.a;
    let q = &***p;
    **y.a = 2;
    drop(p);
    drop(q);
}

fn borrow_in_field_from_field() {
    let mut x = A { a: 1 };
    let mut y = B { a: Box::new(&mut x.a) };
    let p = &y.a;
    let q = &***p;
    **y.a = 2;
    drop(p);
    drop(q);
}

fn borrow_in_field_from_field_via_imm_box() {
    let mut x = A { a: 1 };
    let y = B { a: Box::new(&mut x.a) };
    let p = &y.a;
    let q = &***p;
    **y.a = 2;
    drop(p);
    drop(q);
}

fn main() {
    indirect_write_to_imm_box();
    borrow_in_var_from_var();
    borrow_in_var_from_var_via_imm_box();
    borrow_in_var_from_field();
    borrow_in_var_from_field_via_imm_box();
    borrow_in_field_from_var();
    borrow_in_field_from_var_via_imm_box();
    borrow_in_field_from_field();
    borrow_in_field_from_field_via_imm_box();
}
