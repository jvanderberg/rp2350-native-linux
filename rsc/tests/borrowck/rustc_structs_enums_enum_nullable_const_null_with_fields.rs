//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/enum-nullable-const-null-with-fields.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
static C: Result<(), Box<isize>> = Ok(());

// This is because of yet another bad assertion (ICE) about the null side of a nullable enum.
// So we won't actually compile if the bug is present, but we check the value in main anyway.

pub fn main() {
    assert!(C.is_ok());
}
