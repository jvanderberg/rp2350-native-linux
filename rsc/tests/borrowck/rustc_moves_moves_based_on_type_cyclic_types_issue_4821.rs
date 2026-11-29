//@ milestone: M5
//@ expect: E0382
//@ known: E: a move out of a Box field (E0507 for rustc's E0382); Box moves not in M5
// From rustc's tests/ui/moves/moves-based-on-type-cyclic-types-issue-4821.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test for a subtle failure computing kinds of cyclic types, in which
// temporary kinds wound up being stored in a cache and used later.
// See rustc::ty::type_contents() for more information.


struct List { key: isize, next: Option<Box<List>> }

fn foo(node: Box<List>) -> isize {
    let r = match node.next {
        Some(right) => consume(right),
        None => 0
    };
    consume(node) + r
}

fn consume(v: Box<List>) -> isize {
    v.key
}

fn main() {}
