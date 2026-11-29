//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/borrowck/suggest-ref-mut-issue-118596.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let y = Some(0);
    if let Some(x) = y {
        x = 2;
    }

    let mut arr = [1, 2, 3];
    let [x, ref xs_hold @ ..] = arr;
    x = 0;
    eprintln!("{:?}", arr);
}
