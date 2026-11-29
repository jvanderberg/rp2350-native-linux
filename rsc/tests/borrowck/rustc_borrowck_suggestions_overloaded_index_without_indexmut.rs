//@ milestone: M5
//@ expect: E0596
//@ known: S: inline `const { &String::new() }` lowered as a block, not a 'static constant (E0515)
// From rustc's tests/ui/borrowck/suggestions/overloaded-index-without-indexmut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
use std::ops::Index;

struct MyType;
impl Index<usize> for MyType {
    type Output = String;
    fn index(&self, _idx: usize) -> &String {
        const { &String::new() }
    }
}

fn main() {
    let x = MyType;
    let y = &x[0];
    y.push_str("");
}
