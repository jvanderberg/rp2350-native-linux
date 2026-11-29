//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/issue-50731.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum Void {}
fn foo(_: Result<(Void, u32), (Void, String)>) {}
fn main() {
    let _: fn(_) = foo;
}
