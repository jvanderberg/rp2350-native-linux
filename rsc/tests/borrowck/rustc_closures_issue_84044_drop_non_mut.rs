//@ milestone: M6
//@ expect: E0596
// From rustc's tests/ui/closures/issue-84044-drop-non-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// #84044: This used to ICE.

fn main() {
    let f = || {};
    drop(&mut f);
}
