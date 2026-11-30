//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/pattern/bindings-after-at/bind-by-move-no-subbindings-fun-param.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// See issue #12534.

fn main() {}

struct A(Box<u8>);

fn f(a @ A(u): A) -> Box<u8> {
    drop(a);
    u
}
