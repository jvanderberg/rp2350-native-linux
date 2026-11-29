//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/borrowck/borrow-of-moved-value-in-for-loop-61108.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/61108
fn main() {
    let mut bad_letters = vec!['e', 't', 'o', 'i'];
    for l in bad_letters {
        // something here
    }
    bad_letters.push('s');
}
