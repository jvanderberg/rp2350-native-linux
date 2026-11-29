//@ milestone: M5
//@ expect: E0381,E0594
// From rustc's tests/ui/borrowck/reassignment_immutable_fields_twice.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// This should never be allowed -- since `x` is not `mut`, so `x.0`
// cannot be assigned twice.

fn var_then_field() {
    let x: (u32, u32);
    x = (22, 44);
    x.0 = 1;
}

fn same_field_twice() {
    let x: (u32, u32);
    x.0 = 1;
    x.0 = 22;
    x.1 = 44;
}

fn main() { }
