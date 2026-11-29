//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-pattern-bindings.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let value = Some(1);
    assert_eq!(match value {
        ref a @ Some(_) => a,
        ref b @ None => b
    }, &Some(1));
    assert_eq!(match value {
        ref c @ Some(_) => c,
        ref b @ None => b
    }, &Some(1));
    assert_eq!(match "foobarbaz" {
        b @ _ => b
    }, "foobarbaz");
    let a @ _ = "foobarbaz";
    assert_eq!(a, "foobarbaz");
    let value = Some(true);
    let ref a @ _ = value;
    assert_eq!(a, &Some(true));
}
