//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/rfc-3627-match-ergonomics-2024/min_match_ergonomics_success.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(incomplete_features)]

fn main() {}

// Tests type equality in a way that avoids coercing `&&T` to `&T`.
trait Eq<T> {}
impl<T> Eq<T> for T {}
fn assert_type_eq<T, U: Eq<T>>(_: T, _: U) {}

#[derive(Copy, Clone)]
struct T;

fn test() {
    let (x,) = &(&T,);
    assert_type_eq(x, &&T);
}
