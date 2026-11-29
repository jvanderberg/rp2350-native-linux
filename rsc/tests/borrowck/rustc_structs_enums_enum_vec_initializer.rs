//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/enum-vec-initializer.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum Flopsy {
    Bunny = 2
}

const BAR:usize = Flopsy::Bunny as usize;
const BAR2:usize = BAR;

pub fn main() {
    let _v = [0;  Flopsy::Bunny as usize];
    let _v = [0;  BAR];
    let _v = [0;  BAR2];
    const BAR3:usize = BAR2;
    let _v = [0;  BAR3];
}
