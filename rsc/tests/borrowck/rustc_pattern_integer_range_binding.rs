//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/integer-range-binding.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let -2147483648..=2147483647 = 1;
    let 0..=255 = 0u8;
    let -128..=127 = 0i8;
    let '\u{0000}'..='\u{10FFFF}' = 'v';
}
