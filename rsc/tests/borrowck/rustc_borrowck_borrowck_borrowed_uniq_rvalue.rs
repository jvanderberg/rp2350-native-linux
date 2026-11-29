//@ milestone: M5
//@ expect: E0716
// From rustc's tests/ui/borrowck/borrowck-borrowed-uniq-rvalue.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
use std::collections::HashMap;

fn main() {
    let tmp: Box<_>;
    let mut buggy_map: HashMap<usize, &usize> = HashMap::new();
    buggy_map.insert(42, &*Box::new(1));

    // but it is ok if we use a temporary
    tmp = Box::new(2);
    buggy_map.insert(43, &*tmp);
}
