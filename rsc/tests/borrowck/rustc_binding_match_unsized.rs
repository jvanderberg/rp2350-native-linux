//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-unsized.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let data: &'static str = "Hello, World!";
    match data {
        &ref xs => {
            assert_eq!(data, xs);
        }
    }
}
