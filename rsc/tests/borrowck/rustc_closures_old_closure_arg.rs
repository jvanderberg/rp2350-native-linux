//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/old-closure-arg.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check usage and precedence of block arguments in expressions:
pub fn main() {
    let v = vec![-1.0f64, 0.0, 1.0, 2.0, 3.0];

    // Statement form does not require parentheses:
    for i in &v {
        println!("{}", *i);
    }

}
