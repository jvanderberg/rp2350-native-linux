//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-infer-borrow-scope-view.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn view<T>(x: &[T]) -> &[T] {x}

pub fn main() {
    let v = vec![1, 2, 3];
    let x = view(&v);
    let y = view(x);
    assert!((v[0] == x[0]) && (v[0] == y[0]));
}
