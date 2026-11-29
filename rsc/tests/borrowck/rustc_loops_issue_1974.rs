//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/loops/issue-1974.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Issue 1974
// Don't double free the condition allocation

pub fn main() {
    let s = "hej".to_string();
    while s != "".to_string() {
        return;
    }
}
