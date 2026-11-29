//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-beginning-vert.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum Foo {
    A,
    B,
    C,
    D,
    E,
}
use Foo::*;

fn main() {
    for foo in &[A, B, C, D, E] {
        match *foo {
            | A => println!("A"),
            | B | C if 1 < 2 => println!("BC!"),
            | D if let 1 = 1 => println!("D!"),
            | _ => {},
        }
    }
}
