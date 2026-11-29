//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/lifetimes/return-reference-local-variable-13497.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/13497

fn read_lines_borrowed<'a>() -> Vec<&'a str> {
    let rawLines: Vec<String> = vec!["foo  ".to_string(), "  bar".to_string()];
    rawLines
        .iter()
        .map(|l| l.trim())
        .collect()
}

fn main() {}
