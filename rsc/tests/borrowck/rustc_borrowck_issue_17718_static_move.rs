//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/issue-17718-static-move.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo;
const INIT: Foo = Foo;
static FOO: Foo = INIT;

fn main() {
    let _a = FOO;
}
