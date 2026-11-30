//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/coerce-reborrow-multi-arg.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test<T>(_a: T, _b: T) {}

fn main() {
    test(&7, &7);
    test(&7, &mut 7);
    test::<&i32>(&mut 7, &7);
    test::<&i32>(&mut 7, &mut 7);
}
