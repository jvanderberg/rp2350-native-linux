//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/elided-lifetime-in-param-pat.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct S<T> {
    _t: T,
}

fn f(S::<&i8> { .. }: S<&i8>) {}

fn main() {
    f(S { _t: &42_i8 });
}
