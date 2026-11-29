//@ milestone: M5
//@ expect: E0502,E0506
// From rustc's tests/ui/borrowck/borrowck-closures-mut-and-imm.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Tests that two closures cannot simultaneously have mutable
// and immutable access to the variable. Issue #6801.

fn get(x: &isize) -> isize {
    *x
}

fn set(x: &mut isize) {
    *x = 4;
}



fn a() {
    let mut x = 3;
    let c1 = || x = 4;
    let c2 = || x * 5;
    drop(c1);
}

fn b() {
    let mut x = 3;
    let c1 = || set(&mut x);
    let c2 = || get(&x);
    drop(c1);
}

fn c() {
    let mut x = 3;
    let c1 = || set(&mut x);
    let c2 = || x * 5;
    drop(c1);
}

fn d() {
    let mut x = 3;
    let c2 = || x * 5;
    x = 5;
    drop(c2);
}

fn e() {
    let mut x = 3;
    let c1 = || get(&x);
    x = 5;
    drop(c1);
}

fn f() {
    let mut x: Box<_> = Box::new(3);
    let c1 = || get(&*x);
    *x = 5;
    drop(c1);
}

fn g() {
    struct Foo {
        f: Box<isize>
    }

    let mut x: Box<_> = Box::new(Foo { f: Box::new(3) });
    let c1 = || get(&*x.f);
    *x.f = 5;
    drop(c1);
}

fn h() {
    struct Foo {
        f: Box<isize>
    }

    let mut x: Box<_> = Box::new(Foo { f: Box::new(3) });
    let c1 = || get(&*x.f);
    let c2 = || *x.f = 5;
    drop(c1);
}

fn main() {
}
