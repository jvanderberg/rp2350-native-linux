//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/fn-pattern-expected-type-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let v : &[(isize,isize)] = &[ (1, 2), (3, 4), (5, 6) ];
    for &(x, y) in v {
        println!("{}", y);
        println!("{}", x);
    }
}
