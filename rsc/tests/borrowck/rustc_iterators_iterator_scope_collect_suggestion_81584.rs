//@ milestone: M6
//@ expect: E0515
// From rustc's tests/ui/iterators/iterator-scope-collect-suggestion-81584.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/81584
fn main() {
        let _ = vec![vec![0, 1], vec![2]]
            .into_iter()
            .map(|y| y.iter().map(|x| x + 1))
            .collect::<Vec<_>>();
}
