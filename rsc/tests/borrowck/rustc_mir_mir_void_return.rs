//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/mir/mir_void_return.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn mir() -> (){
    let x = 1;
    let mut y = 0;
    while  y < x {
        y += 1
    }
}

pub fn main() {
    mir();
}
