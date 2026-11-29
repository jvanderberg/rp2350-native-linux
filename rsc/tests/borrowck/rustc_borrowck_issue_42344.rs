//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/issue-42344.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
static TAB: [&mut [u8]; 0] = [];

pub unsafe fn test() {
    TAB[0].iter_mut();
}

pub fn main() {}
