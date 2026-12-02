//@ milestone: M6
//@ expect: E0382
// From rustc's tests/ui/closures/closure-move-use-after-move-diagnostic.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for <https://github.com/rust-lang/rust/issues/24357>
struct NoCopy;
fn main() {
    let x = NoCopy;
    let f = move || {
        let y = x;
    };
    let z = x;
}
