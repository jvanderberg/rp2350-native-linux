//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/loops/issue-82916.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct S(i32);

fn foo(x: Vec<S>) {
    for y in x {

    }
    let z = x;
}

fn main() {}
