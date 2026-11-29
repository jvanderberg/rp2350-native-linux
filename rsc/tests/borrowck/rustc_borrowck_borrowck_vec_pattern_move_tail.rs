//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/borrowck-vec-pattern-move-tail.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut a = [1, 2, 3, 4];
    let t = match a {
        [1, 2, ref tail @ ..] => tail,
        _ => unreachable!()
    };
    println!("t[0]: {}", t[0]);
    a[2] = 0;
    println!("t[0]: {}", t[0]);
    t[0];
}
