//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/liveness-loop-break.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test() {
    let v;
    loop {
        v = 3;
        break;
    }
    println!("{}", v);
}

pub fn main() {
    test();
}
