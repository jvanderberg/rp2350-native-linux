//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/regions/regions-pattern-typing-issue-19552.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn assert_static<T: 'static>(_t: T) {}

fn main() {
    let line = String::new();
    match [&*line] {
        [ word ] => { assert_static(word); }
    }
}
