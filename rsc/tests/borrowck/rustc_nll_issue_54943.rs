//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/issue-54943.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo<T: 'static>() { }

fn boo<'a>() {
    return;

    let x = foo::<&'a u32>();
}

fn main() {}
