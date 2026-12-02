//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/classes-self-referential.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
#![allow(non_camel_case_types)]



struct kitten {
    cat: Option<cat>,
}

fn kitten(cat: Option<cat>) -> kitten {
    kitten {
        cat: cat
    }
}

type cat = Box<kitten>;

pub fn main() {}
