//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/expr-match-panic-all.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// When all branches of a match expression result in panic, the entire
// match expression results in panic.

pub fn main() {
    let _x =
        match true {
          true => { 10 }
          false => { match true { true => { panic!() } false => { panic!() } } }
        };
}
