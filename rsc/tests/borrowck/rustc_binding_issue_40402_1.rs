//@ milestone: M5
//@ expect: E0507
//@ known: E: Vec indexing lowered as built-in slice indexing (E0508), rustc's is the overloaded Index (E0507)
// From rustc's tests/ui/binding/issue-40402-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that we do not suggest `ref f` here in the `main()` function.
struct Foo {
    pub v: Vec<String>,
}

fn main() {
    let mut f = Foo { v: Vec::new() };
    f.v.push("hello".to_string());
    let e = f.v[0];
}
