//@ milestone: M5
//@ expect: E0594,E0596
// From rustc's tests/ui/borrowck/mutability-errors.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// All the possible mutability error cases.

#![allow(unused)]

type MakeRef = fn() -> &'static (i32,);
type MakePtr = fn() -> *const (i32,);

fn named_ref(x: &(i32,)) {
    *x = (1,);
    x.0 = 1;
    &mut *x;
    &mut x.0;
}

fn unnamed_ref(f: MakeRef) {
    *f() = (1,);
    f().0 = 1;
    &mut *f();
    &mut f().0;
}

unsafe fn named_ptr(x: *const (i32,)) {
    *x = (1,);
    (*x).0 = 1;
    &mut *x;
    &mut (*x).0;
}

unsafe fn unnamed_ptr(f: MakePtr) {
    *f() = (1,);
    (*f()).0 = 1;
    &mut *f();
    &mut (*f()).0;
}

fn fn_ref<F: Fn()>(f: F) -> F { f }

fn ref_closure(mut x: (i32,)) {
    fn_ref(|| {
        x = (1,);
        x.0 = 1;
        &mut x;
        &mut x.0;
    });
    fn_ref(move || {
        x = (1,);
        x.0 = 1;
        &mut x;
        &mut x.0;
    });
}

fn imm_local(x: (i32,)) {
    &mut x;
    &mut x.0;
}

fn imm_capture(x: (i32,)) {
    || {
        x = (1,);
        x.0 = 1;
        &mut x;
        &mut x.0;
    };
    move || {
        x = (1,);
        x.0 = 1;
        &mut x;
        &mut x.0;
    };
}

static X: (i32,) = (0,);

fn imm_static() {
    X = (1,);
    X.0 = 1;
    &mut X;
    &mut X.0;
}

fn main() {}
