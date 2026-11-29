//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/let-else/let-else-irrefutable-152938.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for https://github.com/rust-lang/rust/issues/152938
// The irrefutable `let...else` diagnostic should explain that the pattern
// always matches and point at the `else` block for removal.

pub fn say_hello(name: Option<String>) {
    let name_str = Some(name) else { return; };
    drop(name_str);
}

fn main() {}
