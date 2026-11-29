//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/borrowck/do-not-suggest-adding-move-when-closure-is-already-marked-as-move.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut vec: Vec<i32> = Vec::new();
    let closure = move || {
        vec.clear();
        let mut iter = vec.iter();
        move || { iter.next() }
    };
}
