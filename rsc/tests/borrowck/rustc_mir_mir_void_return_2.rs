//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/mir/mir_void_return_2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn nil() {}

fn mir(){
    nil()
}

pub fn main() {
    mir();
}
