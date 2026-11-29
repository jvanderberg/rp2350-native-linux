//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-uninit-ref-chain.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct S<X, Y> {
    x: X,
    y: Y,
}

fn main() {
    let x: &&Box<i32>;
    let _y = &**x;

    let x: &&S<i32, i32>;
    let _y = &**x;

    let x: &&i32;
    let _y = &**x;


    let mut a: S<i32, i32>;
    a.x = 0;
    let _b = &a.x;

    let mut a: S<&&i32, &&i32>;
    a.x = &&0;
    let _b = &**a.x;


    let mut a: S<i32, i32>;
    a.x = 0;
    let _b = &a.y;

    let mut a: S<&&i32, &&i32>;
    a.x = &&0;
    let _b = &**a.y;
}
