//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/borrowck/borrow-checker-lifetime-error-46471.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/46471
fn main() {
    let y = {
        let mut z = 0;
        &mut z
    };
    println!("{}", y);
}
