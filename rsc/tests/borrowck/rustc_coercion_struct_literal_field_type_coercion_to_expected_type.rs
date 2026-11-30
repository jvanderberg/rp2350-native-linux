//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/struct-literal-field-type-coercion-to-expected-type.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test to check that literal expressions in a struct field can be coerced to the
//! expected field type, including block expressions.
//!
//! Issue: <https://github.com/rust-lang/rust/issues/31260>


pub struct Struct<K: 'static> {
    pub field: K,
}

static STRUCT: Struct<&'static [u8]> = Struct { field: { &[1] } };

static STRUCT2: Struct<&'static [u8]> = Struct { field: &[1] };

fn main() {}
