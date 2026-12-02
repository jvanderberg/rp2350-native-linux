//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/mir/mir_codegen_spike1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// A simple spike test for MIR version of codegen.

fn sum(x: i32, y: i32) -> i32 {
    x + y
}

fn main() {
    let x = sum(22, 44);
    assert_eq!(x, 66);
    println!("sum()={:?}", x);
}
