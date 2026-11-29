//@ milestone: M5
//@ expect: E0507,E0596
// From rustc's tests/ui/pattern/mut-pattern-of-immutable-borrow.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct S {
    field: Option<String>,
}

fn a(arg: &mut S) {
    match arg.field {
        Some(s) => s.push('a'),
        None => {}
    }
}
fn b(arg: &mut S) {
    match &arg.field {
        Some(mut s) => s.push('a'),
        None => {}
    }
}
fn c(arg: &mut S) {
    match &arg.field {
        Some(ref mut s) => s.push('a'),
        None => {}
    }
}

fn main() {
    let mut s = S {
        field: Some("a".to_owned()),
    };
    a(&mut s);
    b(&mut s);
    c(&mut s);
}
